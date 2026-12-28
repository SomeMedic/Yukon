import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomBytes, randomUUID } from "node:crypto";
import { createSocket } from "node:dgram";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { isolatedOptions } from "./extension-traffic.mjs";
import { buildPath } from "./scenario.mjs";

const name = "Клуэйн · 2026";
const frame = [20, 40, 1360, 852];
const origin = state => "http://" + state.host;
const root = state => origin(state) + state.path;

export function dailyOptions(data, state) {
  const opts = isolatedOptions(data, state);
  opts.instance.downloadsDir = join(data, "Downloads");
  opts.instance.cliHome = join(data, "CLI");
  opts.args.push("--disable-background-networking");
  opts.env.YUKON_TEST_RENDER_HIDDEN = "1";
  opts.session = session({
    profiles: ["Test"], windows: [{ id: "w1", frame }],
    tabs: [{ id: "one", url: root(state), title: "Yukon" }],
    settings: { ...opts.session.settings, searchSuggestions: false, browserTheme: "carbon" },
  });
  return opts;
}

export function mediaRange(header, length) {
  const match = /^bytes=(\d*)-(\d*)$/.exec(header);
  if (!match || !length) return null;
  const start = match[1] ? Number(match[1]) : Math.max(0, length - Number(match[2]));
  const end = match[1] && match[2] ? Math.min(Number(match[2]), length - 1) : length - 1;
  return start <= end ? [start, end] : null;
}

async function submit(state, route, req, res) {
  if (req.headers.origin !== origin(state)) return res.writeHead(403).end();
  const size = Number(req.headers["content-length"]);
  if (!Number.isSafeInteger(size) || size < 1 || size > 2_000_000) return res.writeHead(413).end();
  const chunks = [];
  for await (const chunk of req) chunks.push(chunk);
  const body = Buffer.concat(chunks);
  const type = req.headers["content-type"] ?? "";
  if (route === "movie" && type === "video/webm" && body.subarray(0, 4).toString("hex") === "1a45dfa3") {
    state.movie = body;
    return res.writeHead(201).end();
  }
  if (route === "upload" && type.startsWith("multipart/form-data;")) {
    const form = await new Request(root(state), { headers: { "Content-Type": type }, method: "POST", body }).formData();
    const file = form.get("file");
    if (form.get("name") === name && file instanceof File && file.name === "test.txt") {
      const bytes = Buffer.from(await file.arrayBuffer());
      if (bytes.equals(state.bytes)) {
        state.received = bytes;
        return res.writeHead(201).end(state.token);
      }
    }
  }
  res.writeHead(400).end();
}

export function fixture() {
  const state = { path: "/" + randomUUID() + "/", token: randomUUID(), bytes: randomBytes(32768), ranges: 0 };
  const dir = join(import.meta.dirname, "fixtures/daily-web");
  const files = new Map(["index.html", "app.js", "worker.js"].map(f => [f, readFileSync(join(dir, f))]));
  const server = createServer((req, res) => {
    res.setHeader("Cache-Control", "no-store");
    res.setHeader("Content-Security-Policy", "default-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'none'; form-action 'self'");
    res.setHeader("Permissions-Policy", "camera=(), microphone=(), geolocation=(), display-capture=()");
    if (req.headers.host !== state.host || !req.url.startsWith(state.path)) return res.writeHead(404).end();
    const route = req.url.slice(state.path.length) || "index.html";
    if (req.method === "POST" && ["upload", "movie"].includes(route)) {
      submit(state, route, req, res).catch(() => res.writeHead(400).end());
      return;
    }
    if (req.method !== "GET") return res.writeHead(405).end();
    if (files.has(route)) {
      const type = route === "index.html" ? "text/html" : "text/javascript";
      return res.writeHead(200, { "Content-Type": type + "; charset=utf-8" }).end(files.get(route));
    }
    if (route === "download" && state.received) {
      return res.writeHead(200, { "Content-Disposition": 'attachment; filename="return.txt"',
        "Content-Type": "application/octet-stream", "Content-Length": state.received.length }).end(state.received);
    }
    if (route === "movie" && state.movie) {
      const { movie } = state;
      const headers = { "Content-Type": "video/webm", "Accept-Ranges": "bytes" };
      const range = req.headers.range;
      if (!range) return res.writeHead(200, { ...headers, "Content-Length": movie.length }).end(movie);
      const span = mediaRange(range, movie.length);
      if (!span) return res.writeHead(416, { "Content-Range": "bytes */" + movie.length }).end();
      const [a, b] = span;
      state.ranges++;
      return res.writeHead(206, { ...headers, "Content-Range": "bytes " + a + "-" + b + "/" + movie.length,
        "Content-Length": b - a + 1 }).end(movie.subarray(a, b + 1));
    }
    res.writeHead(404).end();
  });
  server.on("connect", (_, socket) => socket.destroy());
  server.once("listening", () => { state.host = "127.0.0.1:" + server.address().port; });
  return { server, state };
}

