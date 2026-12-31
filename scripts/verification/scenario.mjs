import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, realpathSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { launch, session, sleep } from "../lib/instance.mjs";

const root = resolve(import.meta.dirname, "../..");

const host = "127.0.0.1", port = 47106;
export const origin = `http://${host}:${port}`;
export const visits = ["/base", "/river", "/summit"];
const user = "hiker@example.invalid", password = "Yukon-fixture-06";
const titles = {
  "/base": "Базовый лагерь", "/river": "Переправа", "/summit": "Вершина",
  "/weather": "Погода", "/login": "Учебный вход",
};

export function scenario() {
  return session({
    profiles: ["Yukon 06"],
    tabs: ["/base", "/weather", "/login"].map(path => ({
      id: "task06-" + path.slice(1), url: origin + path, title: titles[path],
    })),
    settings: { restoreSession: true, searchSuggestions: false, warnBeforeQuitting: false },
  });
}

const page = (title, body, status = 200) => ({
  status, html: `<!doctype html><html lang="ru"><meta charset="UTF-8"><title>${title}</title>
    <body><p>Yukon · Тест 06</p><h1>${title}</h1>${body}</body></html>`,
});
const redirect = (Location, cookie) => ({
  status: 303, headers: { Location, "Set-Cookie": `yukon06=${cookie}; Path=/; HttpOnly; SameSite=Strict` },
});

export function reply(method, path, body = "", cookie = "") {
  if (method === "POST" && path === "/login") {
    const fields = new URLSearchParams(body);
    return fields.size === 2 && fields.get("user") === user && fields.get("password") === password
      ? redirect("/account", "demo")
      : page("Вход отклонён", '<a href="/login">Ещё раз</a>', 403);
  }
  if (method === "POST" && path === "/logout") return redirect("/login", "; Max-Age=0");
  if (method === "GET") {
    if (path === "/account") return cookie.split(/;\s*/).includes("yukon06=demo")
      ? page("Вход выполнен", '<form method="post" action="/logout"><button>Выйти</button></form>')
      : page("Сначала войдите", '<a href="/login">Вход</a>', 401);
    if (path === "/login") return page(titles[path], `<form method="post" action="/login" autocomplete="off">
      <label>Почта <input type="email" name="user" value="${user}" readonly></label>
      <label>Пароль <input type="password" name="password" value="${password}" readonly></label>
      <button>Войти с тестовыми данными</button></form>`);
    if (path === "/weather") return page(titles[path], '<p>−8 °C · ясно</p><a href="/base">В лагерь</a>');
    if (visits.includes(path)) {
      const next = visits[visits.indexOf(path) + 1] ?? "/login";
      return page(titles[path], `<a href="${next}">${titles[next]}</a>`);
    }
  }
  return { status: 404 };
}

export async function handle(req, res) {
  if (req.headers.host !== `${host}:${port}` || (req.method === "POST" && req.headers.origin !== origin)) {
    return res.writeHead(403).end();
  }
  let body = "";
  try {
    for await (const chunk of req) {
      if (body.length + chunk.length > 256) return res.writeHead(413).end();
      body += chunk;
    }
  } catch { return res.destroy(); }
  const result = reply(req.method, req.url, body, req.headers.cookie);
  res.writeHead(result.status, {
    "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
    "Content-Security-Policy": "default-src 'none'; form-action 'self'; frame-ancestors 'none'",
    ...result.headers,
  }).end(result.html);
}

function serve() {
  const server = createServer(handle);
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, host, () => resolve(server));
  });
}

export async function waitFor(view, path) {
  for (let i = 0; i < 100; i++) {
    try {
      const { entries, currentIndex } = await view.send("Page.getNavigationHistory");
      if (entries[currentIndex]?.url === origin + path && await view.eval("document.readyState === 'complete' && location.href") === origin + path) return;
    } catch (error) {
      if (error.message !== 'Page.getNavigationHistory: {"code":-32000,"message":"Not attached to an active page"}' || i === 99) throw error;
    }
    await sleep(100);
  }
  throw new Error("Не загрузилась страница " + path);
}

async function checkBrowser(app) {
  const view = await app.page(t => t.url === origin + visits[0], { timeout: 30000 });
  try {
    await waitFor(view, visits[0]);
    for (const path of visits.slice(1)) {
      await view.eval("document.querySelector('a').click()", { userGesture: true });
      await waitFor(view, path);
    }
    const history = await view.send("Page.getNavigationHistory");
    assert.deepEqual(history.entries.slice(-3).map(entry => entry.url), visits.map(path => origin + path));
    await view.eval("document.querySelector('a').click()", { userGesture: true });
    await waitFor(view, "/login");
    for (const path of ["/account", "/login"]) {
      await view.eval("document.querySelector('button').click()", { userGesture: true });
      await waitFor(view, path);
      if (path === "/account") assert.equal(await view.eval("document.title"), "Вход выполнен");
    }
    const { cookies } = await view.send("Network.getCookies", { urls: [origin + "/account"] });
    assert.ok(!cookies.some(cookie => cookie.name === "yukon06"));
    console.log("Пройдены переходы в активной вкладке, учебный вход и выход.");
  } finally { view.close(); }
}

export function buildPath(dir = process.env.YUKON_BUILD_DIR || "build") {
  const app = resolve(root, dir, "Yukon.app");
  for (const folder of ["/Applications", "/System", join(homedir(), "Applications")]) {
    assert.ok(!app.toLowerCase().startsWith(folder.toLowerCase() + "/"), "Нужна отдельная тестовая сборка Yukon");
  }
  return app;
}

async function run() {
  assert.equal(process.platform, "darwin");
  const app = buildPath();
  assert.equal(realpathSync(app), app);
  const binary = join(app, "Contents/MacOS/yukon");
  assert.equal(realpathSync(binary), binary);
  assert.ok(statSync(binary).isFile());
  const server = await serve();
  try {
    const data = mkdtempSync(join(homedir(), ".yukon-task06-"));
    console.log("YUKON_DATA_DIR=" + data);
    assert.equal(statSync(data).mode & 0o777, 0o700);
    assert.ok(Buffer.byteLength(join(data, "YukonControl.sock")) <= 100);
    const instance = await launch(app, {
      data, session: scenario(), onboarded: true, test: { keychain: "file" },
      instance: { syncFolder: join(data, "Sync") },
      args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
    });
    try { await checkBrowser(instance); }
    finally { await instance.quit(); }
  } finally {
    server.close();
    execFileSync("bash", [join(root, "scripts/lib/launchservices.sh"), "forget", app]);
  }
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv[2] === "--run") await run();
  else if (process.argv[2] === "--serve") {
    await serve();
    console.log(origin + "/base");
  } else console.log("Выберите --run для скрытого прогона или --serve для локальных страниц.");
}
