import assert from "node:assert/strict";
import { Readable } from "node:stream";
import test from "node:test";
import { checkPolicies, checkReport, handler, seed } from "./privacy.mjs";

const values = name => ({ cookie: name, local: name, indexed: name });
const report = { before: values(null), after: values("cloud") };

test("сценарий начинает с одного обычного окна и двух независимых учебных профилей", () => {
  const state = seed("http://127.0.0.1:45678/demo");
  assert.deepEqual(state.profileOrder, ["default", "ridge"]);
  assert.equal(state.windows.length, 1);
  assert.equal(state.windows[0].incognito, false);
  assert.equal(state.tabs.length, 1);
  assert.equal(state.tabs[0].profileId, "default");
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
