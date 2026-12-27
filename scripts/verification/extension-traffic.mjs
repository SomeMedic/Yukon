import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { devtools, launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { connectControl } from "../verify-packaged-features.mjs";
import { buildPath } from "./scenario.mjs";
import { measure, options, snapshot } from "./traffic.mjs";

export function isolatedOptions(data, { host, path }) {
  const opts = options(data, "http://" + host + path);
  opts.cast = false;
  opts.env = { HOME: data, CFFIXED_USER_HOME: data };
  opts.session.settings.cliControl = true;
  opts.args.push(
    "--disable-sync", "--disable-quic", "--proxy-server=http://" + host,
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
  );
  return opts;
}

export function probeOptions(data, fixture) {
  const opts = isolatedOptions(data, fixture);
  opts.args.push("--load-extension=" + join(data, "extension"));
  return opts;
}

export function route({ host, path, id, signed, offer }, { method, headers, url }) {
  if (headers.host !== host || !url.startsWith("/")) return "denied";
  if (method === "GET" && url === path) return "page";
  const endpoint = url.split("?")[0];
  const download = signed && endpoint === path + "/extension.crx";
  if (!download && endpoint !== path + "/update.xml") return "other";
  if (!id || method !== "GET" || headers.cookie || headers.authorization) return "rejected";
  if (download) return offer && url === endpoint ? "download" : "rejected";
  const payload = new URLSearchParams(url.slice(url.indexOf("?") + 1)).getAll("x");
  if (payload.length !== 1) return "rejected";
  const item = new URLSearchParams(payload[0]);
  if (item.getAll("id").length !== 1 || item.get("id") !== id || item.getAll("v").length !== 1) return "rejected";
  if (signed && item.get("v") === "1.1") return "current";
  return item.get("v") === "1.0" ? "update" : "rejected";
}

export function verdict({ status, version, reloaded, restarted, baseline, check, reload, restart }) {
  const phases = [baseline, check, reload, restart];
  const measured = phases.every(row => row.samples > 0 && row.maxChildren > 0 && !Object.keys(row.errors).length);
  const updateRequestObserved = check.requests > 0;
  const localVersionActive = [reloaded, restarted].every(row => row?.enabled === true && row.blockedByPolicy === false && row.version === "1.1");
  const complete = measured && updateRequestObserved && status === "no_update" && version === "1.0" && localVersionActive
    && !baseline.requests && !reload.requests && !restart.requests && !phases.some(row => row.rejected);
  return { measured, updateRequestObserved, localVersionActive, complete };
}

const filterServers = new Set([
  "malware-filter.gitlab.io:443", "curbengh.github.io:443", "phishing-filter.pages.dev:443",
]);

export function filterTunnel(authority) {
  return typeof authority === "string" && filterServers.has(authority.toLowerCase());
}

export function countsForPhase() {
  return { requests: 0, rejected: 0, denied: 0, filterTunnels: 0 };
}

export function fixtureServer(fixture) {
  const server = createServer((req, res) => {
    const kind = route(fixture, req);
    res.setHeader("Cache-Control", "no-store");
    res.setHeader("Content-Security-Policy", "default-src 'none'; frame-ancestors 'none'");
    if (kind === "page") {
      res.once("finish", () => { fixture.served = true; });
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" }).end("<!doctype html><title>Yukon</title>");
    } else if (kind === "download") {
      res.once("finish", () => { fixture.stats.downloads++; });
      res.writeHead(200, { "Content-Type": "application/x-chrome-extension" }).end(fixture.bytes);
    } else if (kind === "update" || kind === "current") {
      if (kind === "current") fixture.stats.current++;
      else fixture.stats.requests++;
      const attrs = kind === "update" && fixture.offer
        ? 'codebase="http://' + fixture.host + fixture.path + '/extension.crx" version="1.1"'
        : 'status="noupdate"';
      res.writeHead(200, { "Content-Type": "application/xml" }).end(
        '<gupdate xmlns="http://www.google.com/update2/response" protocol="2.0"><app appid="' +
        fixture.id + '"><updatecheck ' + attrs + '/></app></gupdate>',
      );
    } else {
      if (kind !== "other") fixture.stats[kind]++;
      res.writeHead(403).end();
    }
  });
  server.on("connect", (req, socket) => {
    if (filterTunnel(req.url)) fixture.stats.filterTunnels++;
    fixture.stats.denied++;
    socket.end("HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
  });
  return server;
}

export async function worker(app, script, signal) {
  const deadline = Date.now() + 10000;
  while (Date.now() < deadline) {
    signal.throwIfAborted();
    assert.ok(app.stillOwned());
    const targets = await fetch("http://127.0.0.1:" + app.port + "/json/list", {
      signal: AbortSignal.any([signal, AbortSignal.timeout(2000)]), redirect: "error",
    }).then(response => response.json(), error => {
      if (error.cause?.code === "ECONNREFUSED") return [];
      throw error;
    });
    const target = targets.find(t => t.type === "service_worker"
      && /^chrome-extension:\/\/[a-p]{32}\//.test(t.url) && new URL(t.url).pathname === "/" + script);
    if (target) {
      const socket = new URL(target.webSocketDebuggerUrl);
      assert.equal(socket.origin, "ws://127.0.0.1:" + app.port);
      const client = await devtools(target, { connectTimeout: 2000 });
      try {
        await client.send("Runtime.enable", {}, { timeout: 3000 });
        while (Date.now() < deadline && !client.closed) {
          signal.throwIfAborted();
          if (await client.eval("!!globalThis.chrome?.runtime?.id", { timeout: 2000 })) return client;
          await sleep(100);
        }
      } catch (error) {
        client.close();
        throw error;
      }
      client.close();
    }
    await sleep(100);
  }
  throw new Error("worker");
}

export async function checkForUpdate() {
  try {
    const result = await chrome.runtime.requestUpdateCheck();
    return ["no_update", "throttled", "update_available"].includes(result?.status) ? result.status : "unknown";
  } catch {
    return "error";
  }
}

async function run(signal, progress) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const binary = join(bundle, "Contents/MacOS/yukon");
  assert.equal(realpathSync(binary), binary);
  const fixture = { path: "/" + randomUUID(), stats: countsForPhase() };
  const server = fixtureServer(fixture);
  const data = mkdtempSync(join(homedir(), ".yu-ext-"));
  let app, client, control;
  return withCleanup(async () => {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    fixture.host = "127.0.0.1:" + server.address().port;
    const folder = join(data, "extension");
    const script = randomUUID() + ".js";
    const updateUrl = "http://" + fixture.host + fixture.path + "/update.xml";
    const manifest = version => writeFileSync(join(folder, "manifest.json"), JSON.stringify({
      manifest_version: 3, name: "Yukon local update probe", version, update_url: updateUrl,
      background: { service_worker: script },
    }));
    mkdirSync(folder);
    writeFileSync(join(folder, script), "chrome.runtime.onInstalled.addListener(() => {});");
    manifest("1.0");
    progress.stage = "launch";
    signal.throwIfAborted();
    app = await launch(bundle, probeOptions(data, fixture));
    progress.stage = "worker";
    client = await worker(app, script, signal);
    progress.stage = "initial-version";
    fixture.id = new URL(client.target.url).hostname;
    const readVersion = async () => {
      assert.equal(await client.eval("chrome.runtime.id"), fixture.id);
      assert.equal(await client.eval("chrome.runtime.getManifest().update_url"), updateUrl);
      return client.eval("chrome.runtime.getManifest().version");
    };
    const version = await readVersion();
    assert.equal(version, "1.0");
    progress.stage = "control";
    control = await connectControl(join(data, "YukonControl.sock"));
    const installed = async () => {
      const row = (await control.call("extensions.list", {}, 3000)).find(item => item.id === fixture.id);
      if (!row) return null;
      assert.ok(row.name === "Yukon local update probe" && ["1.0", "1.1"].includes(row.version));
      return {
        version: row.version, enabled: row.enabled === true, blockedByPolicy: row.blockedByPolicy === true,
      };
    };
    assert.deepEqual(await installed(), { version, enabled: true, blockedByPolicy: false });
    const changed = async () => {
      let state;
      for (const deadline = Date.now() + 5000; Date.now() < deadline; await sleep(100)) {
        signal.throwIfAborted();
        state = await installed();
        if (state?.enabled && state.version === "1.1") break;
      }
      return state;
    };
    const phase = async (name, action = async () => {}, ready = () => true) => {
      progress.stage = name;
      signal.throwIfAborted();
      let done = false;
      const measurement = measure(3000, () => snapshot(app), { signal, ready: () => done && ready() });
      const [stats, result] = await Promise.allSettled([measurement, action().finally(() => { done = true; })]);
      if (stats.status === "rejected") throw stats.reason;
      const counts = fixture.stats;
      fixture.stats = countsForPhase();
      progress[name] = { ...stats.value, ...counts };
      if (result.status === "rejected") throw result.reason;
      return progress[name];
    };
    const baseline = await phase("baseline", undefined, () => fixture.served);
    let status;
    const check = await phase("check", async () => {
      status = await client.eval("(" + checkForUpdate + ")()", { timeout: 15000 });
      progress.status = status;
      assert.equal(await readVersion(), version);
    });
    client.close();
    let reloaded;
    const reload = await phase("reload", async () => {
      manifest("1.1");
      progress.stage = "reload-dispatch";
      assert.ok((await control.call("extensions.reload", { id: fixture.id }, 5000)).ok);
      progress.stage = "reload-version";
      reloaded = await changed();
    });
    progress.reloaded = reloaded;
    progress.stage = "restart-launch";
    control.close();
    assert.equal((await app.quit()).how, "quit");
    assert.ok(app.exited);
    signal.throwIfAborted();
    fixture.served = false;
    app = await launch(bundle, probeOptions(data, fixture));
    let restarted;
    const restart = await phase("restart", async () => {
      control = await connectControl(join(data, "YukonControl.sock"));
      restarted = await changed();
    }, () => fixture.served);
    const report = { status, version, reloaded, restarted, baseline, check, reload, restart };
    progress.stage = "cleanup";
    return { ...verdict(report), ...report };
  }, async () => {
    control?.close();
    client?.close();
    try {
      if (app) {
        await app.quit();
        assert.ok(app.exited);
      }
    } finally {
      server.close();
      server.closeAllConnections();
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || process.argv[2] !== "--run") {
    console.error("node scripts/verification/extension-traffic.mjs --run");
    process.exitCode = 2;
  } else {
    const abort = new AbortController();
    for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => abort.abort());
    const progress = { stage: "setup" };
    try {
      const report = await run(abort.signal, progress);
      console.log(JSON.stringify(report, null, 2));
      if (!report.complete) process.exitCode = 1;
    } catch (error) {
      const { stage, ...partial } = progress;
      console.error(JSON.stringify({ ...partial, complete: false, error: abort.signal.aborted ? "aborted" : stage, cleanupFailed: error instanceof AggregateError || stage === "cleanup" }));
      process.exitCode = 1;
    }
  }
}
