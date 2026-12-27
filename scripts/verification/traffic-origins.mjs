import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { mkdtempSync, readFileSync, realpathSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { listSource } from "./protection-update.mjs";
import { buildPath } from "./scenario.mjs";
import { options } from "./traffic.mjs";

function category(url) {
  if (url.protocol !== "https:" || url.port || url.username || url.password) return "other";
  const path = url.pathname.toLowerCase();
  if (listSource(url.href)) return "filter";
  if (url.hostname === "update.googleapis.com" && path.startsWith("/service/update2/")) return "update";
  if (!["edgedl.me.gvt1.com", "dl.google.com"].includes(url.hostname) || !path.startsWith("/edgedl/")) return "other";
  const parts = path.split("/");
  const component = id => parts.some(p => p === id || p.startsWith(id + "_") || p === id + ".crx3");
  if (component("hfnkpimlhhgieaddgfemjhofmfblmnib")) return "crl";
  if (component("efniojlnjndmcbiieegkicadnoecjjef")) return "pki";
  if (component("giekcmmlnklenlaomppkphknjmnnpneh") || /^\d+_all_sslerrorassistant\.crx3$/.test(parts.at(-1))) return "ssl";
  return "component";
}

export function summarizeOrigins({ constants, events }, fixture) {
  const start = constants?.logEventTypes?.URL_REQUEST_START_JOB;
  assert.ok(Number.isSafeInteger(start) && Array.isArray(events));
  const page = new URL(fixture);
  const marker = page.pathname.slice(1);
  assert.ok(page.hostname === "127.0.0.1" && marker.length > 8);
  const requests = { filter: 0, update: 0, crl: 0, pki: 0, ssl: 0, component: 0, other: 0 };
  const external = new Set(), marked = new Set();
  let observed = false;
  for (const event of events) {
    if (event.type !== start || !event.params) continue;
    const url = URL.parse(event.params.url);
    assert.ok(url && Number.isSafeInteger(event.source?.id));
    if (url.href === fixture) observed = true;
    if (url.origin === page.origin || !["http:", "https:", "ws:", "wss:"].includes(url.protocol)) continue;
    external.add(event.source.id);
    requests[category(url)]++;
  }
  assert.ok(observed);
  for (const event of events) {
    if (external.has(event.source?.id) && JSON.stringify(event.params ?? {}).includes(marker)) marked.add(event.source.id);
  }
  return { complete: marked.size === 0 && requests.other === 0 && requests.component === 0, markedSources: marked.size, requests };
}

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.notEqual(bundle, buildPath("build"));
  assert.equal(realpathSync(bundle), bundle);
  const path = "/" + randomUUID();
  let app, served = false;
  const server = createServer((req, res) => {
    if (req.method !== "GET" || req.url !== path) return res.writeHead(404).end();
    res.once("finish", () => { served = true; });
    res.writeHead(200, { "Content-Type": "text/html", "Cache-Control": "no-store",
      "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'" }).end("<!doctype html><title>Yukon</title>Yukon");
  });
  const data = mkdtempSync(join(homedir(), ".yu-sources-"));
  const file = join(data, "events.json");
  return withCleanup(async () => {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const fixture = "http://127.0.0.1:" + server.address().port + path;
    const config = options(data, fixture);
    config.env = { HOME: data, CFFIXED_USER_HOME: data, YUKON_FRAME_TAP: "" };
    config.args.push("--log-net-log=" + file);
    app = await launch(bundle, config);
    for (let i = 0; i < 50 && !served; i++) await sleep(240);
    assert.ok(served && app.stillOwned());
    await sleep(65000);
    assert.ok(app.stillOwned());
    assert.equal((await app.quit()).how, "quit");
    assert.equal(realpathSync(file), file);
    assert.ok(statSync(file).size <= 64 * 1024 * 1024);
    return summarizeOrigins(JSON.parse(readFileSync(file, "utf8")), fixture);
  }, async () => {
    server.close();
    server.closeAllConnections();
    if (app && !app.exited) await app.quit();
    if (!app || app.exited) rmSync(data, { recursive: true });
    assert.ok(forgetAppsChecked([bundle]).ok);
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || process.argv[2] !== "--run") {
    console.error("YUKON_BUILD_DIR=<copy> node scripts/verification/traffic-origins.mjs --run");
    process.exitCode = 2;
  } else {
    try {
      const report = await run();
      console.log(JSON.stringify(report, null, 2));
      if (!report.complete) process.exitCode = 1;
    } catch {
      console.error(JSON.stringify({ complete: false, error: "audit" }));
      process.exitCode = 1;
    }
  }
}
