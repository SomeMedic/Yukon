import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { GpuiControl } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { decodePng, encodePng } from "../lib/png.mjs";
import { buildPath } from "./scenario.mjs";
import { variants } from "./extension-scene.mjs";
import { fixtureServer, countsForPhase, worker } from "./extension-traffic.mjs";
import { signedOptions } from "./signed-extension.mjs";

const frame = [10, 32, 1360, 852];
const fixtureDir = join(import.meta.dirname, "fixtures/extension-controls");

export function prepareControls(data) {
  const folder = join(data, "extension");
  mkdirSync(folder, { mode: 0o700 });
  const script = randomUUID() + ".js";
  const manifest = {
    manifest_version: 3, name: "Yukon Extension Controls", version: "1.0",
    permissions: ["sidePanel"],
    action: { default_icon: "icon.png", default_popup: "popup.html" },
    icons: { "32": "icon.png" },
    side_panel: { default_path: "side.html" },
    commands: {
      verify: { suggested_key: { mac: "MacCtrl+Shift+8" }, description: "Проверка" },
      _execute_action: { suggested_key: { mac: "MacCtrl+Shift+9" } },
    },
    background: { service_worker: script },
  };
  const write = (file, body) => writeFileSync(join(folder, file), body, { flag: "wx", mode: 0o600 });
  write("manifest.json", JSON.stringify(manifest));
  const rgba = Buffer.alloc(32 * 32 * 4, Buffer.from([241, 32, 151, 255]));
  write("icon.png", encodePng({ width: 32, height: 32, rgba }));
  write(script, readFileSync(join(fixtureDir, "worker.js")));
  write("view.js", readFileSync(join(fixtureDir, "view.js")));
  const html = (label, shade) => '<!doctype html><meta charset="utf-8"><title>' + label + '</title>' +
    '<style>body{background:' + shade + ';margin:0;display:grid;place-content:center;font:600 16px system-ui;' +
    'min-width:280px;min-height:156px}button{border-radius:12px;background:white;border:none;font:inherit;padding:12px}</style>' +
    '<button>' + label + '</button><script src="view.js"></script>';
  write("popup.html", html("Открыть панель", "#7223e5"));
  write("side.html", html("Закрыть панель", "#007969"));
  return { folder, script };
}

export function controlsOptions(data, fixture, folder) {
  const opts = signedOptions(data, fixture);
  opts.args.push("--disable-background-networking", "--load-extension=" + folder);
  opts.session = session({
    profiles: ["Test"], windows: [{ id: "w1", frame }],
    tabs: [{ id: "one", url: "http://" + fixture.host + fixture.path, title: "Yukon" }],
    settings: {
      ...opts.session.settings, browserTheme: "lagoon", appearance: "light",
      autoHideTabs: false, extensionSidePanelWidth: 360,
    },
  });
  return opts;
}

const controls = {
  button: { match: (r, g, b) => r > 196 && g < 94 && b > 115 && b < 185, width: [12, 32], height: [12, 32] },
  popup: { match: (r, g, b) => r > 85 && r < 154 && g < 76 && b > 189, width: [276, 284], height: [152, 160] },
  side: { match: (r, g, b) => r < 72 && g > 102 && g < 138 && b > 89 && b < 125, width: [356, 364], height: [550, 810] },
};

export function findControl({ width, height, data, channels }, kind) {
  const scale = width / frame[2];
  assert.ok([1, 2].includes(scale) && height === frame[3] * scale, "expected a 1360×852 window at 1× or 2×");
  const control = controls[kind];
  let l = width, r = 0, t = height, b = 0, count = 0;
  const last = kind === "button" ? 70 * scale : height;
  for (let y = 0; y < last; y++) {
    for (let x = width / 2; x < width; x++) {
      const i = (y * width + x) * channels;
      if (!control.match(data[i], data[i + 1], data[i + 2])) continue;
      count++;
      l = Math.min(l, x);
      r = Math.max(r, x);
      t = Math.min(t, y);
      b = Math.max(b, y);
    }
  }
  const w = (r - l + 1) / scale, h = (b - t + 1) / scale;
  const within = (n, [min, max]) => n >= min && n <= max;
  if (!within(w, control.width) || !within(h, control.height) || count < w * h * scale * scale * 0.68) return null;
  return { x: (l + r + 1) / (2 * scale), y: (t + b + 1) / (2 * scale) };
}

export function verifyCommands(calls, tabId, count) {
  assert.deepEqual(calls, Array.from({ length: count }, () => ["verify", tabId]));
}

async function pressView(app, url) {
  const view = await app.page(t => t.url === url);
  try {
    const point = await view.eval(`(() => {
      const button = document.querySelector("button");
      const rect = button.getBoundingClientRect();
      const x = rect.x + rect.width / 2, y = rect.y + rect.height / 2;
      return document.elementFromPoint(x, y) === button ? { x, y } : null;
    })()`);
    assert.ok(point, "expected an unobstructed extension button");
    for (const type of ["mousePressed", "mouseReleased"]) {
      try {
        await view.send("Input.dispatchMouseEvent", { type, ...point, button: "left", clickCount: 1 });
      } catch (error) {
        if (type !== "mouseReleased" || !view.closed || !error.message.includes("target closed before replying")) throw error;
      }
    }
  } finally {
    view.close();
  }
}

function capture(app, main, dir, name, check) {
  const file = join(dir, name + ".png");
  return until(() => {
    assert.ok(app.stillOwned() && app.windows().includes(main));
    execFileSync("/usr/sbin/screencapture", ["-x", "-o", "-l" + main, file], { timeout: 8000 });
    return check(decodePng(readFileSync(file)));
  }, name, 5000, 180);
}

