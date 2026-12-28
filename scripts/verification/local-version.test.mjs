import assert from "node:assert/strict";
import test from "node:test";
import { assertManual, localVersion } from "./local-version.mjs";

const plist = { CFBundleShortVersionString: "0.3.0", CFBundleVersion: "14101" };
const receipt = { version: "0.3.0", build: "14101" };
const manual = { buildConfigured: false, startsOnLaunch: false, started: false, backendStart: null };

test("local checks require matching, complete package metadata without an updater feed or key", () => {
  assert.deepEqual(localVersion(plist, receipt), receipt);
  for (const change of [
    { CFBundleShortVersionString: "0.3.1" }, { CFBundleVersion: "14102" },
    { CFBundleVersion: "" }, { CFBundleShortVersionString: null },
    { SUFeedURL: "https://example.invalid/" }, { SUPublicEDKey: "configured" },
  ]) assert.throws(() => localVersion({ ...plist, ...change }, receipt), assert.AssertionError);
});

test("the local updater must remain absent even when the framework is installed", () => {
  for (const backendAvailable of [false, true]) assertManual({ ...manual, backendAvailable }, 0);
  for (const change of [
    { buildConfigured: true }, { startsOnLaunch: true }, { started: true },
    { backendStart: "notTried" }, { canCheck: true }, { channel: "stable" }, { channel: "nightly" },
  ]) assert.throws(() => assertManual({ ...manual, ...change }, 0), assert.AssertionError);
  assert.throws(() => assertManual(manual, 1), assert.AssertionError);
});
