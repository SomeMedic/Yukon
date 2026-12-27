import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";

const id = "yukon-permission-test";
const read = path => existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : null;
const code = `
  import { get, set } from "yukon/storage";
  import { list, opened } from "yukon/tabs";
  async function increment(key) {
    await set(key, ((await get(key)) ?? 0) + 1);
  }
  opened.on(() => increment("opened"));
  increment("starts").then(async () => {
    const tabs = list();
    await set("ordinary", tabs.some(tab => tab.id === "one"));
    await set("count", tabs.length);
  });
`;

export function validatePrompt(dialog, declared) {
  assert.equal(dialog.kind, "confirm");
  assert.equal(dialog.title, "Включить «Yukon QA»?");
  assert.equal(dialog.confirmTitle, "Включить");
  assert.equal(dialog.cancelTitle, "Отменить");
  assert.equal(dialog.destructive, false);
  assert.match(dialog.message, /полный доступ/);
  assert.match(dialog.message, /Браузер и вкладки/);
  assert.equal(dialog.message.includes("в приватных окнах"), declared);
}

export function verifyAccess(entry, record, declared) {
  assert.equal(entry.enabled, true);
  assert.equal(entry.privateWindows, declared);
  assert.equal(record.starts, 1);
  assert.equal(record.ordinary, true);
  assert.equal(record.count, declared ? 2 : 1);
}

function prepare(data, declared) {
  const directory = join(data, "Plugins", id);
  mkdirSync(directory, { recursive: true });
  const manifest = {
    manifest: 3, id, name: "Yukon QA", version: "1.0.0", description: "Yukon QA", main: "main.ts",
    capabilities: { tabs: true, privateWindows: declared },
  };
  writeFileSync(join(directory, "plugin.json"), JSON.stringify(manifest), { flag: "wx" });
  writeFileSync(join(directory, "main.ts"), code, { flag: "wx" });
  writeGpuiAccess(data);
  return {
    data, onboarded: true,
    session: session({
      profiles: ["Test"], windows: [{ id: "w1", frame: [20, 40, 1360, 852] }],
      tabs: [{ id: "one", url: "about:blank", title: "Yukon" }],
      settings: {
        restoreSession: true, cliControl: true, cliPrivateWindows: true, warnBeforeQuitting: false,
        warnBeforeClosingWindow: false, language: "ru", searchSuggestions: false,
      },
    }),
    test: { keychain: "file", appDialog: "1" },
    instance: { syncFolder: join(data, "Sync"), cliHome: join(data, "CLI") },
    files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
    env: { HOME: data, CFFIXED_USER_HOME: data, YUKON_TEST_INPUT: "1", YUKON_FRAME_TAP: "" },
  };
}

async function exercise(data, ctl, declared) {
  const prompt = join(data, "dialog.json");
  const entry = () => read(join(data, "PluginsV3/grants.json"))?.plugins?.[id];
  const record = () => read(join(data, "PluginStorage", id, "kv.json"));
  const input = (window, ...actions) => ctl.must("input", { window, actions });
  const toggle = () => input("settings", { type: "click", native: true, x: 816, y: 246 });
  const privateWindow = await ctl.must("windows.create", { profile: "default", private: true, url: "about:blank" });
  assert.equal(privateWindow.private, true);
  await sleep(950);
  await input("w1", { type: "key", key: "cmd-," });
  await sleep(950);
  await input("settings", { type: "move", x: 86, y: 383 }, { type: "click", x: 86, y: 383 });
  await sleep(850);
  assert.equal(read(prompt), null);
  assert.equal(record(), null);
  await toggle();
  const dialog = await until(() => read(prompt), "plugin consent dialog", 5000);
  validatePrompt(dialog, declared);
  await sleep(600);
  assert.equal(record(), null);
  assert.ok(!entry()?.enabled);
  writeFileSync(prompt + ".pick", "confirm\n", { flag: "wx" });
  await toggle();
  await until(() => record()?.count && entry()?.enabled, "plugin activation", 8000);
  assert.ok(!existsSync(prompt + ".pick"));
  assert.deepEqual(read(prompt), dialog);
  verifyAccess(entry(), record(), declared);
  await ctl.must("new_tab", { window: "w1", url: "about:blank" });
  await until(() => record()?.opened === 1, "tab event", 5000);
  await toggle();
  await until(() => entry()?.enabled === false, "plugin deactivation", 5000);
  const stopped = record();
  await ctl.must("new_tab", { window: "w1", url: "about:blank" });
  await sleep(1000);
  assert.deepEqual(record(), stopped);
  return stopped;
}

async function run(declared) {
  const bundle = buildPath();
  assert.equal(process.platform, "darwin");
  assert.equal(realpathSync(bundle), bundle);
  const data = mkdtempSync(join(realpathSync(homedir()), ".yu-grant-"));
  let app, ctl;
  await withCleanup(async () => {
    const opts = prepare(data, declared);
    let stopped;
    for (const stage of ["first", "restart"]) {
      app = await launch(bundle, opts);
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
      if (stage === "first") {
        stopped = await exercise(data, ctl, declared);
      } else {
        await ctl.must("new_tab", { window: "w1", url: "about:blank" });
        await sleep(1400);
        assert.equal(read(join(data, "PluginsV3/grants.json")).plugins[id].enabled, false);
        assert.deepEqual(read(join(data, "PluginStorage", id, "kv.json")), stopped);
      }
      ctl.close();
      assert.equal((await app.quit()).how, "quit");
      delete opts.session;
    }
    console.log(JSON.stringify({ declared, ...stopped, disabledAfterRestart: true }));
  }, async () => {
    ctl?.close();
    try {
      if (app && !app.exited) await app.quit();
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length === 3 && process.argv[2] === "--run") {
    await run(false);
    await run(true);
  } else {
    console.error("node scripts/verification/plugin-consent.mjs --run");
    process.exitCode = 2;
  }
}
