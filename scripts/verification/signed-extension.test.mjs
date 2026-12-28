import assert from "node:assert/strict";
import { generateKeyPairSync } from "node:crypto";
import test from "node:test";
import { signArchive, signedFixture, signedOptions, signedVerdict } from "./signed-extension.mjs";

test("signed test releases share the publisher's extension id across versions", () => {
  const keys = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  const a = signedFixture({ name: "Sample", version: "1.0" }, keys);
  const b = signedFixture({ name: "Sample", version: "1.1" }, keys);
  assert.match(a.id, /^[a-p]{32}$/);
  assert.equal(a.id, b.id);
  assert.notEqual(a.id, signedFixture({ name: "Sample", version: "1.0" }).id);
  assert.notDeepEqual(a.bytes, b.bytes);
  for (const { bytes } of [a, b]) {
    assert.equal(bytes.toString("ascii", 0, 4), "Cr24");
    assert.equal(bytes.readUInt32LE(4), 3);
    assert.equal(bytes.readUInt32LE(12 + bytes.readUInt32LE(8)), 0x04034b50);
    assert.equal(bytes.includes("PRIVATE KEY"), false);
  }
});

test("signing an extension archive preserves the ZIP and the issuer's ID", () => {
  const keys = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  const original = signedFixture({ name: "Sample", version: "2.0" }, keys);
  const zip = original.bytes.subarray(12 + original.bytes.readUInt32LE(8));
  const signed = signArchive(zip, keys);
  assert.equal(signed.id, original.id);
  assert.deepEqual(signed.bytes.subarray(12 + signed.bytes.readUInt32LE(8)), zip);
  assert.throws(() => signArchive(Buffer.from("not a zip")));
});

test("the signed visual fixture can include a local icon", () => {
  const { bytes } = signedFixture({ name: "Полка", version: "1.0.0", permissions: ["activeTab"], icon: Buffer.from("icon") });
  assert.ok(bytes.includes("shelf.png"));
});

test("signed probes isolate the profile and proxy without loading unpacked extensions", () => {
  const opts = signedOptions("/tmp/QA", { host: "127.0.0.1:8600", path: "/qa" });
  assert.equal(opts.data, "/tmp/QA");
  assert.equal(opts.env.HOME, opts.data);
  assert.equal(opts.env.CFFIXED_USER_HOME, opts.data);
  assert.equal(opts.env.YUKON_TEST_RENDER_HIDDEN, "1");
  assert.equal(opts.test.keychain, "file");
  assert.equal(opts.instance.syncFolder, "/tmp/QA/Sync");
  assert.equal(opts.args.some(arg => /--load-extension|--no-sandbox|developer-mode/.test(arg)), false);
  assert.ok(opts.args.includes("--use-mock-keychain"));
  assert.ok(opts.args.includes("--proxy-server=http://127.0.0.1:8600"));
  assert.ok(opts.args.includes("--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"));
});

test("an advertised update alone never proves signed delivery, activation or removal", () => {
  const row = { samples: 1, maxChildren: 1, errors: {}, rejected: 0, downloads: 0, requests: 0, current: 0 };
  const installed = { version: "1.0", enabled: true, blockedByPolicy: false };
  const updated = { ...installed, version: "1.1" };
  const result = {
    install: row, check: { ...row, requests: 1, downloads: 1 }, upgrade: row, restart: row, remove: row,
    afterRemoval: row, installed, upgraded: updated, restarted: updated, removed: true, stillRemoved: true, status: "update_available",
  };
  assert.equal(signedVerdict(result).complete, true);
  for (const changes of [
    { installed: null }, { installed: updated }, { upgraded: installed }, { restarted: installed },
    { restarted: { ...updated, blockedByPolicy: true } }, { upgraded: { ...updated, enabled: false } },
    { removed: false }, { stillRemoved: false }, { afterRemoval: { ...row, current: 1 } }, { status: "no_update" }, { check: { ...row, requests: 1 } },
    { check: { ...row, downloads: 1 } }, { check: row }, { install: { ...row, rejected: 1 } },
    { remove: { ...row, errors: { ownership: 1 } } }, { install: { ...row, downloads: 1 } },
    { upgrade: { ...row, samples: 0 } }, { restart: { ...row, maxChildren: 0 } },
  ]) assert.equal(signedVerdict({ ...result, ...changes }).complete, false);
});

test("an incomplete download must leave the original version active across restart", () => {
  const row = { samples: 1, maxChildren: 2, errors: {}, rejected: 0, downloads: 0, requests: 0, current: 0 };
  const original = { version: "1.0", enabled: true, blockedByPolicy: false };
  const result = {
    truncated: true, install: row, check: { ...row, requests: 1, downloads: 1 }, upgrade: row,
    restart: { ...row, requests: 1 }, remove: row, afterRemoval: row,
    installed: original, upgraded: original, restarted: original, removed: true, stillRemoved: true, status: "update_available",
  };
  const report = signedVerdict(result);
  assert.equal(report.complete, true);
  assert.equal(report.delivered, false);
  assert.equal(report.retained, true);
  for (const change of [
    { truncated: false }, { status: "no_update" }, { status: "throttled" }, { restart: row }, { status: "error" }, { check: { ...row, requests: 1 } },
    { upgraded: { ...original, version: "1.1" } }, { restarted: { ...original, enabled: false } },
    { restart: { ...row, current: 1 } }, { afterRemoval: { ...row, requests: 1 } }, { stillRemoved: false },
  ]) assert.equal(signedVerdict({ ...result, ...change }).complete, false);
});

test("the update fixture can only use a local worker and a loopback update URL", () => {
  const manifest = { name: "Sample", version: "1.0" };
  const script = "ab123.js", url = "http://127.0.0.1:8081/cafe/update.xml";
  assert.ok(signedFixture({ ...manifest, probe: { script, url } }).bytes.includes(script));
  for (const probe of [{ script: "../a.js", url }, { script, url: "https://example.invalid/abc/update.xml" }])
    assert.throws(() => signedFixture({ ...manifest, probe }), assert.AssertionError);
});


test("a mismatched signing identity cannot produce a test release", () => {
  const { publicKey } = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  const { privateKey } = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  assert.throws(() => signedFixture({ name: "Sample", version: "1.0" }, { publicKey, privateKey }), assert.AssertionError);
});

test("a startup update requires a fresh automatic check and delivery without a manual trigger", () => {
  const row = { samples: 1, maxChildren: 2, errors: {}, rejected: 0, downloads: 0, requests: 0, current: 0 };
  const updated = { version: "1.1", enabled: true, blockedByPolicy: false };
  const result = {
    startup: true, install: row, check: { ...row, requests: 1, downloads: 1 }, upgrade: row,
    restart: { ...row, current: 1 }, remove: row, afterRemoval: row,
    installed: { ...updated, version: "1.0" }, upgraded: updated, restarted: updated, removed: true, stillRemoved: true,
  };
  assert.equal(signedVerdict(result).complete, true);
  for (const change of [
    { startup: false }, { status: "update_available" }, { truncated: true }, { check: row },
    { check: { ...row, requests: 1 } }, { check: { ...row, downloads: 1 } },
    { restart: { ...row, requests: 1 } }, { upgraded: result.installed }, { restarted: result.installed },
  ]) assert.equal(signedVerdict({ ...result, ...change }).complete, false);
});
