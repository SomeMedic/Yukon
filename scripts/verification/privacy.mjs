import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import {
  closeSync, constants, fstatSync, lstatSync, mkdtempSync, openSync, readSync, readdirSync, realpathSync, rmSync, statSync,
} from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { devtools, launch, session, sleep, UBO_ID, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { connectControl } from "../verify-packaged-features.mjs";
import { checkDenied, checkPasskey, checkPermissionStates, visitPermissions } from "./privacy-api.mjs";
import { buildPath } from "./scenario.mjs";

export function seed(url) {
  return session({
    profiles: ["River", { id: "ridge", name: "Ridge" }],
    tabs: [{ id: "port", url, title: "Yukon" }],
    settings: {
      cliControl: true, cliPrivateWindows: true, restoreSession: true, searchSuggestions: false,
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
      if (route.frames) {
        const port = new URL("http://" + route.host).port;
        const policy = route.frames === "parent"
          ? "frame-src 'self' http://localhost:" + port + "; frame-ancestors 'none'"
          : "frame-ancestors http://127.0.0.1:" + port;
        return res.writeHead(200, {
          "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
          "Content-Security-Policy": "default-src 'none'; " + policy,
        }).end("<!doctype html><title>Yukon</title><body>Yukon</body>");
      }
      const nonce = randomUUID();
      const fn = route.permissions ? visitPermissions : visit;
      const value = route.permissions ? route.permissions === "request" : route.value;
      const script = route.ready ? "" : `<script nonce="${nonce}">(${fn})(${JSON.stringify(value)})</script>`;
      return res.writeHead(200, {
        "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
        "Permissions-Policy": "display-capture=()",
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

async function checkFrames(app, page, parent) {
  const view = await app.page(target => target.url === parent, { timeout: 30000 });
  try {
    const targets = async () => (await view.send("Target.getTargets")).targetInfos;
    await until("страницы с фреймом", () => view.eval("document.readyState === 'complete' && document.title === 'Yukon'"));
    const previous = new Set();
    for (const other of [false, true, false, true]) {
      const src = page("child", other ? "localhost" : "127.0.0.1");
      const sameDocument = await view.eval(`new Promise(resolve => {
        const frame = document.querySelector("iframe") ?? document.createElement("iframe");
        frame.onload = () => resolve(frame.contentDocument !== null);
        frame.src = ${JSON.stringify(src)};
        if (!frame.isConnected) document.body.append(frame);
      })`);
      assert.equal(sameDocument, !other, "Unexpected iframe origin");
      const active = await until("смены фрейма", async () => {
        const all = await targets();
        if (all.some(t => previous.has(t.url))) return false;
        const children = all.filter(t => t.url === src && t.type === "iframe");
        return other && children.length === 0 ? false : children;
      });
      assert.equal(active.length, Number(other));
      if (other) {
        assert.ok(active[0].targetId && active[0].targetId !== view.target.id);
        assert.equal(active[0].parentFrameId, view.target.id);
        assert.equal(active[0].parentId, view.target.id);
        const parentTarget = (await view.send("Target.getTargetInfo")).targetInfo;
        assert.ok(parentTarget.browserContextId);
        assert.equal(active[0].browserContextId, parentTarget.browserContextId);
      }
      previous.add(src);
    }
  } finally { view.close(); }
}

async function snapshotFilters(app) {
  const target = await until("фоновой страницы блокировщика", async () => (await app.targets()).find(t =>
    t.type === "background_page" && t.url.startsWith("chrome-extension://" + UBO_ID + "/")));
  const worker = await devtools(target);
  try {
    assert.equal(await worker.eval(`(async () => {
      await self.µBlock.isReadyPromise;
      const u = self.µBlock;
      if (!u.readyToFilter || !u.yukonBuiltFrom || u.inMemoryFilters.length || !Object.keys(u.availableFilterLists).length) return false;
      await u.selfieManager.create();
      return u.selfieIsInvalid === false;
    })()`, { timeout: 30000 }), true, "Снимок правил не создан");
  } finally { worker.close(); }
}

async function checkStorage(app, call, routes, port, restored) {
  const privateUrls = restored?.privateUrls ?? new Set();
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

  if (restored) {
    const river = await open("restored-river", "river");
    const ridge = await open("restored-ridge", "ridge", { profile: "ridge" });
    const site = await open("restored-site", "hill", { host: "localhost" });
    const fresh = await open("restored-private", null, { hidden: true });
    await fresh.close();
    await checkHistory(call, restored);
    for (const window of [river, ridge, site]) await window.close();
    return restored;
  }
  const normal = await open("ordinary", null, { update: "river" });
  const other = await open("profile", null, { profile: "ridge", update: "ridge" });
  const site = await open("origin", null, { host: "localhost", update: "hill" });
  const first = await open("private", null, { hidden: true, update: "cloud" });
  const second = await open("shared", "cloud", { hidden: true });
  await first.close();
  const third = await open("remaining", "cloud", { hidden: true });
  await snapshotFilters(app);
  await second.close();
  await third.close();
  await (await open("fresh", null, { hidden: true })).close();
  await (await open("still-normal", "river")).close();
  await (await open("still-other", "ridge", { profile: "ridge" })).close();
  await (await open("still-site", "hill", { host: "localhost" })).close();
  const markers = { ordinary: normal.url, other: other.url, privateUrls };
  await checkHistory(call, markers);
  for (const window of [normal, other, site]) await window.close();
  console.log("Проверены cookie, localStorage, IndexedDB, изоляция профилей, приватная сессия и история.");
  return markers;
}

export async function checkHistory(call, { ordinary, other, privateUrls }) {
  for (const [profile, expected, absent] of [["default", ordinary, other], ["ridge", other, ordinary]]) {
    const history = await until("history " + profile, async () => {
      const { items } = await call("history.search", { profile, limit: 100 });
      return items.some(item => item.url === expected) && items;
    });
    assert.ok(!history.some(item => privateUrls.has(item.url) || item.url === absent));
  }
}

const kinds = ["camera", "microphone", "location", "notifications"];

async function setPolicies(call, port, value) {
  for (const type of kinds) await call("sites.set", { origin: "http://127.0.0.1:" + port, profile: "default", type, value });
}

export async function checkPolicies(call, port, observe = async () => {}) {
  const site = { origin: "http://127.0.0.1:" + port, profile: "default" };
  const other = [{ ...site, profile: "ridge" }, { ...site, origin: "http://localhost:" + port }];
  const read = async params => {
    const result = await call("sites.get", params);
    return Object.fromEntries(kinds.map(key => [key, result[key]]));
  };
  await observe("initial");
  const initial = await read(site);
  const controls = await Promise.all(other.map(read));
  for (const type of kinds) {
    for (const rules of [initial, ...controls]) assert.equal(rules[type]?.isDefault, true, type);
  }
  await setPolicies(call, port, "block");
  const blocked = await read(site);
  for (const type of kinds) {
    assert.equal(blocked[type].value, "block", type);
    assert.equal(blocked[type].isDefault, false, type);
  }
  assert.deepEqual(await Promise.all(other.map(read)), controls, "права другого сайта или профиля");
  await observe("blocked");
  await setPolicies(call, port, "default");
  assert.deepEqual(await read(site), initial, "возврат настроек сайта");
  await observe("reset");
}

function inspectPermissions(call, routes, port, markers) {
  return async stage => {
    for (const context of ["river", "ridge", "origin", "private"]) {
      const hidden = context === "private";
      const profile = context === "ridge" ? "ridge" : "default";
      const host = (context === "origin" ? "localhost" : "127.0.0.1") + ":" + port;
      const path = "/" + randomUUID();
      const url = "http://" + host + path;
      const request = stage === "blocked" && (context === "river" || hidden);
      const route = { host, permissions: request ? "request" : "query" };
      routes.set(path, route);
      const win = await call("windows.create", { url, profile, private: hidden });
      assert.ok(win.id);
      if (hidden) {
        assert.equal(win.private, true);
        markers.privateUrls.add(url);
      }
      try {
        const result = await until("проверки прав " + context, () => route.report);
        if (request) checkDenied(result);
        else {
          checkPermissionStates(result.states);
        }
        assert.deepEqual(await call("permissions.prompts"), []);
      } finally { await call("windows.close", { window: win.id }); }
    }
  };
}

async function checkKey(app, call, url) {
  const win = await call("windows.create", { url, profile: "default" });
  const view = await app.page(target => target.url === url && target.title === "Yukon");
  try { await checkPasskey(view); }
  finally {
    view.close();
    await call("windows.close", { window: win.id });
  }
  console.log("Проверены регистрация и вход на localhost через виртуальный ключ WebAuthn.");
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

const controls = ["YukonControl.sock", "YukonControl.sock.lock", "YukonControl.json", "YukonControlApprovals.json"];

export function checkControls(data, requireSocket = false) {
  const root = lstatSync(data);
  assert.ok(root.isDirectory() && root.uid === process.getuid() && (root.mode & 0o777) === 0o700);
  let checked = 0;
  for (const name of controls) {
    const info = lstatSync(join(data, name), { throwIfNoEntry: false });
    const socket = name === controls[0];
    if (!info && !(requireSocket && socket)) continue;
    assert.ok(info && (socket ? info.isSocket() : info.isFile()), "Неверный тип объекта управления");
    assert.ok(info.uid === root.uid && info.nlink === 1 && (info.mode & 0o7777) === 0o600, "Неверные права управления");
    checked++;
  }
  return checked;
}

export function scanProfile(data, { ordinary, privateUrls }) {
  const stats = {
    controls: checkControls(data), files: 0, symlinks: 0, special: 0, errors: 0, unchecked: 0,
    ordinaryFound: false, privateFound: 0,
  };
  const markers = [ordinary, ...privateUrls].map(url => [Buffer.from(url), Buffer.from(url, "utf16le")]);
  assert.ok(markers.length > 1 && markers.every(([bytes]) => bytes.length));
  const overlap = Math.max(...markers.map(pair => pair[1].length)) - 1;
  const block = Buffer.alloc(65536 + overlap);
  const found = new Set();
  function checkFile(path, info) {
    const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
    try {
      const opened = fstatSync(fd);
      assert.ok(opened.isFile() && opened.dev === info.dev && opened.ino === info.ino && opened.nlink === 1);
      let keep = 0, total = 0;
      for (;;) {
        const length = readSync(fd, block, keep, 65536, null);
        if (!length) break;
        total += length;
        const chunk = block.subarray(0, keep + length);
        markers.forEach((pair, index) => {
          if (!found.has(index) && pair.some(bytes => chunk.includes(bytes))) found.add(index);
        });
        keep = Math.min(chunk.length, overlap);
        chunk.copy(block, 0, chunk.length - keep);
      }
      assert.equal(total, info.size);
    } finally { closeSync(fd); }
    stats.files++;
  }
  function visit(path) {
    try {
      const info = lstatSync(path);
      if (info.isSymbolicLink()) stats.symlinks++;
      else if (info.uid !== process.getuid() || info.dev !== device) stats.unchecked++;
      else if (info.isDirectory()) {
        for (const name of readdirSync(path)) {
          if (path === data && controls.includes(name)) continue;
          visit(join(path, name));
        }
      } else if (!info.isFile()) stats.special++;
      else if (info.nlink !== 1) stats.unchecked++;
      else checkFile(path, info);
    } catch { stats.errors++; }
  }
  const device = lstatSync(data).dev;
  visit(data);
  stats.ordinaryFound = found.delete(0);
  stats.privateFound = found.size;
  stats.ok = stats.ordinaryFound && !stats.privateFound && !stats.errors && !stats.unchecked;
  return stats;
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
    const page = (frames, name = "127.0.0.1") => {
      const host = name + ":" + port;
      const path = "/" + randomUUID();
      routes.set(path, { host, ready: true, frames });
      return "http://" + host + path;
    };
    const initial = page("parent");
    const options = {
      data, env: { HOME: data, CFFIXED_USER_HOME: data }, test: { keychain: "file", systemMediaPermission: "denied", screenRecording: "denied" },
      instance: { syncFolder: join(data, "Sync") },
      args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
    };
    app = await launch(bundle, {
      ...options, session: seed(initial), onboarded: true,
      files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
    });
    await checkFrames(app, page, initial);
    const checked = checkControls(data, true);
    console.log("Объекты управления с правами 0600:", checked);
    const client = await connectControl(socket);
    let markers;
    try {
      markers = await checkStorage(app, client.call, routes, port);
      await checkKey(app, client.call, page(null, "localhost"));
      await checkPolicies(client.call, port, inspectPermissions(client.call, routes, port, markers));
      console.log("Проверены отказы пяти API на обычной и приватной страницах, сброс и изоляция настроек сайта и профиля.");
      await checkPrompt(app, client.call, page());
      await setPolicies(client.call, port, "block");
    } finally { client.close(); }
    const stopped = await app.quit();
    assert.ok(stopped.how === "quit" && app.exited, "Нужно штатное завершение тестового экземпляра");
    const result = scanProfile(data, markers);
    console.log("Проверка профиля после выхода", JSON.stringify(result));
    assert.ok(result.ok, "Проверка следов приватных адресов не пройдена");
    app = await launch(bundle, options);
    await checkFrames(app, page, initial);
    checkControls(data, true);
    const reopened = await connectControl(socket);
    try {
      await checkStorage(app, reopened.call, routes, port, markers);
      const observe = inspectPermissions(reopened.call, routes, port, markers);
      await observe("blocked");
      await setPolicies(reopened.call, port, "default");
      await observe("reset");
      await checkHistory(reopened.call, markers);
      console.log("После перезапуска подтверждены сохранённые запреты, повторный сброс и изоляция приватной истории.");
    } finally { reopened.close(); }
    assert.equal((await app.quit()).how, "quit");
    assert.ok(app.exited);
    const after = scanProfile(data, markers);
    console.log("Повторная проверка профиля после перезапуска", JSON.stringify(after));
    assert.ok(after.ok);
    console.log("До и после перезапуска проверены хранилища и история двух профилей, пустая приватная сессия и переходы вложенной страницы между сайтами.");
  }, async () => {
    server.close();
    server.closeAllConnections();
    try {
      if (app && !app.exited) await app.quit();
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
