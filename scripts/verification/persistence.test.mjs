import assert from "node:assert/strict";
import { join } from "node:path";
import test from "node:test";
import { backupFiles, checkDownload, checkTabs, fixture, launchOptions, payload, seed } from "./persistence.mjs";

const origin = "http://127.0.0.1:47111";
const src = seed(origin);
const rows = [
  { id: "camp", url: origin + "/camp", active: false },
  { id: "river", url: origin + "/summit", active: true },
  { id: "map", url: origin + "/map", active: false },
];

test("the restore check rejects unmodified startup state, order changes and stale focus", () => {
  assert.deepEqual(src.windows[0].tabIds, ["camp", "river", "map"]);
  assert.equal(src.windows[0].activeTabIds.default, "camp");
  assert.equal(src.settings.restoreSession, true);
  checkTabs(origin, rows);
  assert.throws(() => checkTabs(origin, rows.toReversed()));
  assert.throws(() => checkTabs(origin, rows.slice(0, 2)));
  assert.throws(() => checkTabs(origin, rows.map(t => ({ ...t, active: t.id === "camp" }))));
  assert.throws(() => checkTabs(origin, rows.map(t => ({ ...t, url: src.tabs.find(s => s.id === t.id).url }))));
});

test("the relaunch keeps the saved session, with separate app data and no external sync or downloads", () => {
  const dir = "/scratch/yukon";
  const options = launchOptions(dir);
  assert.equal(options.data, join(dir, "data"));
  assert.equal(options.env.HOME, dir);
  assert.equal(options.env.CFFIXED_USER_HOME, dir);
  assert.equal(options.test.keychain, "file");
  assert.equal(options.instance.syncFolder, join(dir, "Sync"));
  assert.equal(options.instance.downloadsDir, join(dir, "data", "Downloads"));
  assert.ok(options.args.includes("--disable-sync"));
  for (const key of ["session", "fresh", "files"]) assert.ok(!(key in options));
});

test("local fixture rejects another host, requests outside the route and non-GET requests", () => {
  const host = new URL(origin).host;
  const get = (method, authority, url) => fixture(host, { method, headers: { host: authority }, url });
  assert.equal(get("GET", "other.invalid", "/file").status, 403);
  assert.equal(get("POST", host, "/file").status, 403);
  assert.equal(get("GET", host, "/file?x").status, 404);
  for (const tab of src.tabs) assert.equal(get("GET", host, new URL(tab.url).pathname).status, 200);
  assert.match(get("GET", host, "/river").body, /href="\/summit"/);
  const file = get("GET", host, "/file");
  assert.match(file.headers["Content-Disposition"], /attachment/);
  assert.deepEqual(file.body, payload);
});

test("a download needs matching metadata, a local path and an exact byte match", () => {
  const folder = "/scratch/Downloads";
  const record = {
    url: origin + "/file", filename: "yukon-check.txt", path: join(folder, "yukon-check.txt"),
    state: "finished", received: payload.length, total: payload.length,
  };
  checkDownload(record, origin, folder, payload);
  for (const patch of [{ state: "downloading" }, { received: 1 }, { url: origin + "/camp" }, { path: "/outside/yukon-check.txt" }]) {
    assert.throws(() => checkDownload({ ...record, ...patch }, origin, folder, payload));
  }
  const damaged = Buffer.from(payload);
  damaged[0] ^= 1;
  assert.throws(() => checkDownload(record, origin, folder, damaged));
});

test("the recovery fixture pairs a truncated primary file with a complete dated copy", () => {
  const files = backupFiles(JSON.stringify(src), 123);
  assert.throws(() => JSON.parse(files["session.json"]));
  assert.deepEqual(files["session-backup-1.json"], { backupAt: 123, session: src });
  assert.throws(() => backupFiles("broken", 123));
});
