import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { medianOrNull } from "../benchmarks/desktop/median.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { footprint, processProbe, usageDelta } from "../benchmarks/desktop/vitals/probes/process.mjs";
import { launch, session, sleep } from "../lib/instance.mjs";
import { forgetApps } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";

const root = resolve(import.meta.dirname, "../..");
const themes = { lagoon: ["tide", "twilight"], carbon: ["silk", "ink"], canoe: ["paddle", "nocturne"] };
const scenes = Object.entries(themes).flatMap(([browserTheme, names]) =>
  names.map((name, i) => ({ name, browserTheme, appearance: i ? "dark" : "light" })));

export function firstFrame(data) {
  assert.ok(data.length > 13 && /^GIF8[79]a$/.test(data.toString("ascii", 0, 6)));
  const table = (flags) => (flags & 128) ? 6 << (flags & 7) : 0;
  let i = 13 + table(data[10]);
  while (i < data.length) {
    const block = data[i++];
    if (block === 0x21) i++;
    else if (block === 0x2c) i += 10 + table(data[i + 8]);
    else throw new Error("Expected a GIF extension or image");
    while (i < data.length && data[i]) i += data[i] + 1;
    assert.equal(data[i++], 0, "Truncated GIF");
    if (block === 0x2c) return Buffer.concat([data.subarray(0, i), Buffer.from([0x3b])]);
  }
  throw new Error("Missing first frame");
}

export function matrix(rounds) {
  return Array.from({ length: rounds }, (_, i) => {
    const order = [...scenes.slice(i * 2), ...scenes.slice(0, i * 2)];
    return (i % 2 ? [true, false] : [false, true]).map((moving) => ({ round: i + 1, moving, order }));
  }).flat();
}

export function accelerator(text) {
  const found = [...text.matchAll(/"Device Utilization %"\s*=\s*(\d+)/g)];
  return found.length === 1 && +found[0][1] <= 100 ? +found[0][1] : null;
}

function deviceGpu() {
  try {
    return accelerator(execFileSync("/usr/sbin/ioreg", ["-r", "-c", "AGXAccelerator", "-d", "1"], {
      encoding: "utf8", timeout: 3000, maxBuffer: 8 << 20,
    }));
  } catch {
    return null;
  }
}

export function readings(start, end, gpu) {
  const { total, kinds, matched } = usageDelta(start, end);
  const stable = matched === start.length && matched === end.length;
  const samples = gpu.filter(Number.isFinite);
  const memory = footprint(end);
  return {
    stable, processes: end.length, memoryMiB: memory.totalMB, memoryMiBByKind: memory.kinds,
    cpuPctByKind: stable ? Object.fromEntries(Object.entries(kinds).map(([kind, value]) => [kind, value.cpu])) : null,
    cpuPct: stable ? total.cpu : null, wakeupsPerSecond: stable ? total.wakeups : null,
    powerMw: stable ? total.milliwatts ?? null : null,
    gpuProcessCpuPct: stable ? kinds["gpu-process"]?.cpu ?? null : null,
    deviceGpuMedianPct: medianOrNull(samples), deviceGpuSamples: samples.length,
  };
}

async function measure(probe, seconds) {
  const gpu = [];
  const first = probe();
  const start = performance.now();
  for (let n = 1; n <= seconds; n++) {
    await sleep(Math.max(0, start + 1000 * n - performance.now()));
    gpu.push(deviceGpu());
  }
  return { seconds: (performance.now() - start) / 1000, ...readings(first, probe(), gpu) };
}

export function movement(a, b) {
  assert.equal(a.length, b.length);
  let differentBytes = 0;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) differentBytes++;
  return { differentBytes, changed: differentBytes > 1000 };
}

export function decodeActivity(a, b) {
  for (const snapshot of [a, b]) {
    assert.ok([0, 1].includes(snapshot.workers));
    assert.ok(Number.isSafeInteger(snapshot.ticks) && snapshot.ticks >= 0);
    assert.ok(/^\d+$/.test(snapshot.thread));
    assert.equal(snapshot.thread === "0", snapshot.workers === 0);
    if (!snapshot.workers) assert.equal(snapshot.ticks, 0);
  }
  assert.equal(a.thread, b.thread, "The decoder changed between samples");
  const playbackTicks = b.ticks - a.ticks;
  const worker = b.workers === 1;
  assert.ok(!worker || playbackTicks > 0, "The decoder was stalled");
  return { worker, playbackTicks, changed: worker };
}