async function transfer(page, ctl, opts, state) {
  const dir = opts.instance.downloadsDir;
  const settings = await ctl.must("downloads.settings", {});
  assert.equal(settings.folder, dir);
  assert.equal(settings.askWhereToSave, false);
  assert.equal(realpathSync(dir), dir);
  const file = join(opts.data, "test.txt");
  writeFileSync(file, state.bytes, { flag: "wx", mode: 0o600 });
  const doc = await page.send("DOM.getDocument");
  const { nodeId } = await page.send("DOM.querySelector", { nodeId: doc.root.nodeId, selector: "input[type=file]" });
  await page.send("DOM.setFileInputFiles", { nodeId, files: [file] });
  await page.eval("nameField.focus()");
  await page.send("Input.insertText", { text: name });
  assert.deepEqual(await page.eval("submitForm()", { userGesture: true }), [name, state.token, state.token]);
  assert.ok(state.bytes.equals(state.received));
  await page.eval("document.querySelector('a').click()", { userGesture: true });
  const item = await until(async () => {
    const { items } = await ctl.must("downloads.list", {});
    return items.find(row => row.url === root(state) + "download" && row.state === "finished");
  }, "received file");
  assert.equal(item.path, join(dir, "return.txt"));
  assert.equal(realpathSync(item.path), item.path);
  assert.ok(readFileSync(item.path).equals(state.bytes));
  console.log("upload/download", state.bytes.length);
}

async function layout(page, ctl) {
  const scale = await page.eval("devicePixelRatio");
  const widths = [];
  for (const size of [frame, [20, 40, 724, 752], frame]) {
    await ctl.must("windows.setFrame", { window: "w1", frame: size });
    let width;
    for (const zoom of [1, 0.75, 1.25, 1.5, 1]) {
      await ctl.must("sites.setZoom", { host: "127.0.0.1", zoom });
      const row = await until(async () => {
        const info = await page.eval(`(() => {
          const box = document.querySelector("button").getBoundingClientRect();
          return { scale: devicePixelRatio, width: innerWidth, height: innerHeight,
            overflow: document.documentElement.scrollWidth > innerWidth,
            hit: document.elementFromPoint(box.x + box.width/2, box.y + box.height/2)?.tagName };
        })()`);
        if (Math.abs(info.scale / scale - zoom) > 0.02) return false;
        const logical = info.width * zoom;
        if (logical < size[2] - 180 || logical > size[2] + 1) return false;
        return !width || Math.abs(logical - width) <= 2 ? info : false;
      }, "zoom " + zoom + " at " + size[2]);
      width ??= row.width;
      assert.equal(row.overflow, false);
      assert.equal(row.hit, "BUTTON");
      assert.equal(await page.eval("nameField.value"), name);
      console.log("layout", size[2], zoom, row.width, row.height, row.scale);
    }
    widths.push(width);
  }
  assert.ok(widths[0] > widths[1]);
  assert.equal(widths[0], widths[2]);
}

export function bindingReply(request, { address, port }) {
  if (address !== "127.0.0.1" || request.length < 20 || request.readUInt16BE(0) !== 1 ||
    request.readUInt16BE(2) !== request.length - 20 || request.readUInt32BE(4) !== 0x2112a442) return;
  const response = Buffer.alloc(32);
  response.writeUInt16BE(0x0101, 0);
  response.writeUInt16BE(12, 2);
  request.copy(response, 4, 4, 20);
  response.writeUInt16BE(0x0020, 20);
  response.writeUInt16BE(8, 22);
  response.writeUInt16BE(1, 24);
  response.writeUInt16BE(port ^ 0x2112, 26);
  response.writeUInt32BE(0x7f000001 ^ 0x2112a442, 28);
  return response;
}

