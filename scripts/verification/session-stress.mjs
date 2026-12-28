import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { engineCommandLine, signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { assertEngine } from "./passwords.mjs";
import { buildPath } from "./scenario.mjs";

const draft = "Юкон · Черновик 13773";

export function launchOptions(data, origin, first) {
  const opts = {
    data, test: { keychain: "file" }, instance: { syncFolder: join(data, "Sync"), cliHome: join(data, "CLI") },
    env: { HOME: data, CFFIXED_USER_HOME: data, YUKON_TEST_INPUT: "1", YUKON_TEST_RENDER_HIDDEN: "1", YUKON_FRAME_TAP: "" },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain", "--disable-quic", "--mute-audio",
      "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--proxy-server=http://127.0.0.1:1"],
  };
  if (first) {
    opts.onboarded = true;
    opts.files = { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } };
    opts.session = session({
      tabs: [{ id: "draft", url: origin + "/1" }],
      settings: { cliControl: true, restoreSession: true, warnBeforeQuitting: false, warnBeforeClosingWindow: false,
        searchSuggestions: false, language: "ru", memorySaver: true, memorySaverMode: "maximum" },
    });
  }
  return opts;
}

export function checkStop(app, root) {
  assert.equal(app.binary, join(root, "Yukon.app/Contents/MacOS/yukon"));
  assert.equal(app.data, join(root, "d"));
  assert.ok(Number.isSafeInteger(app.pid) && app.pid > 1 && app.pid !== process.pid);
  assert.equal(app.stillOwned(), true);
}

export function checkLoad(origin, n, tabs, targets) {
  assert.equal(new Set(tabs.map(t => t.id)).size, n);
  const urls = Array.from({ length: n }, (_, i) => origin + "/" + (i + 1)).sort();
  assert.deepEqual(tabs.map(t => t.url).sort(), urls);
  const live = targets.filter(t => t.type === "page" && t.url.startsWith(origin + "/"));
  assert.deepEqual(live.map(t => t.url).sort(), urls);
}

export function checkRestore(expected, actual) {
  assert.equal(expected.length, 2);
  assert.notEqual(expected[0].id, expected[1].id);
  for (const row of expected) assert.ok(row.tabs.some(t => t.id === row.active));
  const ids = expected.flatMap(row => row.tabs.map(t => t.id));
  assert.equal(new Set(ids).size, ids.length);
  assert.deepEqual(actual, expected);
}

