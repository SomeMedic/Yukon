import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import test from "node:test";
import { accessOptions, checkForm, loopback, prepareAccess } from "./extension-access.mjs";

const sample = (t, forbidPrivate = false) => {
  const root = mkdtempSync(join(tmpdir(), "yu-ext-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const pack = prepareAccess(root, { port: 8765, prefix: "/" + randomUUID() + "/", forbidPrivate });
  const dir = join(root, "Chromium", "NativeMessagingHosts");
  const hosts = readdirSync(dir).map(file => JSON.parse(readFileSync(join(dir, file), "utf8")));
  return { ...pack, hosts, root };
};

test("the hidden instance keeps the app, menus, loopback routing and keychain isolated", () => {
  const opts = accessOptions("/tmp/qa", { port: 8765, prefix: "/" + randomUUID() + "/" });
  assert.equal(opts.env.HOME, opts.data);
  assert.equal(opts.env.CFFIXED_USER_HOME, opts.data);
  assert.equal(opts.env.YUKON_TEST_RENDER_HIDDEN, "1");
  assert.equal(opts.test.keychain, "file");
  assert.equal(opts.test.appDialog, "1");
  assert.equal(opts.test.appMenu, "1");
  assert.equal(opts.session.settings.cliPrivateWindows, true);
  assert.equal(opts.session.settings.language, "ru");
  for (const flag of ["--use-mock-keychain", "--disable-background-networking", "--disable-sync",
    "--proxy-server=http://127.0.0.1:8765", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost"]) {
    assert.ok(opts.args.includes(flag));
  }
  assert.ok(opts.args.every(arg => !/--load-extension|--no-sandbox|developer-mode/.test(arg)));
});

test("the fixture contains only loopback forms, a signed CRX and two one-origin native hosts", t => {
  const { root, id, origins, hosts, calls, blocked } = sample(t);
  assert.deepEqual(origins, ["http://127.0.0.1:8765", "http://localhost:8765"]);
  const manifest = JSON.parse(readFileSync(join(root, "fixture", "manifest.json")));
  assert.deepEqual(manifest.permissions, ["nativeMessaging"]);
  assert.deepEqual(manifest.host_permissions, ["http://127.0.0.1/*", "http://localhost/*"]);
  assert.deepEqual(manifest.content_scripts[0].matches, manifest.host_permissions);
  assert.equal(manifest.content_scripts[0].run_at, "document_end");
  assert.equal(manifest.incognito, "spanning");
  assert.equal(readFileSync(join(root, "Plugins/yukon-access-test/probe.crx")).toString("ascii", 0, 4), "Cr24");
  assert.equal(hosts.length, 2);
  for (const spec of hosts) {
    assert.equal(spec.type, "stdio");
    assert.equal(spec.allowed_origins.length, 1);
    assert.equal(spec.path, join(root, "fixture", spec.name + ".cjs"));
    assert.equal(statSync(spec.path).mode & 0o777, 0o700);
    assert.equal(spec.allowed_origins[0] === "chrome-extension://" + id + "/", spec.path + ".calls" === calls);
  }
  assert.ok(!existsSync(calls) && !existsSync(blocked));
});

test("the explicit denial variant refuses private windows and setup never reuses an existing profile", t => {
  const { root, hosts } = sample(t, true);
  const manifest = JSON.parse(readFileSync(join(root, "fixture", "manifest.json")));
  assert.equal(manifest.incognito, "not_allowed");
  assert.throws(() => prepareAccess(root, { port: 8765, prefix: "/" + randomUUID() + "/" }));
  assert.equal(readdirSync(join(root, "Chromium", "NativeMessagingHosts")).length, hosts.length);
});

test("the local native fixture checks framing, exact request and the caller before returning synthetic data", t => {
  const { id, calls, hosts } = sample(t);
  const { path } = hosts.find(spec => spec.path + ".calls" === calls);
  const origin = "chrome-extension://" + id + "/";
  const body = Buffer.from(JSON.stringify({ kind: "test-fill" }));
  const size = Buffer.alloc(4);
  size.writeUInt32LE(body.length);
  const frame = Buffer.concat([size, body]);
  const send = (input, caller = origin) => spawnSync(process.execPath, [path, caller], {
    env: { PATH: "/usr/bin:/bin" }, input, timeout: 3000,
  });
  const response = send(frame);
  assert.equal(response.status, 0);
  assert.equal(response.stdout.readUInt32LE(), response.stdout.length - 4);
  assert.deepEqual(JSON.parse(response.stdout.subarray(4)), { user: "test@example.invalid", password: "synthetic-only" });
  const ping = Buffer.from(JSON.stringify({ kind: "test-ping" }));
  assert.equal(ping.length, size.readUInt32LE());
  const connected = send(Buffer.concat([size, ping, frame]));
  assert.equal(connected.status, 0);
  const end = 4 + connected.stdout.readUInt32LE();
  assert.deepEqual(JSON.parse(connected.stdout.subarray(4, end)), { ready: true });
  assert.deepEqual(connected.stdout.subarray(end), response.stdout);
  for (const result of [send(frame, "chrome-extension://other/"), send(frame.subarray(0, -1)),
    send(Buffer.alloc(4, 255)), send(Buffer.concat([size, Buffer.alloc(body.length)]))]) {
    assert.equal(result.status, 1);
    assert.equal(result.stdout.length, 0);
  }
});

test("denials require an untouched blank form and grants require the expected private mode and actual fill", () => {
  const blank = { injected: false, complete: false, privateWindow: false, blank: true, filled: false };
  const filled = { injected: true, complete: true, privateWindow: true, blank: false, filled: true };
  const denied = { filled: false, hidden: true };
  const allowed = { filled: true, hidden: true };
  checkForm(blank, denied);
  checkForm(filled, allowed);
  for (const bad of [filled, { ...blank, injected: true }, { ...blank, blank: false }]) {
    assert.throws(() => checkForm(bad, denied));
  }
  for (const bad of [blank, { ...filled, privateWindow: false }, { ...filled, complete: false }]) {
    assert.throws(() => checkForm(bad, allowed));
  }
});

test("the fixture rejects forwarded requests, credentials, unknown form reports and replays without opening a socket", async () => {
  const route = { host: "127.0.0.1:8888" };
  const path = "/" + randomUUID();
  const server = loopback(new Map([[path, route]]));
  const empty = { injected: false, complete: false, privateWindow: false, blank: true, filled: false };
  const call = (method, body = "", headers = {}, url = path) => new Promise(resolve => {
    const req = Object.assign(Readable.from([body]), {
      url, method,
      headers: { host: route.host, origin: "http://" + route.host, "content-length": String(Buffer.byteLength(body)), ...headers },
    });
    server.emit("request", req, { writeHead: status => ({ end: () => resolve(status) }) });
  });
  let tunnel;
  server.emit("connect", {}, { end: response => { tunnel = response; } });
  assert.match(tunnel, /^HTTP\/1\.1 403/);
  assert.equal(await call("GET", "", {}, "http://localhost:8888" + path), 403);
  assert.equal(await call("GET", "", { host: "localhost:8888" }), 403);
  assert.equal(await call("GET", "", { cookie: "test=1" }), 403);
  assert.equal(await call("GET", "", { authorization: "test" }), 403);
  assert.equal(await call("POST", JSON.stringify(empty)), 403);
  assert.equal(await call("GET"), 200);
  assert.equal(await call("POST", JSON.stringify(empty), { origin: "http://localhost:8888" }), 403);
  assert.equal(await call("POST", "x".repeat(257)), 403);
  for (const body of ["null", "{}", "[]", "invalid", '{"filled":"yes"}', JSON.stringify({ ...empty, extra: false })]) {
    assert.equal(await call("POST", body), 400);
  }
  assert.equal(route.report, undefined);
  assert.equal(await call("POST", JSON.stringify(empty)), 204);
  assert.deepEqual(route.report, empty);
  assert.equal(await call("POST", JSON.stringify(empty)), 403);
});