async function inspect(app, ctl, client, origin, dir) {
  const id = await client.eval("chrome.runtime.id");
  assert.match(id, /^[a-p]{32}$/);
  await until(async () => (await ctl.must("extensions.list")).some(row => row.id === id && row.enabled), "extension");
  const base = "chrome-extension://" + id + "/";
  const main = await until(() => app.windows()[0], "main window");
  const input = action => ctl.must("input", { window: "w1", actions: [{ ...action, native: true }] });
  const pin = async pinned => {
    const row = await ctl.must("extensions.setPinned", { id, pinned });
    assert.ok(row.id === id && row.enabled && row.pinned === pinned);
  };
  const context = async (type, file) => {
    const expected = type ? [[type, base + file]] : [];
    const live = "chrome.runtime.getContexts({}).then(cs => cs.filter(c => c.contextType !== 'BACKGROUND')" +
      ".map(c => [c.contextType, c.documentUrl]))";
    await until(async () => isDeepStrictEqual(await client.eval(live), expected), type || "extension views dismissed", 6000, 100);
  };
  const tab = await app.page(t => t.url === origin);
  try {
    await ctl.must("windows.setFrame", { window: "w1", frame });
    await until(() => tab.eval('document.readyState === "complete"'), "local page");
    const monitor = 'document.addEventListener("click", () => sessionStorage.clicks = 1, true)';
    await tab.send("Page.addScriptToEvaluateOnNewDocument", { source: monitor });
    await tab.eval(monitor);
    const active = "chrome.tabs.query({ active: true }).then(tabs => tabs.map(t => t.id))";
    const [tabId] = await client.eval(active);
    assert.ok(Number.isInteger(tabId));
    const commands = await client.eval("chrome.commands.getAll().then(cs => Object.fromEntries(cs.map(c => [c.name, c.shortcut])))");
    assert.deepEqual(commands, { verify: "⌃⇧8", _execute_action: "⌃⇧9" });
    await pin(true);
    for (const [index, variant] of variants.entries()) {
      const [browserTheme, appearance] = variant.split("-");
      await ctl.must("settings.set", { values: { browserTheme, appearance } });
      const settings = await ctl.must("settings.get");
      assert.equal(settings.browserTheme, browserTheme);
      assert.equal(settings.appearance, appearance);
      assert.deepEqual(await client.eval(active), [tabId]);
      await input({ type: "key", key: "ctrl-shift-8" });
      await until(async () => (await client.eval("calls.length")) > index, variant + " command", 5000);
      verifyCommands(await client.eval("calls"), tabId, index + 1);
      const snap = (stage, check) => capture(app, main, dir, variant + "-" + stage, check);
      const button = await snap("button", image => findControl(image, "button"));
      await input({ type: "click", ...button });
      await context("POPUP", "popup.html");
      await snap("popup", image => findControl(image, "popup"));
      await pressView(app, base + "popup.html");
      await context("SIDE_PANEL", "side.html");
      await snap("side", image => !findControl(image, "popup") && findControl(image, "side"));
      await pressView(app, base + "side.html");
      await context();
      assert.deepEqual(await client.eval("pressed.splice(0)"), ["/popup.html", "/side.html"]);
      await input({ type: "key", key: "ctrl-shift-9" });
      await context("POPUP", "popup.html");
      await input({ type: "key", key: "escape" });
      await context();
      await snap("closed", image => !findControl(image, "popup") && !findControl(image, "side") && findControl(image, "button"));
      verifyCommands(await client.eval("calls"), tabId, index + 1);
      assert.equal((await ctl.must("windows.get", { window: "w1" })).activeTab, "one");
      assert.deepEqual(await tab.eval("[location.href, sessionStorage.getItem('clicks')]"), [origin, null]);
      console.log(variant, "· button · popup · panel · command · keyboard popup · Esc");
    }
    await pin(false);
    await capture(app, main, dir, "unpinned", image => !findControl(image, "button"));
  } finally {
    tab.close();
  }
}

async function run(dir) {
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  mkdirSync(dir, { mode: 0o700 });
  console.log("Снимки Yukon ·", dir);
  const scratch = mkdtempSync(join(realpathSync(homedir()), ".yu-ctrl-"));
  const bundle = join(scratch, "Yukon.app");
  const data = join(scratch, "d");
  const fixture = { path: "/" + randomUUID(), stats: countsForPhase() };
  const server = fixtureServer(fixture);
  let app, ctl, client;
  await withCleanup(async () => {
    assert.equal(statSync(scratch).mode & 0o777, 0o700);
    execFileSync("/bin/cp", ["-cR", source, bundle]);
    mkdirSync(data, { mode: 0o700 });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    fixture.host = "127.0.0.1:" + server.address().port;
    const { folder, script } = prepareControls(data);
    app = await launch(bundle, controlsOptions(data, fixture, folder));
    ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
    client = await worker(app, script, AbortSignal.timeout(12000));
    await inspect(app, ctl, client, "http://" + fixture.host + fixture.path, dir);
    assert.ok(fixture.served);
  }, async () => {
    client?.close();
    ctl?.close();
    server.close();
    server.closeAllConnections();
    try {
      if (app && !app.exited) assert.equal((await app.quit()).how, "quit");
    } finally {
      if (!app || app.exited) {
        const result = app && forgetAppsChecked([bundle]);
        rmSync(scratch, { recursive: true, force: true });
        if (result) assert.ok(result.ok, JSON.stringify(result.failures));
      }
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 4 || process.argv[2] !== "--run" || !process.argv[3]) {
    console.error("node scripts/verification/extension-controls.mjs --run <new-screenshots-directory>");
    process.exitCode = 2;
  } else {
    await run(resolve(process.argv[3]));
  }
}
