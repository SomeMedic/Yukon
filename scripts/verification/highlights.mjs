import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { engineCommandLine } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, withCleanup } from "../lib/instance.mjs";
import { options } from "./install-cycle.mjs";
import { assertEngine } from "./passwords.mjs";
import { buildPath } from "./scenario.mjs";

function fixture(data, url) {
  const owner = createHash("sha256").update("101/default").digest("hex");
  const anchor = { text: "Юкон", left: 0, right: 0, scope: null, order: 0, count: 1 };
  const marks = [{ id: randomUUID(), url, color: "green", anchor }];
  mkdirSync(join(data, "Highlights"), { recursive: true });
  writeFileSync(join(data, "Highlights", owner + ".json"), JSON.stringify({ version: 1, owner, marks }));
  return session({
    profiles: [{ name: "Test", createdAt: 101 }],
    tabs: [{ id: "article", url }],
    settings: { restoreSession: true, warnBeforeQuitting: false, searchSuggestions: false },
  });
}

async function verify(page) {
  const read = `[...CSS.highlights].flatMap(([key, group]) => [...group].map(range =>
    [key.split("-").at(-1), range.toString(), range.startContainer.isConnected]))`;
  const expected = [["green", "Юкон", true]];
  const check = (label, value = expected) => until(async () => {
    const actual = await page.eval(read);
    return JSON.stringify(actual) === JSON.stringify(value);
  }, label);
  await check("highlight from disk");
  await page.eval('document.querySelector("p").replaceChildren("Река Юкон и её притоки")');
  await check("highlight in the new text node");
  await page.eval('history.pushState({}, "", "/other")');
  await check("highlight cleared on another route", []);
  await page.eval("history.back()");
  await check("highlight after going back");
  await page.send("Page.enable");
  let loaded = false;
  const unsubscribe = page.on("Page.loadEventFired", () => { loaded = true; });
  try {
    await page.send("Page.reload", { ignoreCache: true });
    await until(() => loaded, "article reload");
  } finally {
    unsubscribe();
  }
  await check("highlight after reload");
  assert.equal(await page.eval('document.querySelectorAll("mark").length'), 0);
}

async function run() {
  assert.equal(process.platform, "darwin");
  const build = buildPath();
  assert.equal(realpathSync(build), build);
  const server = createServer((_, response) => {
    response.writeHead(200, {
      "Content-Type": "text/html; charset=utf-8",
      "Content-Security-Policy": "default-src 'none'",
    });
    response.end("<!doctype html><title>Статья</title><p>Юкон</p>");
  });
  const root = mkdtempSync(join(homedir(), ".yu-marks-"));
  const opts = options(root, "clean");
  let app;
  await withCleanup(async () => {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const url = "http://127.0.0.1:" + server.address().port + "/article";
    app = await launch(build, { ...opts, onboarded: true, session: fixture(opts.data, url) });
    assertEngine(await engineCommandLine(app), opts.data);
    const page = await app.page(url, { timeout: 20000 });
    await withCleanup(() => verify(page), () => page.close());
  }, async () => {
    server.close();
    if (app && !app.exited) assert.equal((await app.quit()).how, "quit");
    if (app?.exited && !existsSync(join(opts.data, "Chromium", "SingletonLock"))) rmSync(root, { recursive: true });
  });
  console.log("PASS highlights from disk, DOM updates, navigation and reload");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await run();
