import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { homedir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import { buildPath, handle, origin, reply, scenario, visits, waitFor } from "./scenario.mjs";

test("штатная сессия Yukon с тремя локальными вкладками", () => {
  const state = scenario();
  assert.equal(state.windows.length, 1);
  assert.deepEqual(state.windows[0].tabIds, state.tabs.map(t => t.id));
  assert.deepEqual(state.tabs.map(t => t.url), ["/base", "/weather", "/login"].map(path => origin + path));
  assert.equal(state.windows[0].activeTabIds.default, state.tabs[0].id);
  assert.equal(state.settings.searchSuggestions, false);
});

test("маршрут содержит обычные переходы между разными адресами", () => {
  assert.deepEqual(visits, ["/base", "/river", "/summit"]);
  for (const [i, path] of visits.entries()) {
    const page = reply("GET", path);
    assert.equal(page.status, 200);
    if (visits[i + 1]) assert.ok(page.html.includes('href="' + visits[i + 1] + '"'));
  }
});

test("четыре закладки в двух папках ведут на существующие страницы", () => {
  const file = readFileSync(new URL("./bookmarks.html", import.meta.url), "utf8");
  assert.ok(file.startsWith("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
  assert.equal(file.match(/<H3>/g).length, 2);
  const urls = Array.from(file.matchAll(/HREF="([^"]+)"/g), match => new URL(match[1]));
  assert.equal(new Set(urls.map(url => url.href)).size, 4);
  for (const url of urls) {
    assert.equal(url.origin, origin);
    assert.equal(reply("GET", url.pathname).status, 200);
  }
});

test("вход принимает только тестовую пару, выход сбрасывает cookie", () => {
  const form = reply("GET", "/login");
  const fields = Array.from(form.html.matchAll(/name="([a-z]+)" value="([^"]+)" readonly/g), m => [m[1], m[2]]);
  assert.equal(fields.length, 2);
  assert.equal(reply("GET", "/account").status, 401);
  assert.equal(reply("POST", "/login", "name=wrong").status, 403);
  const valid = reply("POST", "/login", new URLSearchParams(fields).toString());
  assert.equal(valid.status, 303);
  assert.equal(valid.headers.Location, "/account");
  const cookie = valid.headers["Set-Cookie"].split(";")[0];
  assert.equal(reply("GET", "/account", "", cookie).status, 200);
  assert.match(reply("POST", "/logout").headers["Set-Cookie"], /Max-Age=0/);
});

test("неизвестные адреса и файлы недоступны", () => {
  for (const url of ["/../README.md", "/bookmarks.html", "https://example.test/", "/login?password=x"]) {
    assert.equal(reply("GET", url).status, 404);
  }
  assert.equal(reply("POST", "/summit").status, 404);
});

test("обработчик отклоняет посторонние Host и Origin и длинные формы", async () => {
  async function status(host, sender, body) {
    const req = Object.assign(Readable.from([Buffer.from(body)]), {
      headers: { host, origin: sender }, url: "/login", method: "POST",
    });
    const res = { writeHead(status) { this.status = status; return this; }, end() {} };
    await handle(req, res);
    return res.status;
  }
  const host = new URL(origin).host;
  assert.equal(await status("example.invalid", origin, ""), 403);
  assert.equal(await status(host, "https://example.invalid", ""), 403);
  assert.equal(await status(host, origin, "x".repeat(257)), 413);
  assert.equal(await status(host, origin, "user=hiker%40example.invalid&password=Yukon-fixture-06"), 303);
});

test("поддерживается внешний диск, установленный Yukon исключён", () => {
  assert.equal(buildPath("build"), join(process.cwd(), "build/Yukon.app"));
  assert.equal(buildPath("/Volumes/SSD/Yukon"), "/Volumes/SSD/Yukon/Yukon.app");
  for (const folder of ["/Applications", "/System/Applications", join(homedir(), "Applications")]) {
    assert.throws(() => buildPath(folder), /тестовая сборка/);
  }
});

test("navigation waits through a transient page swap and verifies the final document", async () => {
  const path = visits[1];
  let attempts = 0;
  const view = {
    async send(method) {
      assert.equal(method, "Page.getNavigationHistory");
      if (++attempts === 1) throw new Error('Page.getNavigationHistory: {"code":-32000,"message":"Not attached to an active page"}');
      return { entries: [{ url: origin + path }], currentIndex: 0 };
    },
    async eval() { return attempts < 3 ? origin + visits[0] : origin + path; },
  };
  await waitFor(view, path);
  assert.equal(attempts, 3);
});

test("navigation propagates unexpected protocol errors immediately", async () => {
  const error = new Error("Page.getNavigationHistory: transport disconnected");
  await assert.rejects(waitFor({ async send() { throw error; } }, visits[0]), error);
});