async function localCall(page) {
  const socket = createSocket("udp4");
  let bindings = 0;
  socket.on("message", (msg, peer) => {
    const reply = bindingReply(msg, peer);
    if (!reply) return;
    bindings++;
    socket.send(reply, peer.port, peer.address);
  });
  socket.bind(0, "127.0.0.1");
  await once(socket, "listening");
  try {
    const result = await page.eval("callPeer(" + socket.address().port + ")", { userGesture: true, timeout: 24000 });
    assert.ok(bindings > 0);
    return result;
  } finally {
    console.log("STUN", bindings);
    socket.close();
  }
}

async function media(page, state) {
  const movie = await page.eval("streamMovie()", { userGesture: true, timeout: 20000 });
  console.log({ movie, ranges: state.ranges });
  assert.equal(movie.size, state.movie.length);
  assert.ok(state.ranges && movie.decoded > 5 && movie.time > 1);
  assert.deepEqual([movie.width, movie.height], [320, 180]);
  const result = await localCall(page);
  console.log({ call: result });
  assert.equal(result.connected, "connected");
  assert.ok(result.playing && result.width === 320 && result.packets.audio > 1 && result.packets.video > 1);
}

async function printPreview(page) {
  await page.send("Emulation.setEmulatedMedia", { media: "print" });
  assert.equal(await page.eval("getComputedStyle(form).display"), "none");
  const result = await page.send("Page.printToPDF", { printBackground: true });
  const pdf = Buffer.from(result.data, "base64");
  assert.ok(pdf.length > 1000 && pdf.toString("ascii", 0, 5) === "%PDF-" && pdf.subarray(-32).includes("%%EOF"));
  await page.send("Emulation.setEmulatedMedia", { media: "screen" });
  assert.equal(await page.eval("getComputedStyle(form).display"), "grid");
  console.log("print", pdf.length);
}

async function verify(bundle, opts, state, first) {
  const app = await launch(bundle, opts);
  state.process = app;
  let ctl, page;
  await withCleanup(async () => {
    ctl = await GpuiControl.open(opts.data, { alive: () => !app.exited, timeoutMs: 20000 });
    page = await app.page(t => t.url === root(state), { timeout: 20000 });
    await until(() => page.eval("document.readyState === 'complete' && typeof submitForm === 'function'"), "test page");
    if (!first) {
      assert.deepEqual(await page.eval("restore()"), [name, state.token, state.token]);
      console.log("restored localStorage, IndexedDB and service worker cache");
      return;
    }
    await transfer(page, ctl, opts, state);
    await layout(page, ctl);
    await printPreview(page);
    await media(page, state);
    const result = await page.eval("protectedMedia()");
    console.log("Widevine capability (no license or playback)", result);
  }, async () => {
    page?.close();
    ctl?.close();
    assert.equal((await app.quit()).how, "quit");
  });
}

async function run() {
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  const scratch = mkdtempSync(join(realpathSync(homedir()), ".yu-web-"));
  const bundle = join(scratch, "Yukon.app");
  const data = join(scratch, "d");
  const { server, state } = fixture();
  await withCleanup(async () => {
    assert.equal(statSync(scratch).mode & 0o777, 0o700);
    execFileSync("/bin/cp", ["-cR", source, bundle]);
    mkdirSync(data, { mode: 0o700 });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const opts = dailyOptions(data, state);
    mkdirSync(opts.instance.downloadsDir, { mode: 0o700 });
    writeGpuiAccess(data);
    await verify(bundle, opts, state, true);
    delete opts.session;
    await verify(bundle, opts, state, false);
  }, async () => {
    server.close();
    server.closeAllConnections();
    assert.ok(!state.process || state.process.exited, "Yukon is still running in " + scratch);
    const forgotten = state.process && forgetAppsChecked([bundle]);
    rmSync(scratch, { recursive: true, force: true });
    if (forgotten) assert.ok(forgotten.ok, JSON.stringify(forgotten.failures));
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || process.argv[2] !== "--run") {
    console.error("node scripts/verification/daily-web.mjs --run");
    process.exitCode = 2;
  } else await run();
}
