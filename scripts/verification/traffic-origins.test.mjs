import assert from "node:assert/strict";
import { test } from "node:test";
import { summarizeOrigins } from "./traffic-origins.mjs";

const marker = "landing-page-marker";
const local = "http://127.0.0.1:49111/" + marker;
const request = (id, url) => ({ type: 9, params: { url }, source: { id } });
const log = (...events) => ({
  constants: { logEventTypes: { URL_REQUEST_START_JOB: 9 } },
  events: [request(1, local), request(2, "http://127.0.0.1:49111/favicon.ico"), ...events],
});

test("recognizes filter lists and component fetches without exporting URLs, headers or tokens", () => {
  const fixture = log(
    request(3, "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt?_=120"),
    request(4, "https://update.googleapis.com/service/update2/json"),
    request(5, "https://edgedl.me.gvt1.com/edgedl/chrome/7_all_sslErrorAssistant.crx3"),
    request(6, "https://edgedl.me.gvt1.com/edgedl/chrome/hfnkpimlhhgieaddgfemjhofmfblmnib.crx3"),
    request(7, "https://dl.google.com/edgedl/chrome/efniojlnjndmcbiieegkicadnoecjjef.crx3"),
    { type: 12, source: { id: 3 }, params: { headers: ["token: secret"] } },
  );
  const result = summarizeOrigins(fixture, local);
  assert.equal(result.complete, true);
  assert.deepEqual(result.requests, { filter: 1, update: 1, crl: 1, pki: 1, ssl: 1, component: 0, other: 0 });
  assert.doesNotMatch(JSON.stringify(result), /marker|token|secret|private|http|127\.0/);
});

test("reports unknown destinations and marker references on external sources even before a redirect", () => {
  for (const url of ["https://update.googleapis.com.test/service/update2/json",
    "http://malware-filter.gitlab.io/a/phishing-filter.txt", "https://update.googleapis.com:8080/service/update2/json",
    "https://localhost/", "https://dl.google.com/other", "wss://site.test/"]) {
    const report = summarizeOrigins(log(request(3, url)), local);
    assert.equal(report.requests.other, 1);
    assert.equal(report.complete, false);
    assert.ok(!JSON.stringify(report).includes("site.test"));
  }
  const leak = summarizeOrigins(log({ type: 1, source: { id: 8 }, params: { value: marker } },
    request(8, "https://update.googleapis.com/service/update2/json")), local);
  assert.equal(leak.markedSources, 1);
  assert.equal(leak.complete, false);
});

test("only known list locations and exact component identifiers count", () => {
  const host = "https://edgedl.me.gvt1.com/edgedl/chrome/";
  const report = summarizeOrigins(log(
    request(3, "https://malware-filter.gitlab.io/unknown/phishing-filter.txt"),
    request(4, host + "unrelated_7_all_sslErrorAssistant.crx3"),
    request(5, host + "fakehfnkpimlhhgieaddgfemjhofmfblmnib/file"),
    request(6, host + "efniojlnjndmcbiieegkicadnoecjjef_1868_all_release.crx3"),
    request(7, host + "hfnkpimlhhgieaddgfemjhofmfblmnib/4/release"),
  ), local);
  assert.equal(report.complete, false);
  assert.deepEqual(report.requests, { filter: 0, update: 0, crl: 1, pki: 1, ssl: 0, component: 2, other: 1 });
});

test("missing or malformed evidence never counts as a clean audit", () => {
  for (const input of [{}, { events: [] }, { ...log(), events: [] }, log(request(4, "not a URL")),
    log({ type: 9, params: { url: "https://site.test" } })]) {
    assert.throws(() => summarizeOrigins(input, local));
  }
});
