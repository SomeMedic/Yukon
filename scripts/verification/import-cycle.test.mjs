import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { checkHistory, options, prepareSource } from "./import-cycle.mjs";

test("the importer receives only a synthetic browser profile without saved credentials", t => {
  const root = mkdtempSync(join(tmpdir(), "yu-fixture-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const home = join(root, "home");
  assert.throws(() => prepareSource(home, "../Chrome"), /Only repository/);
  assert.equal(existsSync(home), false);
  const verify = prepareSource(home, "Firefox");
  assert.throws(() => prepareSource(home, "Google/Chrome"), { code: "EEXIST" });
  const files = folder => readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile()).map(entry => entry.name).sort();
  assert.deepEqual(files(home), ["places.sqlite", "places.sqlite-wal", "profiles.ini", "recovery.jsonlz4"]);
  verify();
  writeFileSync(join(home, "Library/Application Support/Firefox/profiles.ini"), "changed");
  assert.throws(verify, /source changed/);
  const chrome = join(root, "chrome");
  prepareSource(chrome, "Google/Chrome")();
  assert.deepEqual(files(chrome), ["AccountBookmarks", "Bookmarks", "History", "Local State",
    "Session_13432694400000000", "Tabs_13432694400000000"]);
});

test("Vivaldi is the only browser in its synthetic HOME and contains just the checked-in public data", t => {
  const root = mkdtempSync(join(tmpdir(), "yu-vivaldi-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const home = join(root, "home");
  const verify = prepareSource(home, "Vivaldi");
  const support = join(home, "Library/Application Support");
  assert.deepEqual(readdirSync(support), ["Vivaldi"]);
  const browser = join(support, "Vivaldi");
  assert.deepEqual(readdirSync(browser, { recursive: true }).sort(), [
    "Default", "Default/AccountBookmarks", "Default/Bookmarks", "Default/History", "Default/Sessions",
    "Default/Sessions/Session_13432694400000000", "Default/Sessions/Tabs_13432694400000000", "Local State",
  ]);
  assert.throws(() => prepareSource(home, "Google/Chrome"), { code: "EEXIST" });
  verify();
  writeFileSync(join(browser, "Default/Sessions/Session_13432694400000000"), "changed");
  assert.throws(verify, /source changed/);
});

test("restart keeps the imported session and uses the same isolated HOME and test keychain", () => {
  for (const first of [true, false]) {
    const opts = options("/private/test/data", "/private/test/home", first);
    assert.equal(opts.env.HOME, "/private/test/home");
    assert.equal(opts.env.CFFIXED_USER_HOME, opts.env.HOME);
    assert.equal(opts.env.YUKON_TEST_RENDER_HIDDEN, "1");
    assert.deepEqual(opts.test, { keychain: "file" });
    assert.ok(opts.args.includes("--use-mock-keychain"));
    assert.ok(opts.args.includes("--host-resolver-rules=MAP * ~NOTFOUND"));
    assert.ok(opts.args.includes("--proxy-server=http://127.0.0.1:1"));
    assert.equal(!!opts.session, first);
    assert.equal(!!opts.onboarded, first);
    assert.equal(!!opts.files, first);
  }
});

test("history pagination catches duplicate URLs, inflated visits, truncated scans and missing pages", async () => {
  const rows = [["https://a.example/", "A", 4, 900], ["https://b.example/", "B", 1, 600]];
  const run = patch => checkHistory({
    must: async (method, { offset }) => {
      assert.equal(method, "history.search");
      const [url, title, visits, lastVisit] = rows[offset];
      return {
        items: [{ url, title, visits, lastVisit }], total: offset ? 2 : null, truncated: false,
        nextOffset: offset ? null : 1, ...patch(offset),
      };
    },
  }, rows);
  await run(() => ({}));
  for (const failure of [{ items: [] }, { truncated: true }, { total: 3 }, { nextOffset: 0 },
    { items: [{ url: rows[0][0], title: "B", visits: 1, lastVisit: 600 }] },
    { items: [{ url: rows[1][0], title: "B", visits: 2, lastVisit: 600 }] }]) {
    await assert.rejects(run(offset => offset === 1 ? failure : {}), assert.AssertionError);
  }
});
