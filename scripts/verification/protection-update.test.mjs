import assert from "node:assert/strict";
import test from "node:test";
import { listRequest, refreshed } from "./protection-update.mjs";

const url = "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt";
const request = { url, method: "GET", headers: { Accept: "*/*" } };

test("the phishing list GET accepts only a known path and a numeric cache token", () => {
  assert.equal(listRequest({ ...request, headers: { Referer: "" } }), true);
  for (const link of [url, url + "?_=0", "https://curbengh.github.io/phishing-filter/phishing-filter.txt?_=86412",
    "https://phishing-filter.pages.dev/phishing-filter.txt"]) {
    assert.equal(listRequest({ ...request, url: link }), true);
  }
  for (const link of [url + "?page=local", url + "?_=0&_=2", url + "?_=86413", url + "#test",
    url.replace("https", "http"), url.replace(".io/", ".io.example/"), url.replace("://", "://x@"), url + ".json"]) {
    assert.equal(listRequest({ ...request, url: link }), false);
  }
  for (const patch of [{ method: "POST" }, { hasPostData: true }, { headers: { ReFeRer: "http://127.0.0.1/" } },
    { headers: { Cookie: "data" } }, { headers: { "X-Extra": "127.0.0.1" } }]) {
    assert.equal(listRequest({ ...request, ...patch }), false);
  }
});

test("an updater pass requires a new cache write, a timer, and a clean successful response", () => {
  const stats = { scheduled: true, expired: true, updated: true, cached: true, applied: true, requests: 1, unexpected: 0, successful: 1, headersChecked: 1 };
  assert.equal(refreshed(stats), true);
  for (const key of Object.keys(stats)) {
    assert.equal(refreshed({ ...stats, [key]: undefined }), false);
    assert.equal(refreshed({ ...stats, [key]: typeof stats[key] === "boolean" ? false : 1 - stats[key] }), false);
  }
});

test("a scheduled check needs a confirmed write after the startup delay", () => {
  const counts = { scheduled: true, expired: true, updated: true, cached: true, applied: true, requests: 1, unexpected: 0, successful: 1, headersChecked: 1 };
  for (const value of [undefined, 0, 2400, 300000, Number.NaN, Infinity]) {
    assert.equal(refreshed({ ...counts, waitMs: value }, true), false);
  }
  assert.equal(refreshed({ ...counts, waitMs: 599000 }, true), true);
});
