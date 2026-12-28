import assert from "node:assert/strict";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { checkReceipt, copyProfile, ensureUpgrade, options, treeDigest, verifyState } from "./install-cycle.mjs";

const receipt = {
  build: "13773", version: "0.3.0", platform: "mac-arm64",
  executableSha256: "a".repeat(64), embeddedEngineSha256: "b".repeat(64),
};

test("the receipt must match the build, version and both binaries in the installed copy", () => {
  checkReceipt(receipt, { ...receipt });
  assert.throws(() => checkReceipt(receipt, {}));
  for (const key of Object.keys(receipt)) {
    assert.throws(() => checkReceipt(receipt, { ...receipt, [key]: "other" }));
    assert.throws(() => checkReceipt({ ...receipt, [key]: undefined }, { ...receipt, [key]: undefined }));
  }
  assert.throws(() => checkReceipt({ ...receipt, build: "1.5" }, { ...receipt, build: "1.5" }));
});

test("a same-build rehearsal and a downgrade cannot pass as an upgrade", () => {
  ensureUpgrade(receipt, { ...receipt, build: "13774", executableSha256: "c".repeat(64) });
  assert.throws(() => ensureUpgrade(receipt, receipt));
  assert.throws(() => ensureUpgrade(receipt, { ...receipt, build: "13774" }));
  assert.throws(() => ensureUpgrade(receipt, { ...receipt, build: "999", executableSha256: "c".repeat(64) }));
});

test("launch uses disposable storage and mock credentials, with no profile reseed after update", () => {
  for (const stage of ["clean", "seed", "upgrade", "reinstall", "rollback"]) {
    const opts = options("/scratch", stage);
    assert.equal(opts.test.keychain, "file");
    assert.equal(opts.env.HOME, opts.data);
    assert.equal(opts.env.CFFIXED_USER_HOME, opts.data);
    assert.equal(opts.instance.syncFolder, join(opts.data, "Sync"));
    assert.ok(opts.args.includes("--disable-sync"));
    assert.ok(opts.args.includes("--use-mock-keychain"));
    assert.ok(opts.args.includes("--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"));
    assert.equal(opts.data, join("/scratch", stage === "clean" ? "empty" : "d"));
    assert.equal(Boolean(opts.session), stage === "seed");
    assert.equal(Boolean(opts.onboarded), stage === "seed");
    assert.equal(opts.fresh, undefined);
  }
  assert.throws(() => options("/scratch", "invalid"));
});

test("tree check detects moved and changed nested files without following a profile link", t => {
  const dir = mkdtempSync(join(tmpdir(), "yu-check-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const profile = join(dir, "data");
  mkdirSync(join(profile, "Chromium"), { recursive: true });
  const outside = join(dir, "outside");
  writeFileSync(outside, "keep");
  symlinkSync(outside, join(profile, "link"));
  const bookmark = join(profile, "Chromium", "Bookmarks");
  writeFileSync(bookmark, "ABC");
  chmodSync(profile, 0o700);
  const saved = treeDigest(profile);
  chmodSync(profile, 0o750);
  assert.notEqual(treeDigest(profile), saved);
  chmodSync(profile, 0o700);
  writeFileSync(outside, "updated");
  assert.equal(treeDigest(profile), saved);
  writeFileSync(bookmark, "DEF");
  assert.notEqual(treeDigest(profile), saved);
  rmSync(bookmark);
  writeFileSync(join(profile, "Bookmarks"), "ABC");
  assert.notEqual(treeDigest(profile), saved);
  assert.equal(readFileSync(outside, "utf8"), "updated");
});

test("wrong profile, changed bookmark or new settings on rollback cannot pass", () => {
  const before = { user: "A", bookmark: { id: "1", url: "https://yukon.invalid/" }, settings: { browserTheme: "canoe" } };
  verifyState(before, structuredClone(before));
  for (const key of Object.keys(before)) assert.throws(() => verifyState(before, { ...before, [key]: null }));
});

test("backup preserves profile modes even under a restrictive umask and never overwrites a destination", { skip: process.platform !== "darwin" }, t => {
  const root = mkdtempSync(join(realpathSync(tmpdir()), "yu-modes-"));
  t.after(() => rmSync(root, { recursive: true }));
  const profile = join(root, "profile");
  const copy = join(root, "copy");
  mkdirSync(join(profile, "Chromium"), { recursive: true });
  chmodSync(join(profile, "Chromium"), 0o755);
  writeFileSync(join(profile, "session.json"), "{}");
  const mask = process.umask(0o077);
  try {
    const digest = copyProfile(profile, copy);
    assert.equal(digest, treeDigest(profile));
    assert.equal(digest, treeDigest(copy));
    assert.throws(() => copyProfile(profile, copy));
  } finally {
    process.umask(mask);
  }
});
