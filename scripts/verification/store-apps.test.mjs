import assert from "node:assert/strict";
import { hash } from "node:crypto";
import test from "node:test";
import { checkedPackage, effectMatches, fixtureServer, products } from "./store-apps.mjs";

const [dark, vimium, bitwarden] = products;
const clean = { background: "rgb(255, 255, 255)", mode: null, scrollY: 0 };

test("only the reviewed CRX3 files are eligible for the disposable profile", () => {
  const bytes = Buffer.from("unknown package");
  for (const product of products) {
    assert.match(product.id, /^[a-p]{32}$/);
    assert.match(product.digest, /^[a-f0-9]{64}$/);
    assert.throws(() => checkedPackage(product, bytes), /unexpected CRX/);
    const substitute = { ...product, digest: hash("sha256", bytes) };
    assert.throws(() => checkedPackage(substitute, bytes), assert.AssertionError);
  }
});

test("a dark color alone cannot pass the Dark Reader check", () => {
  const themed = { ...clean, background: "rgb(24, 26, 27)", mode: "dynamic" };
  assert.ok(effectMatches(dark, clean, false));
  assert.ok(effectMatches(dark, themed, true));
  assert.ok(!effectMatches(dark, clean, true));
  assert.ok(!effectMatches(dark, themed, false));
  assert.ok(!effectMatches(dark, { ...themed, mode: null }, true));
  assert.ok(!effectMatches(dark, { ...clean, mode: "dynamic" }, true));
});

test("J scrolls the fixture only with Vimium enabled", () => {
  const scrolled = { ...clean, scrollY: 60 };
  assert.ok(effectMatches(vimium, clean, false));
  assert.ok(effectMatches(vimium, scrolled, true));
  assert.ok(!effectMatches(vimium, scrolled, false));
  for (const scrollY of [0, -1, null, "60", NaN, Infinity]) {
    assert.ok(!effectMatches(vimium, { ...clean, scrollY }, true));
  }
});

test("Bitwarden must own the sign-in popup and leave no targets after uninstall", () => {
  const popup = { id: bitwarden.id, title: "Bitwarden", login: true, create: true };
  assert.ok(effectMatches(bitwarden, popup, true));
  for (const partial of [{ id: dark.id }, { title: "" }, { login: false }, { create: false }]) {
    assert.ok(!effectMatches(bitwarden, { ...popup, ...partial }, true));
  }
  assert.ok(!effectMatches(bitwarden, { targets: 1 }, false));
  assert.ok(effectMatches(bitwarden, { targets: 0 }, false));
});

test("only the local test page is served, HTTP forwarding and CONNECT are denied", () => {
  const fixture = { host: "127.0.0.1:8214", path: "/fixture", denied: 0 };
  const server = fixtureServer(fixture);
  const local = { method: "GET", url: fixture.path, headers: { host: fixture.host } };
  const request = change => {
    let status;
    server.emit("request", { ...local, ...change }, {
      writeHead(code) { status = code; return this; },
      end() {},
    });
    return status;
  };
  assert.equal(request({}), 200);
  assert.equal(request({ headers: { host: "example.invalid" } }), 403);
  assert.equal(request({ url: "http://example.invalid/fixture" }), 403);
  assert.equal(request({ method: "POST" }), 403);
  assert.equal(request({ url: "/other" }), 403);
  let reply;
  server.emit("connect", { url: "example.invalid:443" }, { end(value) { reply = value; } });
  assert.match(reply, /^HTTP\/1\.1 403 /);
  assert.equal(fixture.denied, 5);
});
