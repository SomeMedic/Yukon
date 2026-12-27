import assert from "node:assert/strict";
import { chmodSync, linkSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import test from "node:test";
import { checkControls, checkHistory, checkPolicies, checkReport, handler, scanProfile, seed } from "./privacy.mjs";

const values = name => ({ cookie: name, local: name, indexed: name });
const report = { before: values(null), after: values("cloud") };

test("сценарий начинает с одного обычного окна и двух независимых учебных профилей", () => {
  const state = seed("http://127.0.0.1:45678/demo");
  assert.deepEqual(state.profileOrder, ["default", "ridge"]);
  assert.equal(state.windows.length, 1);
  assert.equal(state.windows[0].incognito, false);
  assert.equal(state.tabs.length, 1);
  assert.equal(state.tabs[0].profileId, "default");
  assert.equal(state.settings.cliControl, true);
  assert.equal(state.settings.cliPrivateWindows, true);
  assert.equal(state.settings.searchSuggestions, false);
});

test("изоляция не проходит при утечке или потере хотя бы одного вида данных", () => {
  checkReport(report, null, "cloud", "write");
  checkReport({ before: values("cloud"), after: values("cloud") }, "cloud", null, "read");
  for (const key of ["cookie", "local", "indexed"]) {
    const leak = structuredClone(report);
    leak.before[key] = "river";
    assert.throws(() => checkReport(leak, null, "cloud", "leak"), /leak/);
    const lost = structuredClone(report);
    lost.after[key] = null;
    assert.throws(() => checkReport(lost, null, "cloud", "lost"), /lost/);
  }
  assert.throws(() => checkReport({ error: "InvalidStateError" }, null, null, "error"));
});

test("смешение истории двух профилей или приватного адреса после перезапуска не проходит проверку", async () => {
  const markers = { ordinary: "one", other: "two", privateUrls: new Set(["private"]) };
  const read = (extra) => async (method, { profile }) => {
    assert.equal(method, "history.search");
    const own = profile === "default" ? "one" : "two";
    return { items: [own, ...(extra[profile] ?? [])].map(url => ({ url })) };
  };
  await checkHistory(read({}), markers);
  for (const extra of [{ default: ["private"] }, { ridge: ["private"] }, { default: ["two"] }, { ridge: ["one"] }]) {
    await assert.rejects(checkHistory(read(extra), markers), assert.AssertionError);
  }
});

const host = "127.0.0.1:32001";
const path = "/current-visit";
async function request(route, options = {}) {
  const { method = "POST", url = path, sender = "http://" + host, receiver = host, body = JSON.stringify(report) } = options;
  const req = Object.assign(Readable.from([Buffer.from(body)]), { method, url, headers: { host: receiver, origin: sender } });
  const res = {
    writeHead(status, headers) { Object.assign(this, { status, headers }); return this; },
    end(content) { this.content = content; },
  };
  await handler(new Map([[path, route]]))(req, res);
  return res;
}

test("тестовая страница не встраивается и отправляет результат только своему источнику", async () => {
  const route = { host, value: "cloud" };
  const page = await request(route, { method: "GET" });
  assert.equal(page.status, 200);
  assert.equal(page.headers["Cache-Control"], "no-store");
  assert.match(page.headers["Content-Security-Policy"], /connect-src 'self'; frame-ancestors 'none'/);
  const nonce = page.content.match(/nonce="([^"]+)"/)[1];
  assert.ok(page.headers["Content-Security-Policy"].includes("'nonce-" + nonce + "'"));
  const ready = await request({ host, ready: true }, { method: "GET" });
  assert.doesNotMatch(ready.content, /script/);
});

test("проверка запросов исключает выбор экрана и отделена от чтения по умолчанию", async () => {
  for (const permissions of ["request", "query"]) {
    const page = await request({ host, permissions }, { method: "GET" });
    assert.equal(page.headers["Permissions-Policy"], "display-capture=()");
    assert.ok(page.content.includes("function visitPermissions"));
    assert.ok(page.content.includes(")(" + (permissions === "request") + ")</script>"));
    assert.doesNotMatch(page.content, /indexedDB/);
  }
});

test("только специальные страницы для фреймов разрешают локальное встраивание", async () => {
  const parent = { host, ready: true, frames: "parent" };
  const child = { host: "localhost:32001", ready: true, frames: "child" };
  const html = await request(parent, { method: "GET" });
  assert.equal(html.headers["Content-Security-Policy"],
    "default-src 'none'; frame-src 'self' http://localhost:32001; frame-ancestors 'none'");
  const frame = await request(child, { method: "GET", receiver: child.host });
  assert.equal(frame.headers["Content-Security-Policy"], "default-src 'none'; frame-ancestors http://127.0.0.1:32001");
  assert.equal((await request(child, { method: "GET" })).status, 404);
  assert.equal((await request(parent)).status, 403);
});

