import assert from "node:assert/strict";
import { hash, randomUUID } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";
import { enablePlugin, prepareSignedPlugin, signedOptions } from "./signed-extension.mjs";

export const products = [
  { name: "Dark Reader", id: "eimadpbcbfnmbkopoojfekhnkhdbieeh", version: "4.9.138", y: 546,
    digest: "7fd7c9bd78d7a4bff7880758a1179761b854c6d8bb052c4c7a633e31836e4770" },
  { name: "Vimium", id: "dbepggeogbaibhgnhhndojpepiihcmeb", version: "2.4.2", y: 585,
    digest: "3198c26aa719be462dea585050fbed9b8b80628d57ea88a113babf5334c5517c" },
  { name: "Bitwarden Password Manager", id: "nngceckbapebfimnlniiiahkandclblb", version: "2026.11.2", y: 582,
    digest: "d6a45622bbfc74831db3975435f4ffe75bddbf3edd0c79453b0186866819bce7" },
];

const plugin = "yukon-store-test";
const read = file => existsSync(file) && JSON.parse(readFileSync(file, "utf8"));

export function checkedPackage(product, bytes) {
  assert.ok(products.includes(product));
  assert.equal(hash("sha256", bytes), product.digest, product.name + ": unexpected CRX, review version and permissions");
  return bytes;
}

export function effectMatches(product, result, enabled) {
  if (!products.includes(product)) return false;
  if (product.name === "Bitwarden Password Manager") {
    if (!enabled) return result.targets === 0;
    return result.id === product.id && result.title === "Bitwarden" && result.login === true && result.create === true;
  }
  const dark = enabled && product.name === "Dark Reader";
  const scroll = enabled && product.name === "Vimium";
  return result.background === (dark ? "rgb(24, 26, 27)" : "rgb(255, 255, 255)")
    && result.mode === (dark ? "dynamic" : null)
    && (scroll ? Number.isFinite(result.scrollY) && result.scrollY > 0 : result.scrollY === 0);
}