async function observe(browser, ctx) {
  if (ctx.sampler) {
    const sample = () => {
      assert.ok(browser.stillOwned(), "Lost ownership of the measured process");
      return JSON.parse(execFileSync(ctx.sampler, [String(browser.pid)], { timeout: 3000 }));
    };
    const first = sample();
    await sleep(440);
    return decodeActivity(first, sample());
  }
  const { dir } = ctx;
  const id = await measuredWindow(browser);
  const a = region(id, dir);
  await sleep(440);
  assert.equal(await measuredWindow(browser), id, "The measured window changed");
  return movement(a, region(id, dir));
}

export async function stableInterval(read) {
  const rejected = [];
  for (;;) {
    const value = await read();
    if ((value.stable && value.changed === value.moving) || rejected.length === 2) return { ...value, rejected };
    rejected.push(value);
  }
}

async function withProfile(ctx, tabs, prepare, run) {
  const { app, dir, snapshot } = ctx;
  const data = mkdtempSync(join(dir, "p-"));
  const settings = {
    restoreSession: true, cliControl: true, searchSuggestions: false,
    browserTheme: ctx.initial?.browserTheme ?? "lagoon", appearance: ctx.initial?.appearance ?? "light",
    language: "ru", newTabOpens: "page", warnBeforeQuitting: false,
  };
  writeGpuiAccess(data);
  prepare(data);
  const browser = await launch(app, {
    data, env: { HOME: data, CFFIXED_USER_HOME: data, YUKON_FRAME_TAP: "", ...ctx.render },
    test: { keychain: "file" }, instance: { syncFolder: join(data, "Sync") },
    session: session({ tabs, settings, windows: [{ frame: [20, 40, 1360, 852] }] }), onboarded: true,
    files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain"],
  });
  let ctl;
  try {
    ctl = await GpuiControl.open(data, { alive: () => !browser.exited, timeoutMs: 15000 });
    await ctl.must("windows.setFrame", { window: "w1", frame: [20, 40, 1360, 852] });
    await run({ ctl, browser, probe: () => snapshot(browser.pid, app) });
  } finally {
    ctl?.close();
    const result = await browser.quit();
    assert.equal(result.how, "quit", "Unexpected exit or forced shutdown");
    rmSync(data, { recursive: true });
  }
}

export function measuredWindow(browser) {
  return until(() => {
    assert.ok(browser.stillOwned(), "Lost ownership of the measured process");
    const windows = browser.windows();
    if (!windows.length) return false;
    assert.equal(windows.length, 1);
    const [id] = windows;
    assert.ok(Number.isSafeInteger(id) && id > 0);
    return id;
  }, "Yukon measurement window", 10000, 250);
}

function region(id, dir) {
  const path = join(dir, "scene.png"), crop = join(dir, "scene.bmp");
  execFileSync("/usr/sbin/screencapture", ["-x", "-o", "-l" + id, path], { timeout: 8000 });
  const png = readFileSync(path);
  const w = png.readUInt32BE(16), h = png.readUInt32BE(20);
  const x = Math.floor(w * 0.25), y = Math.floor(h * 0.11);
  const width = Math.floor(w * 0.7), height = Math.floor(h * 0.77);
  execFileSync("/usr/bin/sips", ["-c", String(height), String(width), "--cropOffset", String(y), String(x),
    "-s", "format", "bmp", path, "--out", crop], { timeout: 8000 });
  const data = readFileSync(crop);
  assert.ok(data.length >= height * width * 3);
  return data.subarray(data.readUInt32LE(10));
}

async function wallpapers(ctx, quick) {
  for (const { moving, round, order } of matrix(quick ? 1 : 3)) {
    await withProfile({ ...ctx, initial: order[0], render: { YUKON_TEST_RENDER_HIDDEN: "1" } }, [{ id: "home" }], (data) => {
      const folder = join(data, "Wallpapers");
      mkdirSync(folder);
      for (const { name } of scenes) {
        const gif = readFileSync(join(root, "crates/yukon-ui/assets/themes", name + ".gif"));
        writeFileSync(join(folder, name + ".media"), moving ? gif : firstFrame(gif));
      }
    }, async ({ ctl, browser, probe }) => {
      for (const { name, browserTheme, appearance } of quick ? order.slice(0, 1) : order) {
        await ctl.must("settings.set", { values: { browserTheme, appearance } });
        const warmupMs = !quick && name === order[0].name ? 12000 : 0;
        await sleep(warmupMs + 900);
        const settings = await ctl.must("settings.get", { keys: ["browserTheme", "appearance"] });
        assert.equal(settings.browserTheme, browserTheme);
        assert.equal(settings.appearance, appearance);
        const stats = await stableInterval(async () => {
          const readiness = [];
          do {
            readiness.push(await observe(browser, ctx));
          } while (readiness.length < 3 && readiness.at(-1).changed !== moving);
          assert.equal(readiness.at(-1).changed, moving, "Wallpaper not ready in " + name);
          await sleep(2500);
          const sample = await measure(probe, quick ? 2 : 8);
          const motion = await observe(browser, ctx);
          return { moving, readiness, ...sample, ...motion };
        });
        ctx.record({ name, browserTheme, appearance, round, warmupMs, ...stats });
        assert.equal(stats.changed, moving, "Unexpected motion in " + name);
        assert.equal(stats.stable, true, "Process set kept changing in " + name);
      }
    });
  }
}

