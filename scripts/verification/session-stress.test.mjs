import assert from "node:assert/strict";
import test from "node:test";
import { checkLoad, checkRestore, checkStop, launchOptions } from "./session-stress.mjs";

const base = "http://127.0.0.1:33333";
const tabs = [1, 2, 3].map(n => ({ id: String(n), url: base + "/" + n }));
const targets = tabs.map(({ url }) => ({ type: "page", url }));
const app = {
  pid: process.pid + 1, binary: "/private/yu/Yukon.app/Contents/MacOS/yukon", data: "/private/yu/d", stillOwned: () => true,
};

test("the second launch reuses the test session, never seeds the expected restored tabs", () => {
  const first = launchOptions(app.data, base, true);
  const second = launchOptions(app.data, base, false);
  assert.equal(first.session.tabs.length, 1);
  assert.equal(first.session.settings.restoreSession, true);
  for (const opts of [first, second]) {
    assert.equal(opts.env.HOME, app.data);
    assert.equal(opts.env.CFFIXED_USER_HOME, app.data);
    assert.equal(opts.test.keychain, "file");
    assert.ok(opts.args.includes("--use-mock-keychain"));
    assert.ok(opts.args.includes("--disable-sync"));
    assert.ok(opts.args.includes("--mute-audio"));
    assert.ok(opts.args.includes("--proxy-server=http://127.0.0.1:1"));
    assert.equal(opts.instance.syncFolder, app.data + "/Sync");
  }
  for (const property of ["files", "session", "onboarded"]) assert.ok(!(property in second));
});

test("the stop guard rejects another binary, profile, recycled PID or invalid PID", () => {
  checkStop(app, "/private/yu");
  for (const patch of [{ binary: "/Applications/Yukon.app/Contents/MacOS/yukon" }, { data: "/home/other" },
    { stillOwned: () => false }, { pid: 0 }, { pid: -1 }, { pid: 1 }, { pid: process.pid }]) {
    assert.throws(() => checkStop({ ...app, ...patch }, "/private/yu"));
  }
});

test("all expected tabs need distinct live pages", () => {
  checkLoad(base, 3, tabs, targets);
  assert.throws(() => checkLoad(base, 3, tabs, targets.slice(1)));
  assert.throws(() => checkLoad(base, 3, tabs, [targets[0], targets[0], targets[2]]));
  assert.throws(() => checkLoad(base, 3, [...tabs.slice(0, 2), tabs[0]], targets));
});

test("restore catches missing tabs, reordered pages, a different active tab and extra windows", () => {
  const expected = [{ id: "w1", active: "1", tabs }, { id: "w2", active: "a", tabs: [{ id: "a", url: base + "/4" }] }];
  checkRestore(expected, structuredClone(expected));
  for (const broken of [[expected[0], expected[0]], [expected[0], { ...expected[1], active: "missing" }],
    [{ ...expected[0], tabs: [...tabs, ...tabs] }, expected[1]]]) {
    assert.throws(() => checkRestore(broken, structuredClone(broken)));
  }
  for (const rows of [expected.slice(1), [...expected, expected[0]],
    [{ ...expected[0], active: "2" }, expected[1]], [{ ...expected[0], tabs: [...tabs].reverse() }, expected[1]]]) {
    assert.throws(() => checkRestore(expected, rows));
  }
});
