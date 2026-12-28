import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { lstatSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import {
  commandLineProblem, engineCommandLine, madeUpLogin, saveLogin, signatureOf, signatureProblem,
} from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { connectControl } from "../verify-packaged-features.mjs";
import { buildPath } from "./scenario.mjs";

export function profileSeed(url) {
  return session({
    profiles: [{ name: "River", passwordManager: "yukon" }, { name: "Ridge", passwordManager: "yukon" }],
    tabs: [{ id: "seed", url }],
    settings: {
      cliControl: true, cliPrivateWindows: false, restoreSession: true, searchSuggestions: false,
      warnBeforeClosingWindow: false, warnBeforeClosingLastTab: false, warnBeforeQuitting: false,
    },
  });
}

export function assertEngine(command, data) {
  assert.ok(!commandLineProblem(command), "Нужна тестовая связка ключей Chromium");
  const fields = command.split(/\s+/).map(part => part.replace(/^-(?=[a-z])/, "--"));
  assert.ok(!fields.includes("--"));
  for (const field of fields) {
    if (field.startsWith("--yukon-data-dir")) assert.ok(field === "--yukon-data-dir=" + data);
    if (field.startsWith("--yukon-test")) assert.ok(field === "--yukon-test=keychain=file", "Посторонние настройки тестов");
    assert.ok(!field.includes("reauth"), "Изменение повторной аутентификации запрещено");
  }
  for (const flag of ["--use-mock-keychain", "--yukon-background", "--user-data-dir=" + join(data, "Chromium")]) {
    const matching = fields.filter(part => part.split("=")[0] === flag.split("=")[0]);
    const repeatedMock = flag === "--use-mock-keychain" && matching.length === 2;
    assert.ok((matching.length === 1 || repeatedMock) && matching.every(arg => arg === flag), "Неверные параметры запуска тестового профиля");
  }
}

function checkBackend(data) {
  assert.ok(/\/\.yu-logins-[a-zA-Z0-9]{6}$/.test(data));
  const root = lstatSync(data);
  assert.ok(root.isDirectory() && root.uid === process.getuid() && (root.mode & 0o777) === 0o700);
  const engine = join(data, "Chromium");
  assert.equal(realpathSync(engine), engine);
  const path = join(engine, "Test Safe Storage Key");
  const key = lstatSync(path, { throwIfNoEntry: false });
  if (!key) return "mock";
  assert.ok(key.isFile() && key.size > 0 && key.nlink === 1 && key.uid === root.uid && (key.mode & 0o777) === 0o600);
  assert.ok(path === realpathSync(path));
  return "file";
}

export function checkLoginFiles(data, known, count) {
  const engine = join(data, "Chromium");
  checkBackend(data);
  let found = 0;
  let rows = 0;
  for (const dir of readdirSync(engine, { withFileTypes: true })) {
    if (!dir.isDirectory()) continue;
    const db = join(engine, dir.name, "Login Data");
    const stat = lstatSync(db, { throwIfNoEntry: false });
    if (!stat) continue;
    assert.ok(stat.isFile() && stat.nlink === 1 && stat.uid === process.getuid());
    assert.equal(realpathSync(db), db);
    const contents = readFileSync(db);
    assert.ok(!contents.includes(known.password) && !contents.includes(known.password, 0, "utf16le"),
      "В тестовой базе обнаружен открытый пароль");
    const query = "SELECT count(*),count(CASE WHEN typeof(password_value)='blob' AND length(password_value)>0 THEN 1 END) FROM logins";
    const result = execFileSync("/usr/bin/sqlite3", ["-init", "/dev/null", "-batch", "-readonly", db, query],
      { encoding: "utf8", env: { HOME: data }, timeout: 5000 }).trim();
    const [total, blobs] = result.split("|").map(Number);
    assert.equal(total, blobs);
    rows += total;
    found++;
  }
  assert.ok(found > 0);
  assert.equal(rows, count);
}

export function assertMetadata(list, origin, known) {
  assert.ok(Array.isArray(list) && list.length === 1);
  const [item] = list;
  assert.ok(item.origin === origin && item.username === known.username);
  assert.ok(Object.keys(item).sort().join(",") === "created,modified,origin,username");
  assert.ok([item.created, item.modified].every(v => v === null || Number.isFinite(v)));
  assert.ok(!JSON.stringify(item).includes(known.password));
}

const form = `<!doctype html><title>Yukon</title><form method="post">
<label>River<input name="username" autocomplete="username" required></label>
<label>Key<input name="password" type="password" autocomplete="current-password" required></label>
<button>Enter</button></form>`;

export function loginHandler(state) {
  return async (req, res) => {
    const host = req.headers.host;
    const control = state.host.replace("127.0.0.1:", "localhost:");
    if (req.url !== state.route || ![state.host, control].includes(host)) return res.writeHead(404).end();
    const headers = {
      "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
      "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'",
    };
    if (req.method === "GET") return res.writeHead(200, { ...headers, "Set-Cookie": "probe=1; Max-Age=300; SameSite=Strict; HttpOnly" }).end(form);
    if (req.method !== "POST" || host !== state.host || req.headers.origin !== "http://" + host ||
        req.headers["content-type"] !== "application/x-www-form-urlencoded") return res.writeHead(403).end();
    const body = [];
    let size = 0;
    try {
      for await (const part of req) {
        size += part.length;
        if (size > 1024) return res.writeHead(413).end();
        body.push(part);
      }
    } catch { return res.writeHead(400).end(); }
    const fields = new URLSearchParams(Buffer.concat(body).toString());
    if (fields.size !== 2 || fields.get("username") !== state.known.username ||
        fields.get("password") !== state.known.password) return res.writeHead(400).end();
    state.confirmed++;
    res.writeHead(200, headers).end("<!doctype html><title>Accepted</title>River");
  };
}

async function click(page, selector) {
  const point = await page.eval(`(() => {
    const box = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  })()`);
  for (const type of ["mousePressed", "mouseReleased"]) {
    await page.send("Input.dispatchMouseEvent", { type, ...point, button: "left", clickCount: 1 });
  }
}

export async function checkForm(app, call, profile, url, state, fill) {
  const win = await call("windows.create", { url, profile });
  assert.ok(win.id);
  const page = await app.page(t => t.url === url && t.title === "Yukon" && t.id !== state.seed);
  try {
    await until(() => page.eval(`document.readyState === "complete" && document.forms.length === 1 &&
      performance.getEntriesByType("paint").some(p => p.name === "first-contentful-paint")`), "paint");
    if (profile === "ridge") assert.equal((await call("passwords.list", { profile })).length, 0);
    const before = state.confirmed;
    if (fill) {
      await until(() => page.eval('document.querySelector("[type=password]").matches(":autofill")'), "autofill");
      await click(page, "button");
      await until(() => state.confirmed > before, "local submission");
      assert.equal(state.confirmed, before + 1);
    } else {
      const empty = 'Array.from(document.querySelectorAll("input")).filter(field => !field.value && !field.matches(":autofill")).length === 2';
      await click(page, "[name=username]");
      const end = Date.now() + 1800;
      do {
        assert.equal(await page.eval(empty), true, "Посторонняя форма заполнена");
        await sleep(120);
      } while (Date.now() < end);
      assert.equal(state.confirmed, before);
    }
  } finally {
    page.close();
    assert.equal((await call("windows.close", { window: win.id })).ok, true);
  }
}

export function countDeniedReauth(output) {
  const events = output.split("\n").filter(line => line.includes("[yukon] OS reauth"));
  for (const line of events) {
    assert.ok(/\[yukon\] OS reauth \(.+\) in a hidden test instance, no prompt: denied\s*$/.test(line),
      "Получен неожиданный результат разблокировки");
  }
  return events.length;
}

async function checkLock(app, data) {
  const control = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 15000 });
  const denied = () => countDeniedReauth(app.output());
  try {
    assert.equal(denied(), 0);
    await control.must("open_url", { url: "yukon://settings/passwords" });
    await sleep(1200);
    for (const n of [1, 2]) {
      assert.equal(denied(), n - 1);
      const unlock = { type: "click", native: true, x: 554, y: 473 };
      await control.must("input", { window: "settings", actions: [unlock] });
      await until(() => denied() === n, "отказ разблокировки " + n, 5000, 100);
      await sleep(400);
      assert.equal(denied(), n);
    }
    console.log("Повторная разблокировка снова потребовала подтверждения. Оба запроса отклонены.");
  } finally { control.close(); }
}

