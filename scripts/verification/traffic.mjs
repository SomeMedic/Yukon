import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdtempSync, realpathSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { BlockList, isIP } from "node:net";
import { homedir } from "node:os";
import { join } from "node:path";
import { launchedTree, processTable, survivors } from "../benchmarks/desktop/processes.mjs";
import { commandIsBinary, launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";

const loopback = new BlockList();
loopback.addSubnet("127.0.0.0", 8);
loopback.addAddress("::1", "ipv6");
const local = new BlockList();
local.addSubnet("10.0.0.0", 8);
local.addSubnet("172.16.0.0", 12);
local.addSubnet("192.168.0.0", 16);
local.addSubnet("169.254.0.0", 16);
local.addSubnet("fc00::", 7, "ipv6");
local.addSubnet("fe80::", 10, "ipv6");

function scope(endpoint, listen = false) {
  const match = /^(?:\[([^\]]+)\]|([^:]+)):(\d+)$/.exec(endpoint);
  if (!match || +match[3] > 65535) return "unknown";
  const host = match[1]?.split("%")[0] ?? match[2];
  if (["*", "0.0.0.0", "::"].includes(host)) return listen ? "wildcard" : "unknown";
  const version = isIP(host);
  if (!version) return "unknown";
  const family = version === 4 ? "ipv4" : "ipv6";
  if (loopback.check(host, family)) return "loopback";
  return local.check(host, family) ? "localNetwork" : "external";
}

const peers = () => ({ loopback: 0, localNetwork: 0, external: 0, unknown: 0 });
const counts = () => ({ tcp: peers(), udp: peers(), listen: { ...peers(), wildcard: 0 }, udpNoPeer: 0, other: 0 });

function parse(text, allowed, app) {
  const totals = counts();
  let pid, file, control = false;
  function record() {
    if (!file) return;
    const [bound, remote] = file.address?.split("->") ?? [];
    if (file.protocol === "TCP" && file.listening) {
      const category = scope(bound, true);
      totals.listen[category]++;
      if (pid === app.pid && category === "loopback" && bound.endsWith(":" + app.port)) control = true;
    } else if (file.protocol === "TCP") totals.tcp[scope(remote)]++;
    else if (file.protocol === "UDP" && bound && !remote) totals.udpNoPeer++;
    else if (file.protocol === "UDP") totals.udp[scope(remote)]++;
    else totals.other++;
  }
  for (const line of text.split("\n")) {
    if (!line) continue;
    const value = line.slice(1);
    if (line[0] === "p") {
      record();
      file = null;
      pid = Number(value);
      if (!allowed.has(pid)) return { error: "ownership" };
    } else if (!pid) return { error: "format" };
    else if (line[0] === "f") {
      record();
      file = {};
    } else if (!file) return { error: "format" };
    else if (line[0] === "P") file.protocol = value;
    else if (line[0] === "n") file.address = value;
    else if (line === "TST=LISTEN") file.listening = true;
    else if (line[0] !== "T") return { error: "format" };
  }
  record();
  return control ? totals : { error: "listener" };
}

export function snapshot(app, table = processTable, invoke = spawnSync) {
  return observeTree(app, table, invoke, true);
}

function observeTree(app, table, invoke, first) {
  if (!app.stillOwned()) return { error: "ownership" };
  const tree = launchedTree(app.pid, app.app, table());
  const pids = tree.map(row => row.pid);
  if (!tree.some(row => row.pid === app.pid && commandIsBinary(row.command, app.binary))
    || pids.some(pid => !Number.isSafeInteger(pid) || pid <= 1)) return { error: "ownership" };
  const response = invoke("/usr/sbin/lsof", ["-nP", "-a", "-p", pids.join(","), "-i", "-FpfPnT"], {
    encoding: "utf8", timeout: 3000, maxBuffer: 1 << 20,
  });
  if (response.error || response.stderr || ![0, 1].includes(response.status)) return { error: "lsof" };
  const current = table();
  const after = launchedTree(app.pid, app.app, current);
  const verified = survivors(tree, app.app, after);
  if (!app.stillOwned() || !verified.some(row => row.pid === app.pid)) return { error: "ownership" };
  if (response.status === 1) {
    const missing = pids.filter(pid => !verified.some(row => row.pid === pid));
    if (!first || !missing.length || current.some(row => missing.includes(row.pid))
      || !response.stdout || parse(response.stdout, new Set(verified.map(row => row.pid)), app).error) {
      return { error: "lsof" };
    }
    return { ...observeTree(app, table, invoke, false), reobserved: true };
  }
  const result = parse(response.stdout, new Set(verified.map(row => row.pid)), app);
  return result.error ? result : { ...result, children: verified.length - 1 };
}

