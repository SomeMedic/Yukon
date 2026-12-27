import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { hash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { extname, join, resolve } from "node:path";
import reference from "../../spec/design-system/reference.json" with { type: "json" };
import { GpuiControl } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";
import { enablePlugin, prepareSignedPlugin, signedFixture, signedOptions } from "./signed-extension.mjs";

const fixture = join(import.meta.dirname, "fixtures/extension-scene");
const sites = new Map([["github", "SomeMedic / Yukon"], ["figma", "Yukon в Figma"], ["spotify", "Daily Mix 01"]]);
const art = ["house.png", "range.jpg"];
export const variants = ["lagoon-light", "lagoon-dark", "carbon-light", "carbon-dark", "canoe-light", "canoe-dark"];

export function catalog(images) {
  const routes = new Map([
    ["/shelf", readFileSync(join(fixture, "index.html"))],
    ["/style.css", readFileSync(join(fixture, "style.css"))],
    ["/shelf.png", readFileSync(join(fixture, "shelf.png"))],
    ["/puzzle.svg", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#658aa5" d="M2 3h15v6a3.4 3.4 0 1 1 0 6v6H2v-6a3.4 3.4 0 1 0 0-6Z"/></svg>'],
  ]);
  for (const [site, title] of sites) {
    routes.set("/" + site, `<!doctype html><meta charset="utf-8"><title>${title}</title><link rel="icon" href="/${site}.png">`);
    routes.set("/" + site + ".png", readFileSync(join(import.meta.dirname, "../../crates/yukon-ui/assets/site-icons", site + ".png")));
  }
  for (const name of art) routes.set("/" + name, images[name]);
  return routes;
}

export function readArtwork(assets) {
  const images = {};
  for (const name of art) {
    const digest = reference.sources["assets/" + name];
    const bytes = readFileSync(join(assets, name));
    assert.equal(hash("sha256", bytes), digest, "Use the approved Yukon-Themes-Source.zip artwork for " + name);
    images[name] = bytes;
  }
  return images;
}

function serverFor(assets) {
  const routes = catalog(readArtwork(assets));
  const mime = { ".png": "image/png", ".jpg": "image/jpeg", ".css": "text/css", ".svg": "image/svg+xml" };
  return createServer((req, res) => {
    const body = routes.get(req.url);
    if (!body || req.method !== "GET" || req.headers.host !== "127.0.0.1:" + req.socket.localPort) {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, {
      "Content-Type": mime[extname(req.url)] || "text/html; charset=utf-8",
      "Content-Security-Policy": "default-src 'none'; img-src 'self'; style-src 'self'; frame-ancestors 'none'",
      "X-Content-Type-Options": "nosniff",
    }).end(body);
  });
}

export function preparePlugin(data) {
  const plugin = "yukon-catalog-test";
  const file = prepareSignedPlugin(data, plugin, "shelf");
  const pack = signedFixture({
    name: "Полка", version: "1.0.0", permissions: ["bookmarks", "activeTab"], icon: readFileSync(join(fixture, "shelf.png")),
  });
  writeFileSync(file, pack.bytes, { flag: "wx" });
  return { plugin, id: pack.id };
}

function options(data, origin) {
  const opts = signedOptions(data, { host: new URL(origin).host, path: "/shelf" });
  const tabs = [["shelf", "Расширения"], ...sites].map(([id, title]) => ({ id, title, url: origin + "/" + id }));
  opts.args.push("--disable-background-networking");
  opts.session = session({
    profiles: [{ name: "Личное", color: "blue", icon: "М" }],
    windows: opts.session.windows.map(({ id, frame }) => ({ id, frame })),
    tabs: [...tabs, { id: "home" }],
    settings: { ...opts.session.settings, browserTheme: "lagoon", appearance: "light", autoHideTabs: false },
  });
  return opts;
}

async function capture(app, ctl, data, dir, origin, { plugin, id }) {
  await ctl.must("windows.setFrame", { window: "w1", frame: [10, 32, 1360, 852] });
  const main = await until(() => app.windows()[0], "main window");
  assert.ok(Number.isSafeInteger(main) && main > 0);
  for (const [title, count] of [["Вдохновение", 12], ["Прочитать", 6]]) {
    const parent = (await ctl.must("bookmarks.addFolder", { title })).id;
    for (let i = 1; i <= count; i++) {
      await ctl.must("bookmarks.add", { parent, title: title + " " + i, url: origin + "/shelf#" + title + i });
    }
  }
  for (const tab of [...sites.keys(), "shelf"]) {
    await ctl.must("activate_tab", { tab });
    const page = await app.page(t => t.url === origin + "/" + tab);
    try {
      const ready = `location.href === ${JSON.stringify(origin + "/" + tab)} && document.readyState === "complete"`;
      await until(() => page.eval(ready).catch(() => false), "loaded " + tab, 7000, 100);
      if (tab === "shelf") {
        assert.deepEqual(await page.eval("[document.title, document.querySelector('h1')?.textContent]"), ["Расширения", "Полка"]);
        await page.eval("Promise.all(Array.from(document.images, img => img.decode()))");
      }
      await sleep(260);
    } finally {
      page.close();
    }
  }

  const journal = join(data, "PluginExtensions/journal.json");
  const pending = () => existsSync(journal) && JSON.parse(readFileSync(journal)).pending
    .some(row => row.plugin === plugin && row.expectedId === id && row.crx);
  await enablePlugin(ctl, data, plugin);
  await until(pending, "signed CRX request", 7000);
  await sleep(1500);
  const page = await app.page(t => t.url === origin + "/shelf");
  try {
    for (const variant of variants) {
      const [browserTheme, appearance] = variant.split("-");
      await ctl.must("settings.set", { values: { browserTheme, appearance } });
      const surface = await page.eval(`document.body.className = "${variant}"; getComputedStyle(document.body).backgroundColor`);
      assert.notEqual(surface, "rgba(0, 0, 0, 0)");
      await sleep(950);
      assert.ok(pending(), "CRX request stopped before " + variant);
      assert.equal((await ctl.must("windows.get", { window: "w1" })).activeTab, "shelf");
      assert.ok(app.stillOwned() && app.windows().includes(main));
      const file = join(dir, variant + "-16-extension.png");
      execFileSync("/usr/sbin/screencapture", ["-x", "-o", "-l" + main, file], { timeout: 8000 });
      const png = readFileSync(file);
      assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [2720, 1704]);
      console.log(variant, hash("sha256", png));
    }
  } finally {
    page.close();
  }
  await ctl.must("input", { window: "w1", actions: [{ type: "key", key: "escape" }] });
  await until(() => !pending(), "cancelled CRX request", 6000);
  assert.ok(!(await ctl.must("extensions.list")).some(row => row.id === id));
  console.log("Local fixture · signed CRX · cancelled · absent from extensions.list");
}

async function run(dir, assets) {
  const bundle = buildPath();
  assert.equal(process.platform, "darwin");
  assert.notEqual(bundle, buildPath("build"), "Use a disposable copy of Yukon.app");
  assert.equal(realpathSync(bundle), bundle);
  const server = serverFor(assets);
  mkdirSync(dir);
  const data = mkdtempSync(join(realpathSync(homedir()), ".yu-catalog-"));
  let app, ctl;
  await withCleanup(async () => {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const origin = "http://127.0.0.1:" + server.address().port;
    const pack = preparePlugin(data);
    app = await launch(bundle, options(data, origin));
    ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
    await capture(app, ctl, data, dir, origin, pack);
    ctl.close();
    assert.equal((await app.quit()).how, "quit");
  }, async () => {
    ctl?.close();
    server.close();
    server.closeAllConnections();
    try {
      if (app && !app.exited) await app.quit();
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length === 5 && process.argv[2] === "--run") {
    await run(resolve(process.argv[3]), resolve(process.argv[4]));
  } else {
    console.error("YUKON_BUILD_DIR=<copy> node scripts/verification/extension-scene.mjs --run <new-output-dir> <theme-assets>");
    process.exitCode = 2;
  }
}