async function runRound(app, data, site, round, verifyLock) {
  assertEngine(await engineCommandLine(app), data);
  checkBackend(data);
  const origin = "http://" + site.host;
  const url = origin + site.route;
  const neighbor = url.replace("127.0.0.1", "localhost");
  const seed = await app.page(t => t.url === url && t.title === "Yukon");
  site.seed = seed.target.id;
  seed.close();
  const client = await connectControl(join(data, "YukonControl.sock"));
  const { call } = client;
  const list = profile => call("passwords.list", { profile });
  try {
    if (round === 0) {
      assert.equal((await list("default")).length, 0);
      await saveLogin(app, url, site.known);
      await until(async () => (await list("default")).length > 0, "saved sample");
    }
    if (round === 2) {
      assert.equal((await list("default")).length, 0);
      await checkForm(app, call, "default", url, site, false);
      if (verifyLock) await checkLock(app, data);
      return;
    }
    console.log("Тестовое хранилище " + checkBackend(data));
    assertMetadata(await list("default"), origin, site.known);
    await checkForm(app, call, "default", url, site, true);
    await checkForm(app, call, "ridge", url, site, false);
    await checkForm(app, call, "default", neighbor, site, false);
    if (round === 1) {
      if (verifyLock) {
        await checkLock(app, data);
        assertMetadata(await list("default"), origin, site.known);
      }
      const removed = await call("passwords.remove", { profile: "default", origin, username: site.known.username });
      assert.equal(removed.ok, true);
      assert.equal((await list("default")).length, 0);
    }
  } finally { client.close(); }
}