test("локальный сервер принимает только один отчёт с ожидаемой страницы", async () => {
  const route = { host, value: "cloud" };
  for (const [options, status] of [
    [{ url: "/" }, 404], [{ receiver: "localhost:32001" }, 404],
    [{ sender: "http://localhost:32001" }, 403], [{ method: "PUT" }, 403],
    [{ body: "x".repeat(1025) }, 413], [{ body: "{" }, 400],
  ]) {
    assert.equal((await request(route, options)).status, status);
    assert.equal(route.report, undefined);
  }
  assert.equal((await request({ host, ready: true })).status, 403);
  assert.equal((await request(route)).status, 204);
  assert.deepEqual(route.report, report);
  assert.equal((await request(route)).status, 409);
});

test("правила сайта не выдают разрешений и не затрагивают соседние профили и сайты", async () => {
  function simulated(index) {
    const profiles = new Map();
    return async (method, params) => {
      const key = index(params);
      if (!profiles.has(key)) {
        const defaults = ["camera", "microphone", "location", "notifications"].map(type =>
          [type, { value: "ask", isDefault: true }]);
        profiles.set(key, Object.fromEntries(defaults));
      }
      const rules = profiles.get(key);
      if (method === "sites.set") {
        assert.equal(params.profile, "default");
        assert.equal(params.origin, "http://127.0.0.1:31202");
        assert.ok(["block", "default"].includes(params.value));
        const isDefault = params.value === "default";
        rules[params.type] = { value: isDefault ? "ask" : "block", isDefault };
      } else assert.equal(method, "sites.get");
      return structuredClone(rules);
    };
  }
  await checkPolicies(simulated(p => p.origin + p.profile), 31202);
  for (const index of [p => p.profile, p => p.origin]) {
    await assert.rejects(checkPolicies(simulated(index), 31202), /права другого сайта или профиля/);
  }
});

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "yu-check-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

const ordinary = "http://127.0.0.1:3456/ordinary-123";
const hidden = "http://127.0.0.1:3456/private-987";
const markers = { ordinary, privateUrls: new Set([hidden]) };

test("обе кодировки проверяются на границе блоков, обычный URL обязателен", t => {
  const dir = fixture(t);
  const sub = join(dir, "nested");
  mkdirSync(sub);
  assert.equal(scanProfile(dir, markers).ok, false);
  for (const enc of ["utf8", "utf16le"]) {
    const save = value => writeFileSync(join(sub, "history"), Buffer.concat([Buffer.alloc(65531), Buffer.from(value, enc)]));
    save(ordinary);
    assert.equal(scanProfile(dir, markers).ok, true);
    save(hidden + ordinary);
    const result = scanProfile(dir, markers);
    assert.equal(result.ordinaryFound, true);
    assert.equal(result.privateFound, 1);
    assert.equal(result.ok, false);
    assert.doesNotMatch(JSON.stringify(result), /127\.0\.0\.1/);
  }
});

test("проверка не переходит по ссылкам на файлы и каталоги", t => {
  const dir = fixture(t), other = fixture(t);
  writeFileSync(join(dir, "history"), ordinary);
  writeFileSync(join(other, "private"), hidden);
  symlinkSync(other, join(dir, "dirlink"));
  symlinkSync(join(other, "private"), join(dir, "filelink"));
  assert.equal(scanProfile(dir, markers).symlinks, 2);
  assert.equal(scanProfile(dir, markers).privateFound, 0);
  assert.throws(() => scanProfile(join(dir, "dirlink"), markers));
  linkSync(join(other, "private"), join(dir, "hardlink"));
  const result = scanProfile(dir, markers);
  assert.equal(result.unchecked, 1);
  assert.equal(result.ok, false);
});

test("контрольные файлы проверяются только по метаданным, неподходящий режим отвергается", t => {
  const dir = fixture(t);
  writeFileSync(join(dir, "history"), ordinary);
  const file = join(dir, "YukonControl.json");
  writeFileSync(file, hidden, { mode: 0o600 });
  assert.equal(checkControls(dir), 1);
  assert.equal(scanProfile(dir, markers).ok, true);
  chmodSync(file, 0o644);
  assert.throws(() => checkControls(dir));
  chmodSync(file, 0o600);
  assert.throws(() => checkControls(dir, true));
  symlinkSync(file, join(dir, "YukonControl.sock.lock"));
  assert.throws(() => checkControls(dir));
});

test("ошибка чтения при найденном контрольном адресе делает результат неполным", {
  skip: process.getuid() === 0,
}, t => {
  const dir = fixture(t);
  writeFileSync(join(dir, "history"), ordinary);
  writeFileSync(join(dir, "denied"), hidden, { mode: 0o000 });
  const result = scanProfile(dir, markers);
  assert.equal(result.ordinaryFound, true);
  assert.equal(result.errors, 1);
  assert.equal(result.ok, false);
});
