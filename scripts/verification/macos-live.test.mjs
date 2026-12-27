import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { request } from "node:http";
import { test } from "node:test";
import vm from "node:vm";
import { launchEnvironment, liveProfile, liveSite, readResult, verifiedBuild } from "./macos-live.mjs";

const checks = {
  owner: ["cancelled", "touch", "password", "missing", "issue"],
  camera: ["stopped", "denied", "unavailable", "error"],
  microphone: ["stopped", "denied", "unavailable", "error"],
  location: ["granted", "denied", "timeout", "unavailable", "error"],
  notifications: ["granted", "denied", "default", "unavailable", "error"],
  screen: ["stopped", "denied", "unavailable", "error"],
};

test("only known pairs can reach the report, never extra fields or arbitrary error messages", () => {
  const kinds = Object.keys(checks);
  for (const resource of [...kinds, "page", "__proto__", "constructor", null, ["owner"]]) {
    for (const result of new Set([...Object.values(checks).flat(), "loaded", "", null, ["touch"]])) {
      const input = { resource, result };
      const expected = kinds.includes(resource) && checks[resource].includes(result) ? input : null;
      assert.deepEqual(readResult(JSON.stringify(input)), expected);
      assert.equal(readResult(JSON.stringify({ ...input, detail: "private" })), null);
    }
  }
  for (const bad of ["{", "[]", "null", "1", "{}", '{"resource":"screen"}']) assert.equal(readResult(bad), null);
});

test("launch is interactive, has no remote control or test answers, and restores only the check page", () => {
  const url = "http://127.0.0.1:54123/cced8fab-f00b-4081-a6bd-6c3a9d5f6b38/";
  const profile = liveProfile(url);
  assert.deepEqual(profile.tabs.map(t => t.url), [url]);
  assert.equal(profile.profiles.default.passwordManager, "yukon");
  assert.equal(profile.settings.cliControl, false);
  assert.equal(profile.settings.cliPrivateWindows, false);
  assert.equal(profile.settings.searchSuggestions, false);
  assert.deepEqual(launchEnvironment("/tmp/check"), {
    YUKON_DATA_DIR: "/tmp/check",
    YUKON_INSTANCE: "downloadsDir=/tmp/check/Downloads,syncFolder=/tmp/check/Sync",
  });
  for (const address of ["file:///tmp/", "http://localhost:9001/", "http://127.0.0.1/", url + "?q", url + "#hash",
    url.replace(":54123", ""), url.replace("http:", "https:"), url.replace("//", "//user@"), url + "anything"]) {
    assert.throws(() => liveProfile(address));
  }
});

function send(url, path, { method = "GET", headers = {}, body } = {}) {
  return new Promise((resolve, reject) => {
    const req = request(new URL(path, url), { method, headers, agent: false }, res => {
      const chunks = [];
      res.on("data", chunk => chunks.push(chunk));
      res.on("end", () => resolve({ status: res.statusCode, headers: res.headers, text: Buffer.concat(chunks).toString() }));
    });
    req.on("error", reject);
    req.end(body);
  });
}

test("live check refuses a stale core or a malformed build number", () => {
  const key = "a".repeat(40);
  const receipt = { build: "12345", engineKey: key };
  assert.equal(verifiedBuild(receipt, key), "12345");
  assert.throws(() => verifiedBuild(receipt, "b".repeat(40)));
  for (const build of ["", "0", null, "<script>", "123.0", "123\n"]) {
    assert.throws(() => verifiedBuild({ ...receipt, build }, key));
  }
});

test("one local origin, a fresh random path and a bounded report with no credentials", async t => {
  const events = [];
  const site = await liveSite(row => events.push(row), "12345");
  t.after(site.close);
  const { url } = site;
  const { origin, pathname } = new URL(url);
  assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/[0-9a-f-]{36}\/$/);
  liveProfile(url);
  for (const [file, mime] of [["", "text/html"], ["style.css", "text/css"], ["check.js", "text/javascript"]]) {
    const res = await send(url, file);
    assert.equal(res.status, 200);
    assert.equal(res.headers["content-type"], mime + "; charset=utf-8");
    assert.equal(res.headers["cache-control"], "no-store");
    assert.match(res.headers["content-security-policy"], /connect-src 'self'; frame-ancestors 'none'/);
    assert.equal(res.headers["referrer-policy"], "no-referrer");
    assert.equal(res.headers["access-control-allow-origin"], undefined);
    assert.ok(res.text.length > 0);
    if (file === "") assert.match(res.text, /Yukon №12345/);
  }
  const data = { resource: "screen", result: "denied" };
  const post = { method: "POST", headers: { origin, "Content-Type": "application/json" }, body: JSON.stringify(data) };
  for (const path of ["/", "/check.js", "/result", pathname + "?bad", "result"])
    assert.equal((await send(url, path)).status, 403);
  for (const bad of [{ host: "localhost" }, { cookie: "x" }, { authorization: "x" }, { origin: "null" },
    { origin: "http://localhost" }, { "Content-Type": "text/plain" }]) {
    assert.equal((await send(url, "result", { ...post, headers: { ...post.headers, ...bad } })).status, 403);
  }
  assert.equal((await send(url, "result", { ...post, method: "OPTIONS" })).status, 403);
  assert.equal((await send(url, "/result", post)).status, 403);
  assert.equal((await send(url, "result", { ...post, body: "x".repeat(129) })).status, 413);
  assert.equal((await send(url, "result", { ...post, body: JSON.stringify({ ...data, other: true }) })).status, 400);
  assert.equal((await send(url, "result", post)).status, 204);
  assert.deepEqual(events, [{ resource: "page", result: "loaded" }, data]);
});

