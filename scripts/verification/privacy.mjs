import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { mkdtempSync, realpathSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { connectControl } from "../verify-packaged-features.mjs";
import { buildPath } from "./scenario.mjs";

export function seed(url) {
  return session({
    profiles: ["River", { id: "ridge", name: "Ridge" }],
    tabs: [{ id: "port", url, title: "Yukon" }],
    settings: {
      cliPrivateWindows: true, restoreSession: true, searchSuggestions: false,
      warnBeforeClosingWindow: false, warnBeforeClosingLastTab: false, warnBeforeQuitting: false,
    },
  });
}

async function visit(value) {
  const send = report => fetch(location.pathname, { method: "POST", body: JSON.stringify(report) });
  try {
    const database = await new Promise((resolve, reject) => {
      const request = indexedDB.open("yukon-demo", 1);
      request.onupgradeneeded = () => request.result.createObjectStore("names");
      request.onerror = () => reject(request.error);
      request.onsuccess = () => resolve(request.result);
    });
    async function entry(update) {
      return new Promise((resolve, reject) => {
        const transaction = database.transaction("names", update ? "readwrite" : "readonly");
        transaction.onabort = () => reject(transaction.error);
        const store = transaction.objectStore("names");
        const request = store.get("name");
        if (update) store.put(update, "name");
        transaction.oncomplete = () => resolve(request.result ?? null);
      });
    }
    const read = async () => ({
      cookie: document.cookie.match(/(?:^|; )yukondemo=([a-z]+)/)?.[1] ?? null,
      local: localStorage.getItem("yukondemo"),
      indexed: await entry(null),
    });
    const before = await read();
    if (value) {
      document.cookie = "yukondemo=" + value + "; Path=/; SameSite=Strict; Max-Age=3600";
      localStorage.setItem("yukondemo", value);
      await entry(value);
    }
    const after = await read();
    database.close();
    await send({ before, after });
  } catch (error) {
    await send({ error: error.name });
  }
}

export function handler(routes) {
  return async (req, res) => {
    const route = routes.get(req.url);
    if (!route || route.host !== req.headers.host) return res.writeHead(404).end();
    if (req.method === "GET") {
      const nonce = randomUUID();
      const script = route.ready ? "" : `<script nonce="${nonce}">(${visit})(${JSON.stringify(route.value)})</script>`;
      return res.writeHead(200, {
        "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
        "Content-Security-Policy": `default-src 'none'; script-src 'nonce-${nonce}'; connect-src 'self'; frame-ancestors 'none'`,
      }).end(`<!doctype html><title>Yukon</title><body>Yukon${script}</body>`);
    }
    if (req.method !== "POST" || route.ready || req.headers.origin !== "http://" + route.host) {
      return res.writeHead(403).end();
    }
    if (Object.hasOwn(route, "report")) return res.writeHead(409).end();
    let body = "";
    try {
      for await (const chunk of req) {
        if (body.length + chunk.length > 1024) return res.writeHead(413).end();
        body += chunk;
      }
      route.report = JSON.parse(body);
    } catch { return res.writeHead(400).end(); }
    res.writeHead(204).end();
  };
}

const values = name => ({ cookie: name, local: name, indexed: name });

export function checkReport(report, old, update, label) {
  assert.deepEqual(report, { before: values(old), after: values(update ?? old) }, label);
}

async function until(label, probe) {
  const end = Date.now() + 20000;
  do {
    const value = await probe();
    if (value) return value;
    await sleep(80);
  } while (Date.now() < end);
  throw new Error("Истекло время ожидания " + label);
}

async function checkStorage(call, routes, port) {
  const privateUrls = new Set();
  async function open(label, old, { update = null, profile = "default", host = "127.0.0.1", hidden = false } = {}) {
    const path = "/" + label + "-" + randomUUID();
    const route = { host: host + ":" + port, value: update };
    routes.set(path, route);
    const url = "http://" + route.host + path;
    const window = await call("windows.create", { profile, private: hidden, url });
    assert.ok(window.id);
    if (hidden) {
      assert.equal(window.private, true);
      privateUrls.add(url);
    }
    await until(label, () => Object.hasOwn(route, "report"));
    checkReport(route.report, old, update, label);
    if (hidden) {
      const visible = await call("tabs.list");
      assert.ok(!visible.some(tab => privateUrls.has(tab.url)));
    }
    return { url, close: async () => {
      const result = await call("windows.close", { window: window.id });
      assert.equal(result.ok, true);
    } };
  }

  const normal = await open("ordinary", null, { update: "river" });
  const other = await open("profile", null, { profile: "ridge", update: "ridge" });
  const site = await open("origin", null, { host: "localhost", update: "hill" });
  const first = await open("private", null, { hidden: true, update: "cloud" });
  const second = await open("shared", "cloud", { hidden: true });
  await first.close();
  const third = await open("remaining", "cloud", { hidden: true });
  await second.close();
  await third.close();
  await (await open("fresh", null, { hidden: true })).close();
  await (await open("still-normal", "river")).close();
  await (await open("still-other", "ridge", { profile: "ridge" })).close();
  await (await open("still-site", "hill", { host: "localhost" })).close();
  for (const [profile, expected, absent] of [["default", normal, other], ["ridge", other, normal]]) {
    const history = await until("history " + profile, async () => {
      const { items } = await call("history.search", { profile, limit: 100 });
      return items.some(item => item.url === expected.url) && items;
    });
    assert.ok(!history.some(item => privateUrls.has(item.url) || item.url === absent.url));
  }
  for (const window of [normal, other, site]) await window.close();
  console.log("Проверены cookie, localStorage, IndexedDB, изоляция профилей, приватная сессия и история.");
}

export async function checkPolicies(call, port) {
  const site = { origin: "http://127.0.0.1:" + port, profile: "default" };
  const other = [{ ...site, profile: "ridge" }, { ...site, origin: "http://localhost:" + port }];
  const kinds = ["camera", "microphone", "location", "notifications"];
  const read = async params => {
    const result = await call("sites.get", params);
    return Object.fromEntries(kinds.map(key => [key, result[key]]));
  };
  const initial = await read(site);
  const controls = await Promise.all(other.map(read));
  for (const type of kinds) {
    for (const rules of [initial, ...controls]) assert.equal(rules[type]?.isDefault, true, type);
    await call("sites.set", { ...site, type, value: "block" });
  }
  const blocked = await read(site);
  for (const type of kinds) {
    assert.equal(blocked[type].value, "block", type);
    assert.equal(blocked[type].isDefault, false, type);
  }
  assert.deepEqual(await Promise.all(other.map(read)), controls, "права другого сайта или профиля");
  for (const type of kinds) await call("sites.set", { ...site, type, value: "default" });
  assert.deepEqual(await read(site), initial, "возврат настроек сайта");
}

async function checkPrompt(app, call, url) {
  const win = await call("windows.create", { url, profile: "default" });
  await until("загрузки страницы разрешений", async () =>
    (await call("tabs.list")).some(tab => tab.url === url && tab.title === "Yukon" && !tab.loading));
  const view = await app.page(target => target.url === url && target.title === "Yukon");
  try {
    assert.equal(await view.eval("navigator.permissions.query({name:'geolocation'}).then(p => p.state)"), "prompt");
    await view.eval("navigator.geolocation.getCurrentPosition(() => {}, () => {})", { userGesture: true });
    const prompt = await until("запроса геопозиции", async () =>
      (await call("permissions.prompts")).find(p => p.window === win.id));
    assert.deepEqual(prompt.permissions, ["location"]);
    assert.equal(new URL(prompt.origin).origin, new URL(url).origin);
    assert.equal(prompt.queued, 0);
    await call("windows.close", { window: win.id });
    await until("закрытия запроса", async () => (await call("permissions.prompts")).length === 0);
  } finally { view.close(); }
  console.log("Запрос геопозиции привязан к сайту и окну и снят при его закрытии. Доступ не выдавался.");
}

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const binary = join(bundle, "Contents/MacOS/yukon");
  assert.equal(realpathSync(binary), binary);
  const routes = new Map();
  const server = createServer(handler(routes));
  const data = mkdtempSync(join(homedir(), ".yu-private-"));
  let app;
  await withCleanup(async () => {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    const socket = join(data, "YukonControl.sock");
    assert.ok(Buffer.byteLength(socket) <= 100);
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    const { port } = server.address();
    const host = "127.0.0.1:" + port;
    const page = () => {
      const path = "/" + randomUUID();
      routes.set(path, { host, ready: true });
      return "http://" + host + path;
    };
    const initial = page();
    app = await launch(bundle, {
      data, session: seed(initial), onboarded: true, test: { keychain: "file" },
      instance: { syncFolder: join(data, "Sync") },
      args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
      files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
    });
    (await app.page(target => target.url === initial, { timeout: 30000 })).close();
    const client = await connectControl(socket);
    try {
      await checkStorage(client.call, routes, port);
      await checkPolicies(client.call, port);
      console.log("Проверены блокировка и сброс настроек камеры, микрофона, геопозиции и уведомлений.");
      await checkPrompt(app, client.call, page());
    } finally { client.close(); }
  }, async () => {
    server.close();
    server.closeAllConnections();
    try {
      if (app) await app.quit();
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      const result = forgetAppsChecked([bundle]);
      assert.ok(result.ok, JSON.stringify(result.failures));
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  assert.deepEqual(process.argv.slice(2), ["--run"], "node scripts/verification/privacy.mjs --run");
  await run();
}
