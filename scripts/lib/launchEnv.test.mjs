import assert from "node:assert/strict";
import { test } from "node:test";
import { launchVariables, mergeLaunchEnv, scratchInstance, testCopyArgs, testCopyLaunch } from "./launchEnv.mjs";

test("an extra YUKON_INSTANCE adds to the defaults instead of replacing them", () => {
  const base = { YUKON_BACKGROUND: "1", ...launchVariables({ instance: { updateFeed: "http://127.0.0.1:1/appcast.xml", allowOcclusion: true } }) };
  const merged = mergeLaunchEnv(base, { YUKON_INSTANCE: "chromiumSwitches=--enable-features=A,B --x" });
  assert.equal(merged.YUKON_BACKGROUND, "1");
  assert.equal(merged.YUKON_INSTANCE, "updateFeed=http://127.0.0.1:1/appcast.xml,allowOcclusion,chromiumSwitches=--enable-features=A,B --x");
});

test("a later entry for the same key wins, and test, trace and switch lists merge the same way", () => {
  const merged = mergeLaunchEnv(
    launchVariables({ instance: { downloadsDir: "/a" }, test: { reauth: "granted" }, trace: ["pip"], switchOverrides: { launchTab: false } }),
    { YUKON_INSTANCE: "downloadsDir=/b", YUKON_TEST: "keychain=file", YUKON_TRACE: "visibility,pip", YUKON_SWITCHES: "launchTab=on,webkitSignIn=on" },
  );
  assert.equal(merged.YUKON_INSTANCE, "downloadsDir=/b");
  assert.equal(merged.YUKON_TEST, "reauth=granted,keychain=file");
  assert.equal(merged.YUKON_TRACE, "pip,visibility");
  assert.equal(merged.YUKON_SWITCHES, "launchTab=on,webkitSignIn=on");
});

test("repeated entries of one variable each add their keys", () => {
  const merged = mergeLaunchEnv({ YUKON_INSTANCE: "allowAudio" }, { YUKON_INSTANCE: "allowOcclusion" }, { YUKON_TEST: "reauth=granted" }, { YUKON_TEST: "contextMenu" });
  assert.equal(merged.YUKON_INSTANCE, "allowAudio,allowOcclusion");
  assert.equal(merged.YUKON_TEST, "reauth=granted,contextMenu");
});

test("other variables pass through, a null one included (it unsets the variable)", () => {
  assert.deepEqual(mergeLaunchEnv({ HOME: "/h", YUKON_DATA_DIR: "/d" }, { YUKON_DATA_DIR: null }), { HOME: "/h", YUKON_DATA_DIR: null });
});

test("a comma-holding value stops at the next key the app knows", () => {
  const merged = mergeLaunchEnv({ YUKON_TEST: "liveMock=http://x/a,b" }, { YUKON_TEST: "appMenu" }, { YUKON_TEST: "importDiaWindows=2" });
  assert.equal(merged.YUKON_TEST, "liveMock=http://x/a,b,appMenu,importDiaWindows=2");
});

test("a scratch instance downloads into its own data folder unless the launch names another, never the real ~/Downloads", () => {
  assert.equal(scratchInstance("/tmp/x/data").downloadsDir, "/tmp/x/data/Downloads");
  assert.deepEqual(scratchInstance("/tmp/x/data", { jsLocation: "localhost:1" }), { downloadsDir: "/tmp/x/data/Downloads", jsLocation: "localhost:1" });
  assert.equal(scratchInstance("/tmp/x/data", { downloadsDir: "/tmp/elsewhere" }).downloadsDir, "/tmp/elsewhere");
  assert.match(launchVariables({ instance: scratchInstance("/tmp/x/data") }).YUKON_INSTANCE, /^downloadsDir=\/tmp\/x\/data\/Downloads$/);
});

test("a test copy starts with Cast off, so macOS never asks for the local network, unless the test is about Cast", () => {
  assert.deepEqual(testCopyArgs(), ["--disable-features=MediaRouter"]);
  assert.deepEqual(testCopyArgs(["--disable-features=A", "page.html"]), ["--disable-features=MediaRouter", "--disable-features=A", "page.html"]);
  assert.deepEqual(testCopyArgs(["--x"], { cast: true }), ["--x"]);
  assert.deepEqual(testCopyArgs([], { env: launchVariables({ test: { reauth: "granted", mediaRouteProvider: true } }) }), []);
  assert.deepEqual(testCopyArgs([], { env: { YUKON_TEST: "reauth=granted" } }), ["--disable-features=MediaRouter"]);
});

test("a launch keeps Cast on when either of a test's two ways to set test options asks for it", () => {
  const base = launchVariables({ test: { reauth: "granted" } });
  assert.deepEqual(testCopyLaunch(base, { env: { YUKON_TEST: "mediaRouteProvider" }, args: ["--x"] }), { env: { YUKON_TEST: "reauth=granted,mediaRouteProvider" }, args: ["--x"] });
  assert.deepEqual(testCopyLaunch(launchVariables({ test: { mediaRouteProvider: true } }), { env: { YUKON_TEST: "reauth=granted" } }).args, []);
  assert.deepEqual(testCopyLaunch(base, { args: ["--x"] }).args, ["--disable-features=MediaRouter", "--x"]);
});
