import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";

export function linkCenter(buffer, w, h) {
  assert.equal(buffer.toString("ascii", 0, 2), "BM");
  const width = buffer.readInt32LE(18), height = buffer.readInt32LE(22);
  const depth = buffer.readUInt16LE(28) / 8;
  const stride = (width * depth + 3) & ~3;
  const offset = buffer.readUInt32LE(10);
  const scale = width / w;
  assert.ok([3, 4].includes(depth) && offset >= 54 && offset + Math.abs(height) * stride <= buffer.length);
  assert.ok([1, 2].includes(scale) && Math.abs(height) === h * scale, JSON.stringify({ width, height, w, h, scale }));
  let left = width, right = -1, top = Math.abs(height), bottom = -1, pixels = 0;
  for (let y = 0; y < Math.abs(height); y++) {
    let i = offset + (height > 0 ? height - y - 1 : y) * stride;
    for (let x = 0; x < width; x++, i += depth) {
      if (buffer[i + 2] < 200 || buffer[i + 1] > 80 || buffer[i] < 200) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
      pixels++;
    }
  }
  assert.ok(Math.abs((right - left + 1) / scale - 104) < 1.5 && Math.abs((bottom - top + 1) / scale - 30) < 1.5,
    JSON.stringify({ left, right, top, bottom, pixels, width, height }));
  assert.ok(pixels >= 103 * 29 * scale * scale);
  return {
    x: Math.round((left + right + 1) / scale / 2), y: Math.round((top + bottom + 1) / scale / 2),
    bottom: h - (bottom + 1) / scale,
  };
}

function locate(app, data, width, height) {
  const windows = app.windows();
  assert.equal(windows.length, 1);
  const [id] = windows;
  assert.ok(Number.isSafeInteger(id) && id > 0);
  const png = join(data, "edge.png"), bmp = join(data, "edge.bmp");
  execFileSync("/usr/sbin/screencapture", ["-x", "-o", "-l" + id, png], { timeout: 8000 });
  execFileSync("/usr/bin/sips", ["-s", "format", "bmp", png, "--out", bmp], { timeout: 8000 });
  return linkCenter(readFileSync(bmp), width, height);
}

async function waitForLink(app, data, width, height) {
  for (let attempt = 1; ; attempt++) {
    await sleep(400);
    try {
      return locate(app, data, width, height);
    } catch (error) {
      if (attempt >= 4 || error.code !== "ERR_ASSERTION") throw error;
    }
  }
}

async function exercise(app, ctl, page, data) {
  const rows = [];
  await until(() => page.eval("window.hits?.length === 0"), "test link");
  for (const browserTheme of ["lagoon", "carbon", "canoe"]) for (const appearance of ["light", "dark"]) {
    await ctl.must("settings.set", { values: { browserTheme, appearance } });
    await sleep(700);
    const settings = await ctl.must("settings.get", { keys: ["browserTheme", "appearance"] });
    assert.equal(settings.browserTheme, browserTheme);
    assert.equal(settings.appearance, appearance);
    for (const [width, height] of [[1360, 852], [724, 852]]) {
      await ctl.must("windows.setFrame", { window: "w1", frame: [10, 32, width, height] });
      const { x, y, bottom } = await waitForLink(app, data, width, height);
      const before = await page.eval("hits.length");
      assert.equal(before, rows.length);
      await ctl.must("input", { window: "w1", actions: [{ type: "click", x, y, native: true }] });
      const hit = await until(() => page.eval("hits[" + before + "]"), "bottom edge " + browserTheme + " " + width, 4000);
      assert.ok(Math.abs(hit[0]) <= 1.5 && Math.abs(hit[1]) <= 1.5 && hit[2] === 0 && hit[3], JSON.stringify(hit));
      rows.push({ browserTheme, appearance, width, height, x, y, bottom, dx: hit[0], dy: hit[1] });
    }
  }
  assert.equal(rows.length, 12);
  assert.equal(await page.eval("hits.length"), rows.length);
  return rows;
}

const html = `<!doctype html><title>Yukon</title>
<style>html{background:white}a{position:fixed;bottom:0;left:calc(50% - 52px);width:104px;height:30px;background:#f0f}</style>
<a aria-label="Нижняя ссылка" href="#ok"></a><script>
window.hits=[];
const edge=document.querySelector("a");
edge.onclick=e=>{
  e.preventDefault();
  const r=edge.getBoundingClientRect();
  hits.push([e.clientX-r.left-r.width/2,e.clientY-r.top-r.height/2,innerHeight-r.bottom,e.isTrusted]);
};
</script>`;

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const path = "/" + randomUUID();
  let host, app, ctl, page;
  const server = createServer((req, res) => {
    if (req.headers.host !== host || req.url !== path || req.method !== "GET") return res.writeHead(404).end();
    res.writeHead(200, { "Cache-Control": "no-store", "Content-Type": "text/html; charset=utf-8" }).end(html);
  });
  const data = mkdtempSync(join(homedir(), ".yu-edges-"));
  return withCleanup(async () => {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    host = "127.0.0.1:" + server.address().port;
    const url = "http://" + host + path;
    writeGpuiAccess(data);
    app = await launch(bundle, {
      data, env: { HOME: data, CFFIXED_USER_HOME: data, YUKON_TEST_INPUT: "1", YUKON_TEST_RENDER_HIDDEN: "1" },
      test: { keychain: "file" }, instance: { syncFolder: join(data, "Sync") }, onboarded: true,
      files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
      args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
      session: session({
        tabs: [{ id: "seed", url }], windows: [{ id: "w1", frame: [10, 30, 1360, 852] }],
        settings: { restoreSession: true, cliControl: true, language: "ru", warnBeforeQuitting: false, searchSuggestions: false },
      }),
    });
    ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 15000 });
    page = await app.page(t => t.url === url, { timeout: 30000 });
    return exercise(app, ctl, page, data);
  }, async () => {
    page?.close();
    ctl?.close();
    server.close();
    server.closeAllConnections();
    try {
      if (app) assert.equal((await app.quit()).how, "quit");
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  assert.deepEqual(process.argv.slice(2), ["--run"], "node scripts/verification/edges.mjs --run");
  console.log(JSON.stringify(await run(), null, 2));
}