async function run(verifyLock) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath(verifyLock ? undefined : "build");
  const binary = join(bundle, "Contents/MacOS/yukon");
  assert.equal(binary, realpathSync(binary));
  assert.equal(signatureProblem(signatureOf(bundle)), null);
  const data = mkdtempSync(join(homedir(), ".yu-logins-"));
  let app;
  const site = { route: "/" + randomUUID(), known: madeUpLogin(), confirmed: 0 };
  const server = createServer(loginHandler(site));
  try {
    await withCleanup(async () => {
      assert.ok(realpathSync(data) === data && (lstatSync(data).mode & 0o777) === 0o700);
      server.listen(0, "127.0.0.1");
      await once(server, "listening");
      site.host = "127.0.0.1:" + server.address().port;
      for (const round of [0, 1, 2]) {
        assert.equal(signatureProblem(signatureOf(bundle)), null);
        const settings = verifyLock && (round === 1 || round === 2);
        app = await launch(bundle, {
          data, log: join(data, `app-${round}.log`), test: { keychain: "file" },
          env: { HOME: data, CFFIXED_USER_HOME: data, ...(settings ? { YUKON_TEST_INPUT: "1", YUKON_FRAME_TAP: "" } : {}) },
          instance: { syncFolder: join(data, "Sync") },
          args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain", ...(settings ? ["--enable-logging=stderr"] : [])],
          ...(round === 0 ? {
            session: profileSeed("http://" + site.host + site.route), onboarded: true,
            files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
          } : {}),
        });
        await runRound(app, data, site, round, settings);
        assert.equal((await app.quit()).how, "quit");
        assert.ok(app.exited);
        checkLoginFiles(data, site.known, round === 0 ? 1 : 0);
        console.log(["Сохранение и заполнение", "Перезапуск, повторное заполнение и удаление", "Отсутствие после перезапуска"][round] + " проверены.");
      }
      assert.equal(site.confirmed, 2);
    }, async () => {
      server.close();
      server.closeAllConnections();
      try {
        if (app && !app.exited) await app.quit();
      } finally {
        if (!app || app.exited) rmSync(data, { recursive: true, force: true });
        assert.ok(forgetAppsChecked([bundle]).ok);
      }
    });
  } catch (error) {
    const message = String(error.message).replaceAll(site.known.password, "[test]").replaceAll(site.known.username, "[test]");
    const at = String(error.stack).match(/passwords.mjs:(\d+)/)?.[1];
    throw new Error(at ? message + " @" + at : message);
  }
}

if (process.argv[1] === import.meta.filename) {
  const verifyLock = process.argv[3] === "--check-lock";
  assert.deepEqual(process.argv.slice(2), verifyLock ? ["--run", "--check-lock"] : ["--run"],
    "node scripts/verification/passwords.mjs --run [--check-lock]");
  await run(verifyLock);
}
