import assert from "node:assert/strict";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { binaryOf, launch, session, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";

const filename = "yukon-check.txt";
export const payload = Buffer.from("Yukon · Проверка загрузки\n".repeat(2048));

const pages = new Map([
  ["/camp", "Лагерь"],
  ["/river", 'Река · <a href="/summit">Продолжить</a>'],
  ["/map", "Карта"],
  ["/summit", 'Вершина · <a href="/file">Скачать</a>'],
]);

export function fixture(host, { method, headers, url }) {
  if (method !== "GET" || headers.host !== host) return { status: 403 };
  if (url === "/file") return {
    status: 200, body: payload,
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
      "Content-Disposition": `attachment; filename="${filename}"`,
      "Content-Length": payload.length,
    },
  };
  if (!pages.has(url)) return { status: 404 };
  return {
    status: 200,
    headers: { "Content-Type": "text/html; charset=utf-8" },
    body: `<!doctype html><html lang="ru"><meta charset="utf-8"><title>Yukon</title><body>${pages.get(url)}</body></html>`,
  };
}

export function seed(origin) {
  return session({
    profiles: ["Yukon 11"],
    tabs: ["camp", "river", "map"].map(id => ({ id, url: origin + "/" + id })),
    settings: { restoreSession: true, cliControl: true, searchSuggestions: false, warnBeforeQuitting: false },
  });
}

export function launchOptions(home) {
  return {
    data: join(home, "data"),
    env: { HOME: home, CFFIXED_USER_HOME: home },
    instance: { syncFolder: join(home, "Sync"), downloadsDir: join(home, "data", "Downloads") },
    test: { keychain: "file" },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
  };
}

export function backupFiles(text, backupAt) {
  const session = JSON.parse(text);
  return {
    "session.json": text.slice(0, Math.floor(text.length / 2)),
    "session-backup-1.json": { backupAt, session },
  };
}

export function checkTabs(origin, rows) {
  assert.deepEqual(rows.map(({ id, url, active }) => [id, url, active]), [
    ["camp", origin + "/camp", false],
    ["river", origin + "/summit", true],
    ["map", origin + "/map", false],
  ]);
}

export function checkDownload(item, origin, folder, bytes) {
  assert.equal(item.url, origin + "/file");
  assert.equal(item.filename, filename);
  assert.equal(item.path, join(folder, filename));
  assert.equal(item.state, "finished");
  assert.equal(item.received, payload.length);
  assert.equal(item.total, payload.length);
  assert.ok(bytes.equals(payload), "Содержимое загрузки изменилось");
}

async function downloaded(control, origin, folder) {
  const item = await until(async () => {
    const { items } = await control.must("downloads.list", {});
    if (!items.length) return false;
    assert.equal(items.length, 1);
    const [file] = items;
    if (file.state === "downloading") return false;
    assert.equal(file.state, "finished", JSON.stringify(file));
    return file;
  }, "downloads.list");
  const path = join(folder, filename);
  assert.equal(realpathSync(path), path);
  checkDownload(item, origin, folder, readFileSync(path));
}

async function pageAt(browser, origin, path, check) {
  const url = origin + path;
  const page = await browser.page(t => t.url === url, { timeout: 30_000 });
  try {
    await until(() => page.eval("document.readyState === 'complete' && location.href === " + JSON.stringify(url)), path);
    await check?.(page);
  } finally { page.close(); }
}

async function exercise(browser, control, origin, folder) {
  await pageAt(browser, origin, "/camp");
  await control.must("activate_tab", { tab: "river" });
  const click = page => page.eval("document.querySelector('a').click()", { userGesture: true });
  await pageAt(browser, origin, "/river", click);
  await pageAt(browser, origin, "/summit", async page => {
    const settings = await control.must("downloads.settings", {});
    assert.equal(settings.folder, folder);
    assert.equal(settings.askWhereToSave, false);
    assert.equal(realpathSync(folder), folder);
    await click(page);
  });
  await downloaded(control, origin, folder);
  checkTabs(origin, await control.must("list_tabs"));
}

async function verify(browser, control, origin) {
  await pageAt(browser, origin, "/summit");
  checkTabs(origin, await control.must("list_tabs"));
}

function prepare(options) {
  mkdirSync(options.data, { recursive: true, mode: 0o700 });
  mkdirSync(options.instance.downloadsDir, { mode: 0o700 });
  writeGpuiAccess(options.data);
}

async function run(app, dir, origin) {
  const normal = launchOptions(join(dir, "normal"));
  const fallback = launchOptions(join(dir, "backup"));
  const folder = normal.instance.downloadsDir;
  const first = { onboarded: true, files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } } };
  async function round(options, check) {
    const browser = await launch(app, options);
    await withCleanup(async () => {
      const control = await GpuiControl.open(options.data, { timeoutMs: 15_000, alive: () => !browser.exited });
      try { await check(browser, control, origin, folder); }
      finally { control.close(); }
    }, async () => {
      assert.equal((await browser.quit()).how, "quit");
      assert.ok(browser.exited);
    });
  }
  prepare(normal);
  await round({ ...normal, ...first, session: seed(origin) }, exercise);
  console.log(`Проверены ${payload.length} байт, запись загрузки и три вкладки после перехода.`);
  await round(normal, async (browser, control) => {
    await verify(browser, control, origin);
    await downloaded(control, origin, folder);
  });
  console.log("После штатного выхода восстановлены вкладки, их порядок, активный адрес, запись загрузки и файл.");
  const saved = readFileSync(join(normal.data, "session.json"), "utf8");
  prepare(fallback);
  const backup = backupFiles(saved, Date.now());
  await round({ ...fallback, ...first, files: { ...first.files, ...backup } }, verify);
  const preserved = readdirSync(fallback.data).filter(name => name.startsWith("session-unreadable-"));
  assert.equal(preserved.length, 1);
  assert.equal(readFileSync(join(fallback.data, preserved[0]), "utf8"), backup["session.json"]);
  console.log("В отдельном профиле восстановлены три вкладки из резервной копии при неполном session.json.");
}

async function main() {
  assert.equal(process.platform, "darwin");
  const app = buildPath();
  assert.equal(realpathSync(app), app);
  const executable = binaryOf(app);
  assert.equal(realpathSync(executable), executable);
  assert.ok(statSync(executable).isFile());
  const server = createServer((req, res) => {
    const result = fixture("127.0.0.1:" + server.address().port, req);
    res.writeHead(result.status, {
      "Cache-Control": "no-store", "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'",
      ...result.headers,
    }).end(result.body);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const dir = mkdtempSync(join(homedir(), ".yu11-"));
  try {
    assert.equal(statSync(dir).mode & 0o777, 0o700);
    assert.equal(realpathSync(dir), dir);
    await run(app, dir, "http://127.0.0.1:" + server.address().port);
  } finally {
    server.close();
    const result = forgetAppsChecked([app]);
    const clients = ["normal", "backup"].map(home => join(dir, home, "data", "YukonControl.sock"));
    if (!clients.some(path => existsSync(path))) rmSync(dir, { recursive: true });
    else throw new Error("Каталог занят тестовым процессом: " + dir);
    assert.ok(result.ok, JSON.stringify(result.failures));
  }
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv[2] === "--run") await main();
  else console.log("Для скрытой проверки запустите с --run");
}
