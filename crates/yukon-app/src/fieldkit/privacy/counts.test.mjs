import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const script = readFileSync(new URL("./counts.js", import.meta.url), "utf8");
const origin = "chrome-extension://blocker";
const lists = {
  easylist: "||ads.test^\n||ads.test^\n||img.ads.test^\n||beacon.test^$3p\n||site.test^$third-party",
  easyprivacy: "||img.ads.test^\n||metrics.test^\n||beacon.test^$third-party\n||other.test^$image",
};

function page(id, site, groups, trusted = false) {
  const counts = (n, pass) => ({ blocked: { any: n }, allowed: { any: pass } });
  const result = {
    tabId: id,
    tabHostname: site,
    rawURL: "https://" + site + "/?token=private",
    isTrusted: () => trusted,
    hostnameDetailsMap: new Map(),
    counts: counts(0, 0),
  };
  for (const [host, n, pass] of groups) {
    result.hostnameDetailsMap.set(host, { counts: counts(n, pass) });
    result.counts.blocked.any += n;
    result.counts.allowed.any += pass;
  }
  return result;
}

function source(pages, options = {}) {
  const reads = [];
  const files = [];
  const block = {
    readyToFilter: options.ready ?? true,
    pageStoreFromTabId(id) {
      reads.push(id);
      return pages.get(id);
    },
    domainFromHostname(host) {
      return host.split(".").slice(host.endsWith(".co.uk") ? -3 : -2).join(".");
    },
  };
  const expression = runInNewContext("(" + script + ")", {
    extensionOrigin: origin,
    chrome: {
      extension: { getBackgroundPage: () => ({ µBlock: block }) },
      runtime: { getURL: path => (options.origin ?? origin) + "/" + path },
    },
    fetch: async (url, init) => {
      files.push({ url, ...init });
      const path = url.replace(origin + "/assets/thirdparties/easylist/", "").replace(".txt", "");
      const text = (options.lists ?? lists)[path];
      return text === undefined ? new Response("", { status: 404 }) : new Response(text);
    },
  });
  return {
    reads,
    files,
    collect: async ids => JSON.parse(JSON.stringify(await expression(ids))),
  };
}

test("only requested pages contribute and the response exposes no hosts or request history", async () => {
  const pages = new Map([
    [7, page(7, "news.river.co.uk", [
      ["images.river.co.uk", 0, 3], ["img.ads.test", 5, 1],
      ["s.metrics.test", 2, 0], ["other.test", 1, 0], ["river.co.uk", 1, 1],
    ])],
    [8, page(8, "elsewhere.co.uk", [["cdn.elsewhere.co.uk", 0, 2]], true)],
    [99, page(99, "secret.test", [["secret.test", 10, 10]])],
  ]);
  const { collect, reads, files } = source(pages);
  assert.deepEqual(await collect([7, 8, 9]), {
    tabs: 2, paused: 1, blocked: 9, total: 16, third: 9, thirdBlocked: 8, trackers: 7, ads: 5,
  });
  assert.deepEqual(reads, [7, 8, 9]);
  assert.deepEqual(files, ["easyprivacy", "easylist"].map(list => ({
    url: origin + "/assets/thirdparties/easylist/" + list + ".txt",
    credentials: "omit", redirect: "error", mode: "same-origin",
  })));
});

test("third-party rules skip first-party requests across tabs and duplicate rules count once", async () => {
  const pages = new Map([
    [1, page(1, "site.test", [["www.site.test", 3, 0], ["beacon.test", 2, 0]])],
    [2, page(2, "beacon.test", [["www.site.test", 4, 0], ["beacon.test", 7, 0]])],
  ]);
  const { collect } = source(pages);
  assert.deepEqual(await collect([1, 2]), {
    tabs: 2, paused: 0, blocked: 16, total: 16, third: 6, thirdBlocked: 6, trackers: 2, ads: 6,
  });
});

test("an unavailable, invalid or redirected list never becomes zero matches", async () => {
  const pages = new Map([[1, page(1, "site.test", [["img.ads.test", 3, 0]])]]);
  for (const easylist of [undefined, "", "error", "x".repeat(4194305)]) {
    const { collect } = source(pages, { lists: { ...lists, easylist } });
    const answer = await collect([1]);
    assert.equal(answer.ads, null);
    assert.equal(answer.trackers, 3);
    assert.equal(answer.blocked, 3);
  }
  const { collect, files } = source(pages, { origin: "https://other.test" });
  const answer = await collect([1]);
  assert.equal(answer.ads, null);
  assert.equal(answer.trackers, null);
  assert.deepEqual(files, []);
});

test("zero blocks need no assets, missing or inconsistent counters produce no report", async () => {
  const visible = page(1, "site.test", [["site.test", 0, 0]]);
  const pages = new Map([[1, visible]]);
  const { collect, files } = source(pages);
  assert.deepEqual(await collect([1]), {
    tabs: 1, paused: 0, blocked: 0, total: 0, third: 0, thirdBlocked: 0, trackers: 0, ads: 0,
  });
  assert.equal(await collect([2]), null);
  visible.counts.blocked.any++;
  assert.equal(await collect([1]), null);
  visible.hostnameDetailsMap.get("site.test").counts.blocked.any = -1;
  assert.equal(await collect([1]), null);
  visible.tabId = 99;
  assert.equal(await collect([1]), null);
  assert.deepEqual(files, []);
});

test("reject malformed selections and unavailable uBlock before reading any page store", async () => {
  const { collect, reads } = source(new Map());
  for (const ids of [null, [], [1, 1], ["7"], [-1], [1.1], [0], Array.from({ length: 129 }, (_, i) => i + 1)]) {
    assert.equal(await collect(ids), null);
  }
  assert.deepEqual(reads, []);
  const unavailable = source(new Map(), { ready: false });
  assert.equal(await unavailable.collect([1]), null);
  assert.deepEqual(unavailable.reads, []);
});
