import assert from "node:assert/strict";
import { test } from "node:test";
import { layout, options } from "./sync-profiles.mjs";

test("only the transfer folder is shared by the three hidden profiles", () => {
  const paths = new Set();
  for (const name of ["A", "B", "C"]) {
    const opts = options("/scratch", name, true);
    assert.equal(opts.data, "/scratch/" + name);
    paths.add(opts.data);
    assert.equal(opts.env.HOME, opts.data);
    assert.equal(opts.env.CFFIXED_USER_HOME, opts.data);
    assert.equal(opts.test.keychain, "file");
    assert.ok(opts.args.includes("--use-mock-keychain"));
    assert.ok(opts.args.includes("--disable-sync"));
    assert.ok(opts.args.includes("--disable-background-networking"));
    assert.ok(opts.args.includes("--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"));
    assert.equal(opts.instance.syncFolder, "/scratch/Shared");
    assert.equal(opts.instance.cliHome, opts.data + "/CLI");
    assert.equal(opts.files["telemetry.json"].sharing, false);
    assert.ok(!opts.session.settings.browserTheme && !opts.session.settings.appearance);
    assert.equal(opts.session.groups.length, name === "A" ? 1 : 0);
    assert.equal(opts.session.tabs.length, name === "A" ? 4 : 1);
  }
  assert.equal(paths.size, 3);
  assert.throws(() => options("/scratch", "../profile", true));
});

test("reopening the first device keeps the session that Yukon wrote", () => {
  const opts = options("/scratch", "A", false);
  for (const key of ["fresh", "session", "onboarded", "files"]) assert.ok(!(key in opts));
});

test("comparison preserves hierarchy, URL, label, order and duplicates across machines", () => {
  const link = { kind: "url", id: "old", title: "Карты", url: "https://maps.example/" };
  const copy = { ...link, title: "Карта", id: "new" };
  const folder = { kind: "folder", title: "Реки", children: [copy] };
  const raw = { truncated: false, bar: { children: [link, folder, copy] }, other: { children: [] } };
  const row = [link.title, link.url];
  const second = [copy.title, copy.url];
  assert.deepEqual(layout(raw), { bar: [row, [folder.title, [second]], second], other: [] });
  assert.throws(() => layout({ ...raw, truncated: true }));
});
