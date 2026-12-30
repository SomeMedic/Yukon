import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { engineCommandLine } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { devtools, launch, sleep, uboIdOf, uboReady, withCleanup } from "../lib/instance.mjs";
import { options } from "./install-cycle.mjs";
import { assertEngine } from "./passwords.mjs";
import { buildPath } from "./scenario.mjs";

const origin = "https://yukon-smoke.invalid";
const json = '{"routes":[{"title":"Kluane","points":102}]}';
const fixtures = new Map([
  [origin + "/", [200, "text/html", [
    '<!doctype html><meta charset="utf-8"><title>Kluane</title><link rel="icon" href="data:,">',
    '<style>html,body{background:rgb(24,92,146);margin:0;min-height:100vh}</style>',
    '<img src="/mountain.svg?private=hidden"><svg width="20" height="12"></svg>',
    '<script>fetch("/missing?token=hidden").then(r=>document.body.dataset.loaded=r.status)</script>',
  ].join("")]],
  [origin + "/sample.json", [200, "application/json", json]],
  [origin + "/mountain.svg?private=hidden", [200, "image/svg+xml",
    '<svg xmlns="http://www.w3.org/2000/svg" width="72" height="56"><rect width="72" height="56" fill="green"/></svg>']],
  [origin + "/missing?token=hidden", [404, "text/plain", "missing"]],
]);

async function open(page, url, condition) {
  const nav = await page.send("Page.navigate", { url });
  assert.equal(nav.errorText, undefined);
  const ready = "location.href===" + JSON.stringify(url) + ' && document.readyState==="complete" && ' + condition;
  for (let i = 0; i < 80; i++) {
    await sleep(100);
    if (await page.eval(ready)) {
      const result = await page.send("Page.createIsolatedWorld", { frameId: nav.frameId, worldName: "Yukon offline test" });
      return result.executionContextId;
    }
  }
  assert.fail("Не удалось открыть тестовую страницу " + url);
}

async function evaluate(page, contextId, source, ...args) {
  const path = join(import.meta.dirname, "../../crates/yukon-app/src/fieldkit", source, "page.js");
  const expression = "(" + readFileSync(path, "utf8") + ")(..." + JSON.stringify(args) + ")";
  const { result, exceptionDetails } = await page.send("Runtime.evaluate", { contextId, expression, returnByValue: true });
  assert.ok(!exceptionDetails, exceptionDetails?.text);
  return result.value;
}

async function privacy(app, bundle, page) {
  const pageOrigin = "chrome-extension://" + uboIdOf(bundle);
  const target = (await app.targets()).find(t => t.type === "background_page" && t.url.startsWith(pageOrigin + "/"));
  assert.ok(target, "Встроенный блокировщик не запущен");
  const background = await devtools(target);
  try {
    const beacon = "https://yukon-blocked.invalid/probe.png";
    const filter = "|" + beacon + "|$image";
    await background.eval(`self.µBlock.appendUserFilters(${JSON.stringify(filter)})`);
    const loaded = await page.eval(`new Promise(resolve => {
      const probe = new Image();
      probe.onload = () => resolve(true);
      probe.onerror = () => resolve(false);
      probe.src = ${JSON.stringify(beacon)};
      document.body.append(probe);
    })`);
    assert.equal(loaded, false);
    const source = readFileSync(join(import.meta.dirname, "../../crates/yukon-app/src/fieldkit/privacy/counts.js"), "utf8");
    const snapshot = `(async () => {
      const extensionOrigin = ${JSON.stringify(pageOrigin)};
      if (location.origin !== extensionOrigin) return null;
      const tabs = (await chrome.tabs.query({})).filter(t => t.url === ${JSON.stringify(origin + "/")});
      if (tabs.length !== 1) return null;
      return (${source})([tabs[0].id]);
    })()`;
    let result;
    for (let i = 0; i < 50; i++) {
      result = await background.eval(snapshot);
      if (result?.thirdBlocked === 1) break;
      await sleep(100);
    }
    assert.equal(result?.tabs, 1);
    assert.equal(result.thirdBlocked, 1);
    assert.equal(result.blocked, 1);
    assert.equal(result.trackers, 0);
    assert.equal(result.ads, 0);
    assert.ok(result.total >= result.blocked && result.third >= result.thirdBlocked);
    assert.deepEqual(Object.keys(result).sort(), ["ads", "blocked", "paused", "tabs", "third", "thirdBlocked", "total", "trackers"]);
    assert.ok(Object.values(result).every(n => n === null || (Number.isSafeInteger(n) && n >= 0)));
  } finally { background.close(); }
}