export function checkIdle(row) {
  assert.equal(row.stable, true, "Process set changed during the interval");
  for (const observed of [row.before, row.after]) {
    assert.deepEqual(observed, { worker: false, playbackTicks: 0, changed: false }, "Unexpected wallpaper activity");
  }
}

const cycleCount = 3;

export function checkCycles(rows, target) {
  assert.equal(rows.length, cycleCount * 2 + 1);
  for (const [index, row] of rows.entries()) {
    checkIdle(row);
    assert.equal(row.cycle, Math.ceil(index / 2));
    assert.equal(row.afterClose, index > 0 && index % 2 === 0);
    assert.equal(row.count, index % 2 ? target : 1);
    assert.equal(row.live, row.count);
    assert.equal(row.draft, true);
    assert.ok(Number.isSafeInteger(row.processes) && row.processes > 0);
    if (row.afterClose) assert.equal(row.processes, rows[0].processes, "Extra processes after closing tabs");
    const kinds = row.memoryMiBByKind;
    for (const kind of ["browser", "renderer", "extension", "gpu-process"]) assert.ok(kinds[kind] > 0);
    const values = Object.values(kinds);
    assert.ok(values.every(value => Number.isFinite(value) && value >= 0));
    assert.ok(Number.isFinite(row.memoryMiB) && Math.abs(values.reduce((a, b) => a + b) - row.memoryMiB) < 0.01);
  }
}