export function fixtureServer(fixture) {
  const server = createServer((req, res) => {
    if (req.method !== "GET" || req.url !== fixture.path || req.headers.host !== fixture.host) {
      fixture.denied++;
      return res.writeHead(403).end();
    }
    res.writeHead(200, {
      "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
      "Content-Security-Policy": "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'",
    }).end("<!doctype html><title>Yukon test page</title><style>body{background:white;color:black;height:8000px}</style><h1>Yukon</h1>");
  });
  server.on("connect", (_, socket) => {
    fixture.denied++;
    socket.end("HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
  });
  return server;
}

async function bitwarden(app, ctl, product, enabled) {
  const origin = "chrome-extension://" + product.id + "/";
  const targets = async () => (await app.targets()).filter(t => t.url.startsWith(origin));
  if (!enabled) {
    const result = { targets: (await targets()).length };
    assert.ok(effectMatches(product, result, false));
    return result;
  }
  const popup = target => target.url.split(/[?#]/)[0] === origin + "popup/index.html";
  assert.ok(!(await targets()).some(popup));
  const press = key => ctl.must("input", { window: "w1", actions: [{ type: "key", native: true, key }] });
  await sleep(300);
  await press("cmd-shift-y");
  const page = await app.page(popup);
  try {
    return await until(async () => {
      const result = await page.eval(`(() => {
        const labels = [...document.querySelectorAll("a,button")].filter(e => e.checkVisibility()).map(e => e.innerText.trim());
        return {
          id: chrome.runtime.id, title: document.title,
          login: labels.some(label => label === "Log in" || label === "Войти"),
          create: labels.some(label => label === "Create account" || label === "Создать аккаунт"),
        };
      })()`);
      return effectMatches(product, result, true) && result;
    }, "Bitwarden sign-in popup", 12000, 150);
  } finally {
    page.close();
    await press("escape");
    await sleep(500);
  }
}

async function measure(app, ctl, url, product, enabled) {
  await ctl.must("activate_tab", { tab: "one" });
  assert.ok(app.stillOwned());
  if (product.name === "Bitwarden Password Manager") return bitwarden(app, ctl, product, enabled);
  const page = await app.page(target => target.url === url);
  try {
    const previous = await page.eval("performance.timeOrigin");
    await page.send("Page.reload", { ignoreCache: true });
    await until(async () => {
      const state = await page.eval("[performance.timeOrigin, document.title, document.readyState]").catch(() => null);
      return state && state[0] !== previous && state[1] === "Yukon test page" && state[2] === "complete";
    }, "fresh local fixture", 8000, 150);
    await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
    await sleep(1600);
    await page.eval("scrollTo(0, 0)");
    await sleep(250);
    assert.equal(await page.eval("scrollY"), 0);
    const key = { key: "j", code: "KeyJ", windowsVirtualKeyCode: 74, nativeVirtualKeyCode: 38 };
    await page.send("Input.dispatchKeyEvent", { type: "keyDown", ...key, text: "j" });
    await page.send("Input.dispatchKeyEvent", { type: "keyUp", ...key });
    await sleep(700);
    const result = await page.eval(`({
      background: getComputedStyle(document.body).backgroundColor,
      mode: document.documentElement.dataset.darkreaderMode ?? null,
      scrollY,
    })`);
    assert.ok(effectMatches(product, result, enabled), product.name + " enabled=" + enabled + " " + JSON.stringify(result));
    return result;
  } finally {
    page.close();
  }
}

async function check(product, directory, bundle) {
  const { name, id, version, y } = product;
  const bytes = checkedPackage(product, readFileSync(join(directory, id + ".crx")));
  const data = mkdtempSync(join(realpathSync(homedir()), ".yu-store-"));
  const fixture = { path: "/" + randomUUID(), denied: 0 };
  const server = fixtureServer(fixture);
  let app, ctl;
  return withCleanup(async () => {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    fixture.host = "127.0.0.1:" + server.address().port;
    const url = "http://" + fixture.host + fixture.path;
    writeFileSync(prepareSignedPlugin(data, plugin), bytes, { flag: "wx" });
    const opts = signedOptions(data, fixture);
    opts.args.push("--disable-background-networking");
    opts.session.tabs[0].url = url;
    const start = async () => {
      app = await launch(bundle, opts);
      delete opts.session;
      delete opts.files;
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
      await sleep(1200);
    };
    const stop = async () => {
      ctl.close();
      assert.equal((await app.quit()).how, "quit");
      assert.ok(app.exited);
    };
    const installed = async () => (await ctl.must("extensions.list")).find(row => row.id === id);
    const active = async () => {
      const row = await until(installed, name, 20000, 200);
      assert.equal(row.name, name);
      assert.equal(row.enabled, true);
      assert.equal(row.blockedByPolicy, false);
      assert.equal(row.version, version);
      assert.equal(row.incognito, false);
      assert.equal(row.fileAccess, false);
      return measure(app, ctl, url, product, true);
    };
    await start();
    assert.equal(await installed(), undefined);
    const before = await measure(app, ctl, url, product, false);
    await enablePlugin(ctl, data, plugin);
    const pending = () => read(join(data, "PluginExtensions/journal.json"))?.pending?.some(row => row.expectedId === id && row.plugin === plugin && row.crx);
    await until(pending, "signed request", 6000);
    await sleep(product.name === "Bitwarden Password Manager" ? 8000 : 3800);
    assert.equal(await installed(), undefined);
    assert.ok(pending());
    await ctl.must("input", { window: "w1", actions: [{ type: "click", native: true, x: 950, y }] });
    await sleep(1900);
    const after = await active();
    await stop();
    await start();
    const restarted = await active();
    await ctl.must("input", { window: "w1", actions: [{ type: "key", key: "cmd-," }] });
    await sleep(950);
    await ctl.must("input", { window: "settings", actions: [{ type: "move", x: 86, y: 383 }, { type: "click", x: 86, y: 383 }] });
    await sleep(850);
    await ctl.must("input", { window: "settings", actions: [{ type: "click", native: true, x: 816, y: 246 }] });
    const disabled = () => read(join(data, "PluginsV3/grants.json")).plugins[plugin].enabled === false;
    await until(disabled, "deactivation", 5000);
    await until(async () => !await installed(), "uninstall", 8000, 150);
    await stop();
    await start();
    const removed = await measure(app, ctl, url, product, false);
    assert.ok(disabled());
    assert.equal(await installed(), undefined);
    await stop();
    return { name, id, version, before, after, restarted, removed, denied: fixture.denied };
  }, async () => {
    ctl?.close();
    try {
      if (app && !app.exited) await app.quit();
    } finally {
      server.close();
      server.closeAllConnections();
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 4 || process.argv[2] !== "--run") {
    console.error("node scripts/verification/store-apps.mjs --run <directory with signed CRX3 packages>");
    process.exitCode = 2;
  } else {
    assert.equal(process.platform, "darwin");
    const bundle = buildPath();
    assert.notEqual(bundle, buildPath("build"), "Use a disposable copy of Yukon.app");
    assert.equal(realpathSync(bundle), bundle);
    for (const product of products) {
      const result = await check(product, process.argv[3], bundle);
      console.log(JSON.stringify(result));
    }
  }
}
