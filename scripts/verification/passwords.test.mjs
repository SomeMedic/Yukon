import assert from "node:assert/strict";
import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import test from "node:test";
import { assertEngine, assertMetadata, countDeniedReauth, checkLoginFiles, loginHandler, profileSeed } from "./passwords.mjs";

const data = "/Users/demo/.yu-logins-abcdef";
const flags = ["yukon", "--yukon-background", "--use-mock-keychain", "--user-data-dir=" + data + "/Chromium"];

test("проверка не продолжает работу без скрытой сборки, флага тестовой связки и точного пути", () => {
  assertEngine(flags.join(" "), data);
  assertEngine([...flags, "--use-mock-keychain"].join(" "), data);
  assertEngine([...flags, "--yukon-test=keychain=file", "--yukon-data-dir=" + data].join(" "), data);
  for (const extra of [
    "--yukon-test=keychain=file,reauth=granted", "--yukon-test=keychain=other",
    "--yukon-data-dir=/other", "--yukon-test-reauth",
  ]) assert.throws(() => assertEngine([...flags, extra].join(" "), data));
  for (const drop of [1, 2, 3]) {
    assert.throws(() => assertEngine(flags.filter((_, i) => i !== drop).join(" "), data));
    assert.throws(() => assertEngine(flags.with(drop, flags[drop] + "-different").join(" "), data));
  }
  for (const extra of ["--user-data-dir=" + data, "-user-data-dir=elsewhere", "--", "--use-mock-keychain=false"]) {
    assert.throws(() => assertEngine([...flags, extra].join(" "), data));
  }
});

test("для чистого профиля используется только встроенный менеджер", () => {
  const seed = profileSeed("http://127.0.0.1:31202/");
  assert.equal(seed.settings.cliControl, true);
  assert.equal(seed.settings.cliPrivateWindows, false);
  assert.deepEqual(Object.values(seed.profiles).map(p => p.passwordManager), ["yukon", "yukon"]);
  assert.equal(seed.tabs.length, 1);
});

test("каждое нажатие разблокировки требует отдельного отказа без показа системного диалога", () => {
  const denial = "[engine] [yukon] OS reauth (пароли) in a hidden test instance, no prompt: denied";
  assert.equal(countDeniedReauth("log"), 0);
  assert.equal(countDeniedReauth(denial), 1);
  assert.equal(countDeniedReauth(denial + "\n" + denial), 2);
  for (const wrong of ["granted", "unknown", "denied-suffix"]) {
    assert.throws(() => countDeniedReauth(denial + "\n" + denial.replace("denied", wrong)));
  }
  assert.throws(() => countDeniedReauth(denial.replace("no prompt", "other mode")));
});

const known = { username: "demo", password: "only-a-sample" };
const host = "127.0.0.1:45678";
const origin = "http://" + host;
const route = "/test";

test("менеджер возвращает только безопасные метаданные нужной записи", () => {
  const row = { username: known.username, origin, created: null, modified: null };
  assertMetadata([row], origin, known);
  for (const tampered of [
    { password: known.password }, { note: "marker" }, { username: "other" }, { origin: "http://localhost" },
    { modified: known.password }, { created: known.password },
  ]) {
    assert.throws(() => assertMetadata([{ ...row, ...tampered }], origin, known),
      error => !error.message.includes(known.password));
  }
  assert.throws(() => assertMetadata([row, row], origin, known));
});

test("локальная форма не отражает образец и отвергает неожиданный источник, адрес или содержимое", async () => {
  const state = { host, route, known, confirmed: 0 };
  const handler = loginHandler(state);
  async function request({ method = "POST", target = host, sender = origin, url = route, body = new URLSearchParams(known).toString() } = {}) {
    const headers = { host: target, origin: sender, "content-type": "application/x-www-form-urlencoded" };
    const req = Object.assign(Readable.from([Buffer.from(body)]), { method, url, headers });
    const res = {
      writeHead(status, headers) { Object.assign(this, { status, headers }); return this; },
      end(content) { this.content = content; },
    };
    await handler(req, res);
    assert.ok(!String(res.content).includes(known.password));
    return res;
  }
  for (const target of [host, "localhost:45678"]) {
    const page = await request({ method: "GET", target });
    assert.equal(page.status, 200);
    assert.ok(page.headers["Content-Security-Policy"].includes("form-action 'self'"));
    assert.equal(page.headers["Cache-Control"], "no-store");
  }
  for (const options of [
    { target: "localhost:45678" }, { method: "PUT" }, { sender: "http://localhost:45678" },
    { target: "example.invalid" }, { url: "/other" }, { body: "x".repeat(2048) },
    { body: new URLSearchParams(known).toString() + "&username=another" }, { body: "username=demo&password=wrong" },
  ]) assert.ok((await request(options)).status >= 400);
  assert.equal(state.confirmed, 0);
  assert.equal((await request()).status, 200);
  assert.equal(state.confirmed, 1);
});

test("проверка базы отклоняет ссылки, неподходящий тестовый ключ, отсутствие баз и открытый пароль", t => {
  const probe = mkdtempSync(join(realpathSync(tmpdir()), ".yu-logins-"));
  t.after(() => rmSync(probe, { recursive: true, force: true }));
  const engine = join(probe, "Chromium");
  const profile = join(engine, "River");
  const db = join(profile, "Login Data");
  mkdirSync(profile, { recursive: true });
  assert.throws(() => checkLoginFiles(probe, known, 0));
  const fake = join(probe, "fake");
  writeFileSync(fake, "test");
  symlinkSync(fake, db);
  assert.throws(() => checkLoginFiles(probe, known, 0), { code: "ERR_ASSERTION" });
  rmSync(db);
  const key = join(engine, "Test Safe Storage Key");
  writeFileSync(db, known.password);
  const refuseKey = () => assert.throws(() => checkLoginFiles(probe, known, 1),
    error => error.code === "ERR_ASSERTION" && !error.message.includes("открытый пароль"));
  symlinkSync(fake, key);
  refuseKey();
  rmSync(key);
  writeFileSync(key, "", { mode: 0o600 });
  refuseKey();
  writeFileSync(key, "mock");
  chmodSync(key, 0o644);
  refuseKey();
  chmodSync(key, 0o600);
  for (const encoding of ["utf8", "utf16le"]) {
    writeFileSync(db, "header." + known.password + ".tail", encoding);
    assert.throws(() => checkLoginFiles(probe, known, 1),
      error => error.message.includes("открытый пароль") && !error.message.includes(known.password));
  }
});
