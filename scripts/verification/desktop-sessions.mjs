import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl, gpuiSeedSession, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { options } from "./install-cycle.mjs";
import { backupFiles } from "./persistence.mjs";
import { buildPath } from "./scenario.mjs";

const base = "https://sessions.invalid/";
const active = "t-seed";
const earlier = base + "earlier";
const later = base + "later";

function parked(name, at) {
  return {
    ownerCreatedAt: 0,
    before: active,
    after: null,
    closed: {
      id: "park-" + name, tabId: "tab-" + name, windowId: "w-bench",
      tab: { profileId: "default", url: base + name, title: name },
      index: 1, profileIndex: 1, closedAt: 1,
    },
    ...(at ? { wake: { at, batch: "batch-" + name } } : {}),
  };
}

function fixture(now) {
  const session = gpuiSeedSession("about:blank", {
    restoreSession: true, warnBeforeQuitting: false, language: "ru",
  });
  session.yukonTabParking = {
    version: 1,
    entries: [parked("earlier", now - 60_000), parked("later", now + 8_000), parked("manual")],
  };
  return session;
}

async function checkTabs(control, expected) {
  let tabs;
  for (let i = 0; i < 160; i++) {
    tabs = await control.must("list_tabs");
    if (tabs.length >= expected.length + 1) break;
    await sleep(100);
  }
  assert.deepEqual(tabs.filter(t => t.active).map(t => t.id), [active]);
  assert.deepEqual(tabs.filter(t => t.id !== active).map(t => t.url).sort(), expected);
}

async function round(bundle, opts, first) {
  const app = await launch(bundle, opts);
  await withCleanup(async () => {
    const ctl = await GpuiControl.open(opts.data, { timeoutMs: 15_000, alive: () => !app.exited });
    try {
      const deadline = opts.session?.yukonTabParking.entries[1].wake.at;
      if (first && Date.now() < deadline) await checkTabs(ctl, [earlier]);
      await checkTabs(ctl, [earlier, later]);
      if (first) assert.ok(Date.now() >= deadline, "A scheduled tab appeared before its deadline");
    } finally { ctl.close(); }
  }, async () => {
    if (!app.exited) assert.equal((await app.quit()).how, "quit");
    assert.ok(app.exited);
  });
  const saved = readFileSync(join(opts.data, "session.json"), "utf8");
  const entries = JSON.parse(saved).yukonTabParking.entries;
  assert.deepEqual(entries.map(row => row.closed.id), ["park-manual"]);
  assert.equal(entries[0].wake, undefined);
  return saved;
}

function prepare(root) {
  const opts = options(root, "clean");
  mkdirSync(opts.data, { recursive: true, mode: 0o700 });
  writeGpuiAccess(opts.data);
  writeFileSync(join(opts.data, "telemetry.json"), JSON.stringify({
    sharing: false, installId: null, decidedAt: 1, askDoneAt: 1,
  }));
  return opts;
}

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const root = mkdtempSync(join(homedir(), ".yu-sess-"));
  await withCleanup(async () => {
    const opts = prepare(root);
    await round(bundle, { ...opts, onboarded: true, session: fixture(Date.now()) }, true);
    const saved = await round(bundle, opts, false);
    const fallback = prepare(join(root, "backup"));
    await round(bundle, { ...fallback, onboarded: true, files: backupFiles(saved, Date.now()) }, false);
  }, () => rmSync(root, { recursive: true }));
  console.log("Проверены просроченная и будущая вкладки, фокус, полка без таймера, перезапуск и восстановление из резервной копии.");
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv[2] === "--run") await run();
  else console.log("Для запуска с временным профилем используйте --run.");
}