async function cinema(page, context) {
  const locate = (site = origin) => evaluate(page, context, "cinema", site);
  assert.equal(await locate(), null);
  const visible = await page.eval(`(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 480;
    canvas.height = 270;
    const ctx = canvas.getContext("2d");
    const video = document.createElement("video");
    video.muted = true;
    video.playsInline = true;
    video.style.cssText = "position:fixed;left:10vw;top:15vh;width:60vw;height:50vh;z-index:10";
    document.body.append(video);
    video.srcObject = canvas.captureStream(0);
    ctx.fillStyle = "#316873";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    video.srcObject.getVideoTracks()[0].requestFrame();
    video.play().catch(() => {});
    return document.visibilityState === "visible";
  })()`);
  try {
    assert.equal(await locate("https://other.invalid"), null);
    if (!visible) {
      assert.equal(await locate(), null);
      return "скрытый плеер";
    }
    const check = async expected => {
      for (let i = 0; i < 50; i++) {
        const rect = await locate();
        if (rect?.length === 4 && rect.every((n, j) => Number.isInteger(n) && Math.abs(n - expected[j]) <= 25)) return;
        await sleep(100);
      }
      assert.fail("Положение тестового видео не совпадает с видимой частью плеера");
    };
    await check([1000, 1500, 6000, 5000]);
    await page.eval('document.querySelector("video").style.left = "70vw"');
    await check([7000, 1500, 3000, 5000]);
    return "координаты и перемещение плеера";
  } finally {
    await page.eval(`(() => {
      const video = document.querySelector("video");
      video.srcObject.getTracks().forEach(track => track.stop());
      video.remove();
    })()`);
    assert.equal(await locate(), null);
  }
}

async function inspect(page, app, bundle) {
  const calls = [];
  const failures = [];
  await page.send("Network.enable");
  await page.send("Network.emulateNetworkConditions", { offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  await page.send("Page.enable");
  page.on("Fetch.requestPaused", ({ requestId, request: { url } }) => {
    calls.push(url);
    const [responseCode, mime, body] = fixtures.get(url) ?? [404, "text/plain", "missing"];
    page.send("Fetch.fulfillRequest", {
      requestId, responseCode, responseHeaders: [{ name: "Content-Type", value: mime + "; charset=utf-8" }],
      body: Buffer.from(body).toString("base64"),
    }).catch(error => failures.push(error.message));
  });
  await page.send("Fetch.enable", { patterns: [{ urlPattern: "*", requestStage: "Request" }] });

  const first = await open(page, origin + "/", 'document.body.dataset.loaded==="404" && document.images[0].naturalWidth===72');
  const count = calls.length;
  assert.equal(await evaluate(page, first, "ambient", "https://other.invalid"), null);
  const colors = await evaluate(page, first, "ambient", origin);
  if (await page.eval('document.visibilityState === "visible"')) {
    const canvasNoiseLimit = 2;
    const [palette, playing] = colors;
    assert.equal(playing, false);
    assert.equal(palette.length, 3);
    for (const color of palette) {
      assert.ok(Number.isInteger(color) && color >= 0 && color <= 0xffffff);
      for (const shift of [16, 8, 0]) {
        const channel = (color >>> shift) & 255;
        const expected = (0x185c92 >>> shift) & 255;
        assert.ok(Math.abs(channel - expected) <= canvasNoiseLimit, "ambient channel outside YukonCore canvas noise range");
      }
    }
  } else {
    assert.equal(colors, null);
  }
  assert.equal(calls.length, count);
  const requests = await evaluate(page, first, "requests", { origin, assets: false });
  assert.ok(requests.rows.some(r => r.path === origin + "/missing" && r.status === 404 && r.kind === "fetch"));
  assert.ok(!JSON.stringify(requests).includes("hidden"));
  const assets = await evaluate(page, first, "requests", { origin, assets: true, preview: 0 });
  assert.ok(assets.rows.some(r => r.kind === "svg" && r.name === "SVG 1"));
  assert.ok(assets.rows.some(r => r.path === origin + "/mountain.svg" && r.viewable));
  assert.ok(!JSON.stringify(assets.rows).includes("hidden"));
  assert.equal(assets.picture.w, 72);
  assert.equal(assets.picture.h, 56);
  assert.equal(await evaluate(page, first, "requests", { origin: "https://other.invalid", assets: false }), null);
  assert.equal(calls.length, count);

  await privacy(app, bundle, page);
  assert.equal(calls.length, count);
  const player = await cinema(page, first);
  assert.equal(calls.length, count);
  const second = await open(page, origin + "/sample.json", '!!document.querySelector("pre")');
  assert.equal(await evaluate(page, second, "json", origin + "/sample.json", 524288), json);
  assert.equal(await evaluate(page, second, "json", origin + "/sample.json", 12), false);
  assert.equal(await evaluate(page, second, "json", origin + "/", 524288), null);
  assert.deepEqual(failures, []);
  return player;
}

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const root = mkdtempSync(join(homedir(), ".yu-tools-"));
  const opts = options(root, "clean");
  const file = join(root, "sample.html");
  writeFileSync(file, "<!doctype html><title>Kluane</title><p>Yukon</p>");
  const url = pathToFileURL(file).href;
  const app = await launch(bundle, { ...opts, urls: [url], onboarded: true });
  let player;
  await withCleanup(async () => {
    assertEngine(await engineCommandLine(app), opts.data);
    const page = await app.page(url, { timeout: 20000 });
    try {
      await uboReady(app.port, { seconds: 35 });
      player = await inspect(page, app, bundle);
    }
    finally { page.close(); }
  }, async () => {
    const exit = await app.quit();
    assert.equal(exit.how, "quit");
    assert.ok(app.exited && !existsSync(join(opts.data, "Chromium", "SingletonLock")));
    rmSync(root, { recursive: true });
  });
  console.log(`В изолированном Chromium проверены ${player}, подсветка, JSON, HTTP 404, SVG, миниатюры, смена документа, скрытие параметров и блокировка стороннего запроса через uBlock.`);
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv[2] === "--run") await run();
  else console.log("Для запуска с временным профилем используйте --run.");
}
