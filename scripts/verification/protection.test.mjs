import assert from "node:assert/strict";
import test from "node:test";
import { UBO_ID } from "../lib/instance.mjs";
import { warned, probePhishing, required, verified, keptUpdate, keptSelection } from "./protection.mjs";

const good = {
  ready: true, auto: true, probe: { samples: 16, matches: 16, clean: true },
  lists: required.map(key => ({ key, enabled: true, total: 5, used: 4 })),
};

test("protection requires active local rules from each list", () => {
  assert.equal(verified(good), true);
  for (const key of required) {
    const without = good.lists.filter(row => row.key !== key);
    assert.equal(verified({ ...good, lists: without }), false);
    for (const patch of [{ enabled: false }, { used: 0 }, { used: 6 }, { total: null }]) {
      const row = good.lists.find(row => row.key === key);
      assert.equal(verified({ ...good, lists: [...without, { ...row, ...patch }] }), false);
    }
  }
});

test("uBlock must be ready with automatic updates", () => {
  for (const key of ["ready", "auto"]) {
    assert.equal(verified({ ...good, [key]: !good[key] }), false);
    assert.equal(verified({ ...good, [key]: undefined }), false);
  }
});

test("the local check samples only literal host or URL rules and discloses no hosts", () => {
  const list = ["! sample", "@@||good.invalid^", "||first.invalid^$all", "||second.invalid^", "||path.invalid/a", "|http://url.invalid/b|$all", "||other.invalid/*"];
  const seen = [];
  const result = probePhishing(list.join("\r\n"), url => {
    seen.push(url);
    return url.includes("first.");
  });
  assert.deepEqual(result, { samples: 4, matches: 1, clean: true });
  assert.deepEqual(seen, ["https://first.invalid/", "https://second.invalid/",
    "https://path.invalid/a", "http://url.invalid/b", "https://yukon-control.invalid/"]);
  assert.equal(verified({ ...good, probe: result }), false);
  for (const patch of [{ matches: 0 }, { matches: 17 }, { clean: false }]) {
    assert.equal(verified({ ...good, probe: { ...good.probe, ...patch } }), false);
  }
});

test("only the uBlock interstitial for this navigation counts as a warning", () => {
  const local = "http://127.0.0.1:9000/blocked";
  const page = `chrome-extension://${UBO_ID}/document-blocked.html?details=`;
  const details = encodeURIComponent(JSON.stringify({ url: local }));
  assert.equal(warned(page + details, local), true);
  for (const other of [page, page + "null", page + "bad", local, page.replace(UBO_ID, "other") + details]) {
    assert.equal(warned(other, local), false);
  }
  assert.equal(warned(page + details, local + "2"), false);
});

test("a restarted blocker needs the same cache and the same active rule counts", () => {
  const applied = { digest: "b".repeat(64), total: 5, used: 4 };
  const loaded = { ...good, digest: applied.digest };
  assert.equal(keptUpdate(applied, loaded), true);
  assert.equal(keptUpdate(applied, { ...loaded, digest: "a".repeat(64) }), false);
  assert.equal(keptUpdate(applied, { ...loaded, lists: [] }), false);
  for (const key of ["total", "used", "digest"]) {
    assert.equal(keptUpdate({ ...applied, [key]: undefined }, loaded), false);
    assert.equal(keptUpdate({ ...applied, [key]: 2 }, loaded), false);
  }
});

test("existing filter choices retain the disabled phishing list and active companion lists", () => {
  const lists = good.lists.map(row => ({ ...row, enabled: row.key !== "curben-phishing" }));
  const chosen = { ...good, lists, selection: "a".repeat(64) };
  assert.equal(keptSelection(chosen.selection, chosen), true);
  for (const patch of [{ lists: good.lists }, { lists: [] }, { lists: lists.slice(1) },
    { selection: "c".repeat(64) }, { ready: false }, { auto: false }]) {
    assert.equal(keptSelection(chosen.selection, { ...chosen, ...patch }), false);
  }
});
