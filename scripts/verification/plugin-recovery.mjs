import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { validatePrompt } from "./plugin-consent.mjs";
import { buildPath } from "./scenario.mjs";

const id = "yukon-recovery-test";
const code = `
  import { get, set } from "yukon/storage";
  get("starts").then(count => set("starts", (count ?? 0) + 1));
`;
const fault = "throw new Error('YUKON_FIXTURE_FAILURE');";
const expectedSettings = { browserTheme: "carbon", appearance: "dark" };
const read = path => existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : null;
const granted = data => read(join(data, "PluginsV3/grants.json"))?.plugins?.[id]?.enabled;
const starts = data => read(join(data, "PluginStorage", id, "kv.json"))?.starts;
const entry = data => join(data, "Plugins", id, "main.ts");
const failure = /yukon-recovery-test didn't start: main\.ts: .*YUKON_FIXTURE_FAILURE/;
const stages = {
  enabled: { starts: 1, enabled: true },
  paused: { starts: 1, enabled: true, message: /yukon-recovery-test skipped: Safe Mode is on\./ },
  resumed: { starts: 2, enabled: true },
  broken: { starts: 2, enabled: true, message: failure },
  disabled: { starts: 2, enabled: false, message: failure },
  restart: { starts: 2, enabled: false, message: /yukon-recovery-test skipped: Turned off in Settings › Plugins\./ },
};

export function assertStage(stage, snapshot, expected) {
  assert.ok(Object.hasOwn(stages, stage));
  const state = stages[stage];
  assert.deepEqual(snapshot.settings, expectedSettings);
  assert.equal(snapshot.profile, expected.profile);
  assert.deepEqual(snapshot.bookmark, expected.bookmark);
  assert.equal(snapshot.starts, state.starts);
  assert.equal(snapshot.enabled, state.enabled);
  if (state.message) assert.match(snapshot.log, state.message);
}

export function recoveryOptions(data, stage) {
  const opts = {
    data, log: join(data, stage + ".log"),
    test: { keychain: "file", appDialog: "1", systemMediaPermission: "denied", screenRecording: "denied", systemLocationPermission: "denied" },
    instance: { syncFolder: join(data, "Sync"), cliHome: join(data, "CLI") },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain", "--host-resolver-rules=MAP * ~NOTFOUND"],
    env: {
      HOME: data, CFFIXED_USER_HOME: data, YUKON_TEST_INPUT: "1", YUKON_TEST_RENDER_HIDDEN: "1",
      YUKON_LOG: "error,yukon_app::plugins::v3=info", YUKON_FRAME_TAP: "",
    },
  };
  if (stage === "paused") opts.env.YUKON_SAFE_MODE = "1";
  if (stage === "enabled") {
    opts.onboarded = true;
    opts.files = { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } };
    opts.session = session({
      profiles: ["River"], windows: [{ id: "w1", frame: [20, 40, 1360, 852] }],
      tabs: [{ id: "one", url: "about:blank", title: "Yukon" }],
      settings: {
        restoreSession: true, cliControl: true, warnBeforeQuitting: false, warnBeforeClosingWindow: false,
        language: "ru", searchSuggestions: false, ...expectedSettings,
      },
    });
  }
  return opts;
}

function prepare(data) {
  const dir = join(data, "Plugins", id);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "plugin.json"), JSON.stringify({
    manifest: 3, id, name: "Yukon QA", version: "1.0.0", description: "Yukon QA", main: "main.ts",
    capabilities: { tabs: true, privateWindows: false },
  }), { flag: "wx" });
  writeFileSync(entry(data), code, { flag: "wx" });
  writeGpuiAccess(data);
}

