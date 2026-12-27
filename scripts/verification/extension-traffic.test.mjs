import assert from "node:assert/strict";
import test from "node:test";
import { filterTunnel, probeOptions, route, verdict } from "./extension-traffic.mjs";

const id = "abcdefgh".repeat(4);
const host = "127.0.0.1:8080";
const fixture = { host, path: "/fixture", id };
const update = "/fixture/update.xml?x=" + encodeURIComponent("id=" + id + "&v=1.0&uc");
const request = { method: "GET", headers: { host }, url: update };

test("the fixture accepts only its own loopback page and versioned update request", () => {
  assert.equal(route(fixture, { ...request, url: fixture.path }), "page");
  assert.equal(route(fixture, request), "update");
  for (const changes of [
    { url: "/other" }, { headers: { host: "localhost:8080" } }, { method: "POST" },
    { url: update.replace("1.0", "2.0") }, { url: update.replace(id, "p".repeat(32)) },
    { url: update + "&x=unexpected" }, { url: update + "%26v%3D1.0" },
    { url: "http://" + host + update }, { headers: { host, cookie: "demo" } },
  ]) assert.notEqual(route(fixture, { ...request, ...changes }), "update");
  assert.notEqual(route({ ...fixture, id: null }, request), "update");
});

test("the scratch extension has a local deny proxy, mock credentials and a separate sync directory", () => {
  const opts = probeOptions("/tmp/Test", fixture);
  assert.equal(opts.data, "/tmp/Test");
  assert.deepEqual(opts.env, { HOME: "/tmp/Test", CFFIXED_USER_HOME: "/tmp/Test" });
  assert.equal(opts.session.settings.cliControl, true);
  assert.equal(opts.instance.syncFolder, "/tmp/Test/Sync");
  assert.equal(opts.test.keychain, "file");
  assert.equal(opts.cast, false);
  assert.equal(opts.files["telemetry.json"].sharing, false);
  assert.ok(opts.args.includes("--use-mock-keychain"));
  assert.ok(opts.args.includes("--load-extension=/tmp/Test/extension"));
  assert.ok(opts.args.includes("--proxy-server=http://" + host));
  assert.ok(opts.args.includes("--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"));
  assert.ok(!opts.args.includes("--disable-background-networking"));
});

test("local reload never counts as an automatic update or proof of an update request", () => {
  const phase = { samples: 4, maxChildren: 2, errors: {}, requests: 0, rejected: 0 };
  const active = { version: "1.1", enabled: true, blockedByPolicy: false };
  const run = {
    status: "no_update", version: "1.0", reloaded: active, restarted: active,
    baseline: phase, check: phase, reload: phase, restart: phase,
  };
  assert.deepEqual(verdict(run), { measured: true, updateRequestObserved: false, localVersionActive: true, complete: false });
  const seen = { ...run, check: { ...phase, requests: 1 } };
  assert.deepEqual(verdict(seen), { measured: true, updateRequestObserved: true, localVersionActive: true, complete: true });
  for (const changes of [
    { status: "throttled" }, { status: "error" }, { version: "1.1" }, { restarted: { ...active, version: "1.0" } },
    { reloaded: { ...active, blockedByPolicy: true } }, { reloaded: null }, { restarted: { ...active, enabled: false } },
    { baseline: { ...phase, errors: { lsof: 1 } } }, { reload: { ...phase, maxChildren: 0 } },
    { check: { ...seen.check, rejected: 1 } }, { baseline: { ...phase, requests: 1 } },
    { restart: { ...phase, requests: 1 } }, { restart: { ...phase, samples: 0 } },
  ]) assert.equal(verdict({ ...seen, ...changes }).complete, false);
});

test("the proxy only counts exact HTTPS authorities of the bundled list suppliers", () => {
  for (const host of ["malware-filter.gitlab.io", "Curbengh.github.io", "phishing-filter.pages.dev"]) {
    assert.equal(filterTunnel(host + ":443"), true);
    for (const other of [host, host + ":80", host + ".invalid:443", "other@" + host + ":443", undefined]) {
      assert.equal(filterTunnel(other), false);
    }
  }
});

test("only the controlled signed update exposes a CRX, scoped to a loopback fixture", () => {
  const release = { ...fixture, signed: true, offer: true };
  const get = { ...request, url: "/fixture/extension.crx" };
  assert.equal(route(release, get), "download");
  assert.equal(route(release, { ...request, url: update.replace("1.0", "1.1") }), "current");
  assert.equal(route(release, { ...request, url: update.replace("1.0", "1.2") }), "rejected");
  for (const changes of [{ method: "POST" }, { headers: { host, cookie: "test" } }, { url: get.url + "?extra" }])
    assert.equal(route(release, { ...get, ...changes }), "rejected");
  assert.notEqual(route(fixture, get), "download");
  assert.notEqual(route({ ...release, offer: false }, get), "download");
});