async function loadTabs(ctx, quick) {
  const content = ctx.mode === "tabs-content";
  const cycles = content || ctx.mode === "tabs-cycles";
  const extra = content ? `<ol></ol><script>
    window.payload = new Uint8Array(512 * 1024).fill(23);
    const list = document.querySelector("ol");
    for (let i = 1; i <= 250; i++) {
      const item = document.createElement("li");
      item.textContent = document.title + " — " + i;
      list.appendChild(item);
    }
  </script>` : "";
  const server = createServer((req, res) => {
    const id = /^\/tab\/(\d+)$/.exec(req.url)?.[1];
    if (!id) return res.writeHead(404).end();
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.setHeader("Cache-Control", "no-store");
    res.end('<!doctype html><title>Yukon ' + id + '</title><h1>Вкладка ' + id + '</h1><input id="draft">' + extra);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const url = (n) => "http://127.0.0.1:" + server.address().port + "/tab/" + n;
  try {
    await withProfile(ctx, [{ id: "seed", url: url(1) }], () => {}, async ({ browser, ctl, probe }) => {
      const sample = async seconds => {
        if (!ctx.sampler) return measure(probe, seconds);
        const before = await observe(browser, ctx);
        const stats = await measure(probe, seconds);
        const row = { before, after: await observe(browser, ctx), ...stats };
        checkIdle(row);
        return row;
      };
      const checkDraft = async () => {
        assert.equal((await ctl.must("windows.get", { window: "w1" })).activeTab, "seed");
        const page = await browser.page(t => t.url === url(1));
        try { assert.equal(await page.eval("document.querySelector('#draft').value"), "Yukon draft"); }
        finally { page.close(); }
      };
      const checkContent = async page => {
        if (content) assert.equal(await page.eval("payload.length === 524288 && payload.at(-1) === 23 && document.querySelectorAll('li').length === 250"), true);
      };
      const seed = await browser.page((t) => t.url === url(1));
      try {
        await until(() => seed.eval("document.readyState === 'complete' && !!document.querySelector('#draft')"), "first form");
        await checkContent(seed);
        assert.equal(await seed.eval("document.querySelector('#draft').value = 'Yukon draft'"), "Yukon draft");
      } finally { seed.close(); }
      const single = async cycle => {
        await sleep(quick ? 1000 : cycle ? 15000 : 5000);
        const repeats = ctx.sampler && !quick && !cycles ? 4 : 1;
        for (let n = 0; n < repeats; n++) {
          if (n) await sleep(6000);
          const remaining = await ctl.must("tabs.list");
          assert.deepEqual(remaining.map(tab => tab.url), [url(1)]);
          const stats = await sample(quick ? 2 : 8);
          await checkDraft();
          const live = (await browser.targets()).filter(t => t.url.startsWith(url(""))).length;
          assert.equal(live, 1);
          ctx.record({ count: 1, live, draft: true, afterClose: cycle > 0, ...(cycles ? { cycle } : {}), ...stats });
        }
      };
      const run = async cycle => {
        let count = 1;
        for (const target of quick ? [3] : cycles ? [100] : [3, 30, 100]) {
          for (; count < target; count++) {
            await ctl.must("new_tab", { url: url(count + 1) });
            const page = await browser.page((t) => t.url === url(count + 1));
            try {
              await until(() => page.eval("document.readyState === 'complete' && !!document.querySelector('#draft')"), "form on tab " + (count + 1));
              await checkContent(page);
              assert.equal(await page.eval("document.title"), "Yukon " + (count + 1));
            } finally { page.close(); }
          }
          await sleep(3000);
          const tabs = await ctl.must("tabs.list");
          assert.equal(tabs.length, target);
          const addresses = new Set(tabs.map((t) => t.url));
          for (let i = 1; i <= target; i++) assert.ok(addresses.has(url(i)), "Lost tab " + i);
          const stats = await sample(quick ? 2 : 12);
          const live = (await browser.targets()).filter((t) => addresses.has(t.url)).length;
          await ctl.must("activate_tab", { tab: "seed" });
          await checkDraft();
          ctx.record({ count: target, live, draft: true, ...(cycles ? { cycle, afterClose: false } : {}), ...stats });
        }
        for (const t of await ctl.must("tabs.list")) if (t.id !== "seed") await ctl.must("close_tab", { tab: t.id });
        await single(cycle);
      };
      if (cycles) await single(0);
      for (let i = 1; i <= (cycles ? cycleCount : 1); i++) await run(i);
    });
  } finally {
    server.close();
    server.closeAllConnections();
  }
}

async function main(mode, output, flag) {
  assert.equal(process.platform, "darwin");
  assert.ok(["tabs", "tabs-idle", "tabs-cycles", "tabs-content", "wallpapers", "decoder"].includes(mode) && output && (!flag || flag === "--quick"));
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  const build = JSON.parse(readFileSync(join(source, "../Yukon-build.json"), "utf8"));
  assert.equal(createHash("sha256").update(readFileSync(join(source, "Contents/MacOS/yukon"))).digest("hex"), build.executableSha256);
  assert.ok(!existsSync(output), "Use a new report filename");
  const decoder = mode === "decoder";
  const report = { mode: decoder ? "wallpapers" : mode, quick: !!flag, build, samples: [], complete: false };
  if (decoder) report.signal = "decoder-thread";
  const save = () => writeFileSync(output, JSON.stringify(report, null, 2) + "\n", { mode: 0o600 });
  save();
  const dir = mkdtempSync(join(homedir(), ".ys-"));
  const app = join(dir, "Yukon.app");
  const acperf = join(dir, "acperf");
  try {
    cloneTree(source, app);
    execFileSync("swiftc", ["-O", join(root, "scripts/benchmarks/desktop/acperf.swift"), "-o", acperf]);
    const snapshot = processProbe({ acperf: (...args) => execFileSync(acperf, args, { encoding: "utf8", timeout: 10000 }) });
    const record = (row) => { report.samples.push(row); save(); console.log(JSON.stringify(row)); };
    const sampler = decoder || mode.startsWith("tabs-") ? join(dir, "wallpaper-sampler") : null;
    if (sampler) {
      execFileSync("clang", ["-O2", join(import.meta.dirname, "wallpaper-sampler.c"), "-o", sampler]);
    }
    await (mode.startsWith("tabs") ? loadTabs : wallpapers)({ dir, app, snapshot, record, sampler, mode }, !!flag);
    if (mode === "tabs-cycles" || mode === "tabs-content") checkCycles(report.samples, flag ? 3 : 100);
    report.complete = true;
    save();
  } finally {
    if (existsSync(app)) forgetApps([app]);
    if (!readdirSync(dir).some((p) => existsSync(join(dir, p, "YukonControl.sock")))) rmSync(dir, { recursive: true });
  }
}

if (process.argv[1] === import.meta.filename) await main(...process.argv.slice(2));