async function switchPlugin(ctl, data, enable) {
  const input = (window, ...actions) => ctl.must("input", { window, actions });
  const toggle = () => input("settings", { type: "click", native: true, x: 816, y: 246 });
  await sleep(950);
  await input("w1", { type: "key", key: "cmd-," });
  await sleep(950);
  await input("settings", { type: "move", x: 86, y: 383 }, { type: "click", x: 86, y: 383 });
  await sleep(850);
  await toggle();
  if (enable) {
    const prompt = join(data, "dialog.json");
    validatePrompt(await until(() => read(prompt), "plugin request", 5000), false);
    assert.ok(!granted(data));
    assert.equal(starts(data), undefined);
    await sleep(600);
    writeFileSync(prompt + ".pick", "confirm\n", { flag: "wx" });
    await toggle();
    await until(() => starts(data) === 1, "plugin load", 8000);
    assert.ok(!existsSync(prompt + ".pick"));
  }
  await until(() => granted(data) === enable, "plugin permission", 5000);
}

async function seed(ctl) {
  const title = randomUUID();
  const parent = (await ctl.must("bookmarks.addFolder", { title: "Recovery" })).id;
  const url = "https://recovery.invalid/" + title;
  const bookmark = await ctl.must("bookmarks.add", { parent, title, url });
  assert.ok(bookmark.id && parent);
  assert.equal(bookmark.url, url);
  assert.equal(bookmark.parent, parent);
  assert.equal(bookmark.title, title);
  return { profile: "River", bookmark };
}

async function verify(stage, ctl, data, log, expected) {
  const profiles = await ctl.must("profiles.list");
  const snapshot = {
    profile: profiles.find(p => p.id === "default")?.name,
    settings: await ctl.must("settings.get", { keys: Object.keys(expectedSettings) }),
    bookmark: await ctl.must("bookmarks.get", { id: expected.bookmark.id }),
    starts: starts(data), enabled: granted(data), log: log(),
  };
  assertStage(stage, snapshot, expected);
  console.log(JSON.stringify({ stage, starts: snapshot.starts, enabled: snapshot.enabled, profileIntact: true }));
}

async function run() {
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  assert.equal(signatureProblem(signatureOf(source)), null);
  const root = mkdtempSync(join(realpathSync(homedir()), ".yu-pr-"));
  const data = join(root, "d");
  const bundle = join(root, "Yukon.app");
  let app, ctl, expected;
  await withCleanup(async () => {
    assert.equal(statSync(root).mode & 0o777, 0o700);
    cloneTree(source, bundle);
    assert.equal(signatureProblem(signatureOf(bundle)), null);
    prepare(data);
    for (const stage of ["enabled", "paused", "resumed", "broken", "restart"]) {
      const opts = recoveryOptions(data, stage);
      if (stage === "broken") writeFileSync(entry(data), fault);
      if (stage === "restart") writeFileSync(entry(data), code);
      app = await launch(bundle, opts);
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
      const log = () => readFileSync(opts.log, "utf8");
      if (stage === "enabled") {
        expected = await seed(ctl);
        await switchPlugin(ctl, data, true);
      }
      if (stage === "resumed") await until(() => starts(data) === 2, "resume after safe mode", 8000);
      const { message } = stages[stage];
      if (message) await until(() => message.test(log()), stage + " launch diagnosis", 8000, 80);
      await verify(stage, ctl, data, log, expected);
      if (stage === "broken") {
        await switchPlugin(ctl, data, false);
        await verify("disabled", ctl, data, log, expected);
      }
      ctl.close();
      ctl = undefined;
      assert.equal((await app.quit()).how, "quit");
      assert.ok(app.exited);
      assert.equal(starts(data), stages[stage].starts);
    }
  }, async () => {
    ctl?.close();
    if (app && !app.exited) await app.quit();
    if (!app || app.exited) {
      const forgotten = !existsSync(bundle) || forgetAppsChecked([bundle]).ok;
      rmSync(root, { recursive: true, force: true });
      assert.ok(forgotten);
    }
  });
  assert.ok(!existsSync(root));
  console.log(JSON.stringify({ complete: true, launches: 5, removed: true }));
}

if (process.argv[1] === import.meta.filename) {
  assert.deepEqual(process.argv.slice(2), ["--run"], "node scripts/verification/plugin-recovery.mjs --run");
  await run();
}
