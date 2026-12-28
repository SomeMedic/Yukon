import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import { join } from "node:path";
import test from "node:test";
import { bindingReply, dailyOptions, fixture, mediaRange } from "./daily-web.mjs";

test("a browser launch needs the explicit run flag", () => {
  for (const args of [[], ["--open"], ["--run", "extra"]]) {
    const { status, stderr } = spawnSync(process.execPath, [join(import.meta.dirname, "daily-web.mjs"), ...args], { encoding: "utf8" });
    assert.equal(status, 2);
    assert.match(stderr, /--run/);
  }
});

test("files and requests use only the disposable profile and loopback proxy", () => {
  const opts = dailyOptions("/private/tmp/test", { host: "127.0.0.1:1234", path: "/test/" });
  assert.equal(opts.env.HOME, opts.data);
  assert.equal(opts.instance.downloadsDir, join(opts.data, "Downloads"));
  assert.equal(opts.instance.syncFolder, join(opts.data, "Sync"));
  assert.equal(opts.test.keychain, "file");
  for (const flag of ["--proxy-server=http://127.0.0.1:1234", "--disable-sync", "--disable-background-networking", "--disable-quic", "--use-mock-keychain"]) {
    assert.ok(opts.args.includes(flag), flag);
  }
  assert.ok(opts.args.every(arg => !arg.includes("fake-ui-for-media-stream") && !arg.includes("disable-web-security")));
  assert.equal(opts.files["telemetry.json"].sharing, false);
});

test("media ranges preserve inclusive ends, clamp and reject empty or malformed requests", () => {
  assert.deepEqual(mediaRange("bytes=0-", 4), [0, 3]);
  assert.deepEqual(mediaRange("bytes=1-2", 4), [1, 2]);
  assert.deepEqual(mediaRange("bytes=1-80", 4), [1, 3]);
  assert.deepEqual(mediaRange("bytes=-2", 4), [2, 3]);
  for (const range of ["bytes=", "bytes=-", "bytes=-0", "bytes=4-", "bytes=3-1", "bad", "bytes=0-1,2-3"]) {
    assert.equal(mediaRange(range, 4), null);
  }
});

test("only valid local STUN binding requests receive a matching transaction and port", () => {
  const msg = Buffer.from("000100002112a442000102030405060708090a0b", "hex");
  const peer = { address: "127.0.0.1", port: 12345 };
  const reply = bindingReply(msg, peer);
  assert.equal(reply.toString("hex"), "0101000c2112a442000102030405060708090a0b002000080001112b5e12a443");
  assert.equal(bindingReply(msg, { ...peer, address: "192.0.2.1" }), undefined);
  assert.equal(bindingReply(msg.subarray(0, 15), peer), undefined);
  for (const offset of [0, 3, 4]) {
    const invalid = Buffer.from(msg);
    invalid[offset]++;
    assert.equal(bindingReply(invalid, peer), undefined);
  }
});

test("private test server rejects cross-origin writes, wrong routes and mismatched form contents", async t => {
  const { server, state } = fixture();
  server.listen(0, "127.0.0.1");
  t.after(() => { server.close(); server.closeAllConnections(); });
  await once(server, "listening");
  const origin = "http://127.0.0.1:" + server.address().port;
  const url = origin + state.path;
  assert.equal((await fetch(url)).status, 200);
  assert.equal((await fetch(origin + "/")).status, 404);
  assert.equal((await fetch(url + "stored")).status, 404);
  const policy = (await fetch(url)).headers.get("permissions-policy");
  for (const source of ["microphone", "camera", "display-capture"]) assert.ok(policy.includes(source + "=()"));
  assert.equal((await fetch(url + "download")).status, 404);
  const method = "POST";
  assert.equal((await fetch(url + "upload", { method, headers: { origin: "https://example.org" } })).status, 403);
  const body = new FormData();
  body.set("name", "Incorrect");
  body.set("file", new Blob([state.bytes]), "test.txt");
  assert.equal((await fetch(url + "upload", { method, headers: { origin }, body })).status, 400);
  assert.equal((await fetch(url + "download")).status, 404);
  assert.equal((await fetch(url + "movie", { method, headers: { origin }, body: "not a movie" })).status, 400);
  assert.equal((await fetch(url + "movie")).status, 404);
  const media = Buffer.from("1a45dfa311223344", "hex");
  assert.equal((await fetch(url + "movie", { method, headers: { origin, "content-type": "video/webm" }, body: media })).status, 201);
  const partial = await fetch(url + "movie", { headers: { range: "bytes=3-6" } });
  assert.equal(partial.status, 206);
  assert.equal(partial.headers.get("content-range"), "bytes 3-6/8");
  assert.ok(Buffer.from(await partial.arrayBuffer()).equals(media.subarray(3, 7)));
  assert.equal((await fetch(url + "movie", { headers: { range: "bytes=8-" } })).status, 416);
  assert.equal((await fetch(url + "upload", { method, headers: { origin }, body: Buffer.alloc(3_000_000) })).status, 413);
});