function localPages() {
  const movie = execFileSync("ffmpeg", ["-v", "error", "-nostdin", "-f", "lavfi", "-i", "testsrc2=size=80x60:rate=10",
    "-f", "lavfi", "-i", "anullsrc=channel_layout=mono:sample_rate=48000", "-t", "8", "-c:v", "libvpx", "-threads", "1",
    "-c:a", "libopus", "-f", "webm", "pipe:1"], { timeout: 15000 }).toString("base64");
  const server = createServer((req, res) => {
    if (req.headers.host !== "127.0.0.1:" + server.address().port || req.method !== "GET" || !/^\/[1-9]\d{0,2}$/.test(req.url)) {
      return res.writeHead(404).end();
    }
    res.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store" });
    const video = req.url === "/2" ? '<video playsinline loop src="data:video/webm;base64,' + movie + '"></video>' : "";
    res.end('<!doctype html><title>Yukon ' + req.url + '</title><textarea></textarea>' + video);
  });
  const sockets = new Set();
  server.on("upgrade", (req, socket) => {
    const key = req.headers["sec-websocket-key"];
    const expected = "http://127.0.0.1:" + server.address().port;
    if (req.url !== "/live" || req.headers.origin !== expected || typeof key !== "string") return socket.destroy();
    sockets.add(socket);
    const accept = createHash("sha1").update(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64");
    socket.write("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " + accept + "\r\n\r\n");
    const heartbeat = Buffer.from([0x81, 1, 49]);
    const tick = setInterval(() => socket.write(heartbeat), 150);
    socket.on("error", () => socket.destroy());
    socket.on("close", () => { clearInterval(tick); sockets.delete(socket); });
  });
  return { server, sockets };
}

async function at(app, url, inspect) {
  const page = await app.page(t => t.url === url, { timeout: 20000 });
  try {
    await until(() => page.eval("document.readyState === 'complete' && !!document.querySelector('textarea')"), url);
    return await inspect?.(page);
  } finally { page.close(); }
}

async function windows(ctl) {
  const rows = await ctl.must("windows");
  const result = [];
  for (const row of rows.filter(w => w.kind === "normal")) {
    const active = (await ctl.must("windows.get", { window: row.id })).activeTab;
    result.push({ id: row.id, active, tabs: row.tabs.map(({ id, url }) => ({ id, url })) });
  }
  return result.sort((a, b) => a.id.localeCompare(b.id));
}

async function checkDraft(app, origin) {
  await at(app, origin + "/1", async page => {
    assert.equal(await page.eval("document.querySelector('textarea').value"), draft);
  });
}

async function checkBackground(app, origin) {
  await checkDraft(app, origin);
  return at(app, origin + "/2", async page => {
    const mark = async () => {
      const state = await page.eval(`({
        time: v.currentTime, paused: v.paused, hidden: document.hidden, error: v.error?.message,
        interruptions: window.interruptions, messages: window.messages, open: ws.readyState === 1
      })`);
      assert.ok(state.hidden && !state.error && state.open && !state.paused && state.interruptions === 0, JSON.stringify(state));
      return state;
    };
    await until(() => page.eval("document.hidden"), "video went into the background");
    const start = await mark();
    const end = await until(async () => {
      const next = await mark();
      return next.messages > start.messages && Math.abs(next.time - start.time) >= 0.2 && next;
    }, "background playback and live connection", 6000, 100);
    return end.time;
  });
}

async function testLoad(app, ctl, origin, counts) {
  await at(app, origin + "/1", async page => {
    await page.eval("document.querySelector('textarea').focus()");
    await page.send("Input.insertText", { text: draft });
  });
  await ctl.must("new_tab", { url: origin + "/2" });
  await at(app, origin + "/2", async page => {
    await page.eval(`window.messages = 0;
      window.ws = new WebSocket("ws://" + location.host + "/live");
      ws.onmessage = () => window.messages++;
      window.interruptions = 0;
      document.addEventListener("freeze", () => window.interruptions++);
      window.v = document.querySelector("video");
      v.addEventListener("pause", () => window.interruptions++);
      v.play()`, { userGesture: true });
    await until(() => page.eval("v.currentTime > 0.25 && window.messages > 0"), "front video started");
  });
  const media = () => checkBackground(app, origin);
  let n = 2;
  for (const target of counts) {
    while (n < target) {
      const url = origin + "/" + ++n;
      await ctl.must("new_tab", { url });
      await at(app, url);
    }
    const tabs = await ctl.must("tabs.list");
    checkLoad(origin, target, tabs, await app.targets());
    assert.equal((await ctl.must("windows.get", { window: "w1" })).activeTab, tabs.find(t => t.url === origin + "/" + target).id);
    console.log(JSON.stringify({ tabs: target, draft: true, backgroundTime: await media() }));
  }
  const tabs = await ctl.must("tabs.list");
  await ctl.must("activate_tab", { tab: "draft" });
  const idle = tabs.filter(t => ![origin + "/1", origin + "/2"].includes(t.url));
  const op = async (name, list) => {
    const reply = await ctl.must("apply", { ops: [{ op: name, tabs: list.map(t => t.id) }] }, 30000);
    return reply.results[0].outcomes;
  };
  await until(async () => (await ctl.must("windows.get", { window: "w1" })).activeTab === "draft", "return to the draft");
  await media();
  const [one] = idle;
  const previous = await at(app, one.url, page => page.eval("performance.timeOrigin"));
  const results = await op("tab.sleep", idle);
  assert.deepEqual(Object.keys(results).sort(), idle.map(t => t.id).sort());
  assert.deepEqual(idle.filter(t => results[t.id] !== "asleep").map(t => [t.url, results[t.id]]), []);
  const asleep = (await ctl.must("tabs.list")).filter(t => t.page === "asleep");
  assert.deepEqual(asleep.map(t => t.id), idle.map(t => t.id));
  const afterSleep = await media();
  assert.equal((await op("tab.wake", [one]))[one.id], "loading");
  await until(async () => (await ctl.must("tabs.get", { tab: one.id })).page === "loaded", "wake tab");
  const current = await at(app, one.url, page => page.eval("performance.timeOrigin"));
  assert.ok(current > previous, "sleep should release the old document");
  console.log(JSON.stringify({ asleep: idle.length, reloaded: one.url, draft: true, afterSleep, afterWake: await media() }));
}

async function exercise(app, ctl, origin, counts, data) {
  await testLoad(app, ctl, origin, counts);
  const second = await ctl.must("windows.create", { url: origin + "/101" });
  await at(app, origin + "/101");
  await ctl.must("windows.setFrame", { window: second.id, frame: [20, 40, 724, 716] });
  const expected = await windows(ctl);
  assert.equal(expected.length, 2);
  assert.equal(expected.find(w => w.id === "w1").tabs.length, counts.at(-1));
  assert.equal(expected.find(w => w.id === "w1").active, "draft");
  assert.deepEqual(expected.find(w => w.id === second.id).tabs.map(t => t.url), [origin + "/101"]);
  await until(() => {
    const saved = JSON.parse(readFileSync(join(data, "session.json"), "utf8"));
    return saved.windows.length === 2 && saved.tabs.length === counts.at(-1) + 1 && expected.every(row => {
      const window = saved.windows.find(w => w.id === row.id);
      return window?.activeTabIds.default === row.active && window.tabIds.length === row.tabs.length &&
        row.tabs.every((tab, i) => window.tabIds[i] === tab.id && saved.tabs.some(t => t.id === tab.id && t.url === tab.url));
    });
  }, "persisted window and tab lists", 20000, 100);
  return expected;
}

async function rendererCrash(app, ctl, root, origin, restored) {
  const pageUrl = origin + "/101";
  const tab = restored.flatMap(w => w.tabs).find(t => t.url === pageUrl);
  const before = await at(app, origin + "/1", page => page.eval("performance.timeOrigin"));
  const old = await at(app, pageUrl, async page => {
    const started = await page.eval("performance.timeOrigin");
    let crashed = false;
    page.on("Inspector.targetCrashed", () => { crashed = true; });
    await page.send("Inspector.enable");
    checkStop(app, root);
    await page.send("Page.crash", {}, { timeout: 3000 }).catch(error => {
      if (!crashed && !/crashed|closed|cdp timeout/.test(error.message)) throw error;
    });
    await until(() => crashed, "renderer crash notification", 5000);
    return started;
  });
  assert.ok(app.stillOwned());
  await ctl.must("tabs.reload", { tab: tab.id });
  await until(async () => !(await ctl.must("tabs.get", { tab: tab.id })).loading, "reloaded page");
  const current = await at(app, pageUrl, page => page.eval("performance.timeOrigin"));
  assert.ok(current > old);
  assert.equal(await at(app, origin + "/1", page => page.eval("performance.timeOrigin")), before);
  checkRestore(restored, await windows(ctl));
  console.log(JSON.stringify({ rendererCrash: true, reloaded: true, otherWindowUnaffected: true }));
}

async function run(counts) {
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  assert.equal(signatureProblem(signatureOf(source)), null);
  const { server, sockets } = localPages();
  const root = mkdtempSync(join(realpathSync(homedir()), ".yu-st-"));
  const data = join(root, "d");
  const bundle = join(root, "Yukon.app");
  let app, ctl;
  await withCleanup(async () => {
    assert.equal(statSync(root).mode & 0o777, 0o700);
    cloneTree(source, bundle);
    assert.equal(signatureProblem(signatureOf(bundle)), null);
    const build = execFileSync("plutil", ["-extract", "CFBundleVersion", "raw", "-o", "-", join(bundle, "Contents/Info.plist")], { encoding: "utf8" }).trim();
    console.log(JSON.stringify({ build, counts }));
    mkdirSync(data, { mode: 0o700 });
    writeGpuiAccess(data);
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const origin = "http://127.0.0.1:" + server.address().port;
    const start = async first => {
      app = await launch(bundle, launchOptions(data, origin, first));
      const command = await engineCommandLine(app);
      assertEngine(command, data);
      assert.match(command, /(?:^|\s)--mute-audio(?:\s|$)/);
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
    };
    await start(true);
    const expected = await exercise(app, ctl, origin, counts, data);
    ctl.close();
    ctl = null;
    checkStop(app, root);
    app.kill();
    await until(() => app.exited, "test browser exit");
    await start(false);
    const actual = await windows(ctl);
    checkRestore(expected, actual);
    for (const row of actual) await at(app, row.tabs.find(t => t.id === row.active).url);
    console.log(JSON.stringify({ afterCrash: actual.map(w => w.tabs.length), order: true, active: true }));
    await rendererCrash(app, ctl, root, origin, actual);
  }, async () => {
    server.close();
    server.closeAllConnections();
    for (const socket of sockets) socket.destroy();
    ctl?.close();
    const stopped = !app || app.exited || (await app.quit()).how === "quit";
    if (!app || app.exited) {
      const forgotten = !existsSync(bundle) || forgetAppsChecked([bundle]).ok;
      rmSync(root, { recursive: true, force: true });
      assert.ok(forgotten);
    }
    assert.ok(stopped && !existsSync(root));
  });
  console.log(JSON.stringify({ complete: true, removed: true }));
}

if (process.argv[1] === import.meta.filename) {
  const flags = process.argv.slice(2);
  assert.ok(flags.length === 1 && ["--run", "--quick"].includes(flags[0]));
  await run(flags[0] === "--run" ? [3, 30, 100] : [3]);
}