export async function measure(duration, read, {
  now = () => performance.now(), pause = sleep, ready = () => true, signal,
} = {}) {
  const stats = { ...counts(), samples: 0, errors: {}, maxChildren: 0 };
  const start = now();
  for (;;) {
    signal?.throwIfAborted();
    const at = now();
    const row = read();
    if (row.reobserved) stats.reobserved = (stats.reobserved ?? 0) + 1;
    if (row.error) stats.errors[row.error] = (stats.errors[row.error] ?? 0) + 1;
    else {
      stats.samples++;
      stats.maxChildren = Math.max(stats.maxChildren, row.children);
      for (const kind of ["tcp", "udp", "listen"]) {
        for (const key of Object.keys(stats[kind])) stats[kind][key] += row[kind][key];
      }
      stats.udpNoPeer += row.udpNoPeer;
      stats.other += row.other;
    }
    if (at - start >= duration && ready()) return { ...stats, elapsedMs: Math.round(at - start) };
    if (at - start >= duration + 25000) throw new Error("fixture");
    await pause(Math.max(1, at + 1000 - now()));
  }
}

export function options(data, url) {
  return {
    data, cast: true, onboarded: true, test: { keychain: "file" },
    instance: { syncFolder: join(data, "Sync") }, args: ["--use-mock-keychain"],
    files: { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } },
    session: session({
      profiles: ["Yukon"], tabs: [{ id: "home", url, title: "Yukon" }],
      settings: { restoreSession: true, warnBeforeQuitting: false },
    }),
  };
}

export function idleDuration(args) {
  if (args[0] !== "--run") return null;
  if (args.length === 1) return 30000;
  return args.length === 2 && args[1] === "--long" ? 300000 : null;
}

async function run(signal, duration) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const binary = join(bundle, "Contents/MacOS/yukon");
  assert.equal(realpathSync(binary), binary);
  const path = "/" + randomUUID();
  let host, app, served = false;
  const server = createServer((req, res) => {
    if (req.method !== "GET" || req.url !== path || req.headers.host !== host) return res.writeHead(404).end();
    res.once("finish", () => { served = true; });
    res.writeHead(200, {
      "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
      "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'",
    }).end("<!doctype html><title>Yukon</title><body>Yukon</body>");
  });
  const data = mkdtempSync(join(homedir(), ".yu-traffic-"));
  return withCleanup(async () => {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    host = "127.0.0.1:" + server.address().port;
    app = await launch(bundle, options(data, "http://" + host + path));
    const firstSampleMs = Date.now() - app.launchedAt;
    const read = () => snapshot(app);
    const startup = await measure(5000, read, { signal, ready: () => served });
    const idle = await measure(duration, read, { signal });
    const complete = [startup, idle].every(phase => phase.maxChildren > 0 && !Object.keys(phase.errors).length);
    return { complete, firstSampleMs, startup, idle };
  }, async () => {
    server.close();
    server.closeAllConnections();
    try {
      if (app) {
        await app.quit();
        assert.ok(app.exited);
      }
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  const duration = idleDuration(process.argv.slice(2));
  if (duration === null) {
    console.error("node scripts/verification/traffic.mjs --run [--long]");
    process.exitCode = 2;
  } else {
    const abort = new AbortController();
    for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => abort.abort());
    try {
      const report = await run(abort.signal, duration);
      console.log(JSON.stringify(report, null, 2));
      if (!report.complete) process.exitCode = 1;
    } catch {
      console.error(JSON.stringify({ complete: false, error: abort.signal.aborted ? "aborted" : "run" }));
      process.exitCode = 1;
    }
  }
}
