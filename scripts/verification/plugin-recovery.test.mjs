import assert from "node:assert/strict";
import test from "node:test";
import { assertStage, recoveryOptions } from "./plugin-recovery.mjs";

test("plugin recovery requires the same profile and bookmark around a proven activation failure", () => {
  const expected = { profile: "River", bookmark: { id: "b", parent: "p", title: "Marker", url: "https://river.invalid/" } };
  const base = { ...expected, settings: { browserTheme: "carbon", appearance: "dark" } };
  const failure = "yukon-recovery-test didn't start: main.ts: Error: YUKON_FIXTURE_FAILURE";
  const cases = [
    ["enabled", true, 1, ""],
    ["paused", true, 1, "yukon-recovery-test skipped: Safe Mode is on."],
    ["resumed", true, 2, ""],
    ["broken", true, 2, failure],
    ["disabled", false, 2, failure],
    ["restart", false, 2, "yukon-recovery-test skipped: Turned off in Settings › Plugins."],
  ];
  assert.throws(() => assertStage("other", { ...base, enabled: true, starts: 2, log: "" }, expected));
  for (const [stage, enabled, starts, log] of cases) {
    const actual = { ...base, enabled, starts, log };
    assertStage(stage, actual, expected);
    for (const change of [
      { enabled: !enabled }, { starts: starts + 1 }, { starts: 0 }, { profile: "Other" },
      { settings: { ...actual.settings, appearance: "light" } }, { bookmark: null },
      { settings: { ...actual.settings, browserTheme: "canoe" } },
      ...Object.keys(expected.bookmark).map(key => ({ bookmark: { ...expected.bookmark, [key]: "other" } })),
    ]) assert.throws(() => assertStage(stage, { ...actual, ...change }, expected));
    if (log) {
      for (const text of ["", log.replace("yukon-recovery-test", "another-plugin"), log.split(":")[0]]) {
        assert.throws(() => assertStage(stage, { ...actual, log: text }, expected));
      }
    }
  }
});

test("the fixture accepts no real profile data or credentials and never reseeds on restart", () => {
  const root = "/tmp/recovery";
  const opts = recoveryOptions(root, "enabled");
  assert.equal(opts.data, root);
  assert.equal(opts.env.HOME, root);
  assert.equal(opts.env.CFFIXED_USER_HOME, root);
  assert.equal(opts.test.keychain, "file");
  assert.equal(opts.test.appDialog, "1");
  assert.equal(opts.instance.syncFolder, root + "/Sync");
  assert.ok(opts.args.includes("--use-mock-keychain"));
  assert.ok(opts.args.includes("--disable-sync"));
  assert.equal(opts.session.tabs[0].url, "about:blank");
  assert.equal(opts.files["telemetry.json"].sharing, false);
  for (const stage of ["paused", "resumed", "broken", "restart"]) {
    const again = recoveryOptions(root, stage);
    assert.equal(again.session, undefined);
    assert.equal(again.files, undefined);
    assert.equal(again.env.YUKON_SAFE_MODE === "1", stage === "paused");
  }
});