const fixture = readFileSync(new URL("fixtures/macos-live/check.js", import.meta.url), "utf8");
const controls = readFileSync(new URL("fixtures/macos-live/index.html", import.meta.url), "utf8");
function page(navigator, Notification) {
  const rows = [], reports = [];
  const auth = [...controls.matchAll(/data-auth="(\w+)"/g)].map(([, key]) => ({ dataset: { auth: key }, setAttribute() {} }));
  const document = {
    createElement: () => ({ setAttribute() {}, append(...elements) { this.children = elements; } }),
    querySelector: selector => selector === "#requests" ? { append: row => rows.push(row.children) } : {},
    querySelectorAll: selector => selector === "[data-auth]" ? auth : rows.map(row => row[0]),
  };
  const fetch = async (path, options) => {
    reports.push({ path, ...options, body: readResult(options.body) });
    return { ok: true };
  };
  vm.runInNewContext(fixture, { document, navigator, fetch, window: Notification ? { Notification } : {}, Notification });
  assert.equal(reports.length, 0);
  assert.deepEqual(auth.map(button => button.dataset.auth), checks.owner);
  const click = async (label, isTrusted = true) => {
    const [button] = rows.find(([button]) => button.textContent === label);
    await button.onclick({ isTrusted });
    assert.ok(rows.every(([b]) => !b.disabled));
    return reports.at(-1)?.body;
  };
  return { click, reports, auth };
}

test("scripted clicks cannot request access or report owner actions", async () => {
  let requests = 0;
  const { auth, click, reports } = page({ mediaDevices: { getUserMedia() { requests++; } } });
  await click("Камера", false);
  for (const button of auth) button.onclick({ isTrusted: false });
  assert.equal(requests, 0);
  assert.deepEqual(reports, []);
});

test("each capture needs a click and stops every track before reporting", async () => {
  const events = [];
  const stream = kind => async constraints => {
    events.push([kind, constraints.video, constraints.audio]);
    return { getTracks: () => [1, 2].map(id => ({ stop() { events.push(id); this.readyState = "ended"; } })) };
  };
  const { click, reports } = page({ mediaDevices: { getUserMedia: stream("device"), getDisplayMedia: stream("screen") } });
  assert.deepEqual(events, []);
  for (const [label, resource] of [["Камера", "camera"], ["Микрофон", "microphone"], ["Выбор экрана", "screen"]]) {
    assert.deepEqual(await click(label), { resource, result: "stopped" });
  }
  assert.deepEqual(events, [["device", true, false], 1, 2, ["device", false, true], 1, 2, ["screen", true, false], 1, 2]);
  for (const entry of reports) {
    assert.equal(entry.path, "result");
    assert.equal(entry.credentials, "omit");
    assert.equal(entry.redirect, "error");
    assert.equal(entry.method, "POST");
  }
});

test("location, notification and denial reports never include coordinates, messages or media", async () => {
  const calls = [];
  const { click, reports } = page({
    geolocation: { getCurrentPosition(ok) { calls.push("location"); ok({ coords: "private" }); } },
    mediaDevices: { async getDisplayMedia() { throw { name: "NotAllowedError", message: "private" }; } },
  }, { async requestPermission() { calls.push("notification"); return "default"; } });
  assert.deepEqual(calls, []);
  assert.deepEqual(await click("Геопозиция"), { resource: "location", result: "granted" });
  assert.deepEqual(await click("Уведомления"), { resource: "notifications", result: "default" });
  assert.deepEqual(await click("Выбор экрана"), { resource: "screen", result: "denied" });
  assert.deepEqual(calls, ["location", "notification"]);
  assert.doesNotMatch(JSON.stringify(reports), /private/);
  assert.equal((await page({}).click("Камера")).result, "unavailable");
  assert.equal((await page({ geolocation: { getCurrentPosition(_, fail) { fail({ code: 3 }); } } }).click("Геопозиция")).result, "timeout");
});

test("permission results never count as owner authentication", async () => {
  const { auth, reports, click } = page({});
  await click("Геопозиция");
  for (const button of auth) {
    button.onclick({ isTrusted: true });
    button.onclick({ isTrusted: true });
  }
  assert.deepEqual(reports.filter(r => r.body.resource === "owner").map(r => r.body.result), checks.owner);
});
