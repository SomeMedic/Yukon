import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { lstatSync, mkdirSync, mkdtempSync, realpathSync, rmSync, watch, writeFileSync } from "node:fs";
import { createConnection } from "node:net";
import { homedir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";
import { descendants, parseTable } from "../benchmarks/desktop/processes.mjs";
import { commandIsBinary, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forBuild, launchVariables, scratchInstance, testCopyLaunch } from "../lib/launchEnv.mjs";
import { checkControls } from "./privacy.mjs";
import { buildPath } from "./scenario.mjs";

const parameters = { encoding: "utf8", timeout: 5000, maxBuffer: 8 << 20, env: { PATH: "/usr/bin:/bin:/usr/sbin:/sbin", LC_ALL: "C" } };
const validPid = pid => Number.isSafeInteger(pid) && pid > 1;
const same = (a, b) => a.pid === b.pid && a.started === b.started;
const argument = (command, flag) => command.split(" ").includes(flag);

export function options(data) {
  assert.ok(isAbsolute(data) && resolve(data) === data && !/[\s,\0]/.test(data));
  assert.ok(Buffer.byteLength(join(data, "YukonControl.sock")) <= 100);
  const copy = testCopyLaunch({
    HOME: data, CFFIXED_USER_HOME: data, TMPDIR: join(data, "tmp") + "/",
    YUKON_BACKGROUND: "1", YUKON_DATA_DIR: data,
    ...launchVariables({
      test: { keychain: "file", appDialog: "1", systemMediaPermission: "denied", screenRecording: "denied", systemLocationPermission: "denied" },
      instance: scratchInstance(data, { syncFolder: join(data, "Sync"), cliHome: join(data, "CLI") }),
    }),
  }, { args: ["--data-dir=" + data, "--background", "--use-mock-keychain", "--disable-background-networking", "--disable-sync"] });
  return {
    ...copy,
    files: {
      "onboarding.json": { version: 1, completedAt: 1 },
      "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 },
      "session.json": session({ tabs: [{ id: "blank", url: "about:blank" }], settings: { restoreSession: true } }),
      "app.log": "",
    },
  };
}

function output(response, label) {
  assert.ok(!response.error && !response.signal && response.status === 0 && !response.stderr && response.stdout, label);
  return response.stdout;
}

function processes(pids) {
  if (pids) assert.ok(pids.length && pids.every(validPid), "pid");
  const selection = pids ? ["-p", pids.join(",")] : ["-A"];
  const columns = "pid=,ppid=,lstart=," + (pids ? "command=" : "state=");
  const text = output(spawnSync("/bin/ps", ["-ww", ...selection, "-o", columns], parameters), "ps");
  const rows = parseTable(text);
  assert.ok(rows.length === text.trim().split("\n").length && rows.every(row => Number.isFinite(row.started)), "ps-format");
  assert.ok(new Set(rows.map(row => row.pid)).size === rows.length, "ps-duplicate");
  if (pids) assert.ok(rows.length === pids.length && rows.every(row => pids.includes(row.pid)), "ps-incomplete");
  return rows;
}

export function identify(binary, data, before, holders, rows) {
  const candidates = rows.filter(row => validPid(row.pid) && Number.isFinite(row.started)
    && !before.has(row.pid) && holders.includes(row.pid) && commandIsBinary(row.command, binary)
    && argument(row.command, "--data-dir=" + data) && argument(row.command, "--background"));
  assert.ok(candidates.length <= 1, "ambiguous-owner");
  return candidates[0];
}

export function logHolders(response) {
  if (response.status === 1 && !response.stdout && !response.stderr && !response.error && !response.signal) return [];
  const holders = new Set();
  let pid;
  for (const field of output(response, "launch-log").trimEnd().split("\n")) {
    if (/^p\d+$/.test(field)) {
      pid = Number(field.slice(1));
      assert.ok(validPid(pid), "log-owner");
    } else {
      assert.ok(pid && /^f[12]$/.test(field), "log-descriptor");
      holders.add(pid);
    }
  }
  assert.ok(holders.size, "log-empty");
  return [...holders];
}

async function findOwner(binary, data, before, timeout) {
  const end = performance.now() + timeout;
  do {
    const holders = logHolders(spawnSync("/usr/sbin/lsof", [
      "-nP", "-a", "-d", "1,2", "-Fpf", join(data, "app.log"),
    ], parameters));
    if (holders.length) {
      const owner = identify(binary, data, before, holders, processes(holders));
      if (owner) return owner;
    }
    await sleep(150);
  } while (performance.now() < end);
  throw new Error("launch-timeout");
}

const forbidden = ["YukonControl.json", "YukonControlApprovals.json", "DevToolsActivePort"];

export function checkFiles(data, requireSocket = false) {
  checkControls(data, requireSocket);
  for (const sub of ["", "Chromium", "Chromium/Default"]) {
    const folder = join(data, sub);
    const info = lstatSync(folder, { throwIfNoEntry: false });
    if (sub === "Chromium/Default" && !info) continue;
    assert.ok(info?.isDirectory() && info.uid === process.getuid(), "profile");
    for (const file of forbidden) {
      assert.ok(!lstatSync(join(folder, file), { throwIfNoEntry: false }), file);
    }
  }
}

export function requestDenied(connect, id, method, timeout = 2000) {
  return new Promise((resolve, reject) => {
    const client = connect();
    const timer = setTimeout(() => finish("control-timeout"), timeout);
    let text = "";
    function finish(reason) {
      clearTimeout(timer);
      client.destroy();
      if (reason) reject(new Error(reason));
      else resolve();
    }
    client.once("error", () => finish("control-io"));
    client.once("close", () => finish("control-closed"));
    client.once("connect", () => client.write(JSON.stringify({ id, method, params: {} }) + "\n"));
    client.on("data", chunk => {
      text += chunk;
      if (text.length > 2048) return finish("control-size");
      if (!text.includes("\n")) return;
      try {
        assert.deepEqual(JSON.parse(text), { id, error: { code: "failed", message: "Control is off." } });
      } catch { return finish("control-reply"); }
      finish();
    });
  });
}

async function checkRefusals(owner, data, round) {
  const socket = join(data, "YukonControl.sock");
  const methods = ["tabs.list", "control.devtoolsEndpoint"];
  for (const [index, method] of methods.entries()) {
    verify(owner, processes(), processes);
    checkFiles(data, true);
    const node = lstatSync(socket);
    await requestDenied(() => createConnection({ path: socket }), 10 * round + index + 1, method);
    verify(owner, processes(), processes);
    checkFiles(data, true);
    const after = lstatSync(socket);
    assert.ok(node.dev === after.dev && node.ino === after.ino, "socket-changed");
  }
  return methods;
}

class MissingProcesses extends Error {
  constructor(pids) {
    super("lsof-incomplete");
    this.pids = pids;
  }
}

export function checkSockets(pids, invoke = spawnSync) {
  assert.ok(pids.length && pids.every(validPid), "pid");
  const response = invoke("/usr/sbin/lsof", ["-nP", "-p", pids.join(","), "-FpfPtT", "-Ts"], parameters);
  const partial = response.status === 1 && response.stdout && !response.stderr && !response.signal && !response.error;
  const text = partial ? response.stdout : output(response, "lsof");
  const headers = new Set();
  const seen = new Set();
  let pid, file;
  function finish() {
    if (!file) return;
    assert.ok(file.type && file.type !== "unknown", "descriptor");
    if (["IPv4", "IPv6"].includes(file.type)) assert.ok(file.protocol, "protocol");
    if (file.protocol === "TCP") assert.ok(file.state, "tcp-state");
    seen.add(pid);
  }
  for (const line of text.trimEnd().split("\n")) {
    const value = line.slice(1);
    if (line[0] === "p") {
      finish();
      file = undefined;
      pid = Number(value);
      assert.ok(pids.includes(pid) && !headers.has(pid), "lsof-owner");
      headers.add(pid);
    } else if (pid && line[0] === "f" && value) {
      finish();
      file = {};
    } else if (file && line[0] === "t") file.type = value;
    else if (file && line[0] === "P") file.protocol = value;
    else if (file && line.startsWith("TST=")) {
      file.state = line.slice(4);
      assert.ok(!file.state.startsWith("LISTEN"), "TCP-listener");
    } else if (!file || !/^T[A-Z]+=/.test(line)) throw new Error("lsof-format");
  }
  finish();
  assert.equal(headers.size, seen.size, "lsof-incomplete");
  const missing = pids.filter(pid => !seen.has(pid));
  if (partial && missing.length) throw new MissingProcesses(missing);
  assert.ok(!partial && !missing.length, "lsof-incomplete");
}

function verify(owner, rows, inspect) {
  assert.ok(rows.some(row => same(row, owner)), "process-lost");
  const current = inspect([owner.pid]).find(row => same(row, owner));
  assert.ok(current?.command === owner.command, "process-changed");
}

export async function observe(owner, bundle, data, {
  now = () => performance.now(), pause = sleep, table = processes, inspect = processes,
  files = checkFiles, sockets = checkSockets, tracked = [], signal,
} = {}) {
  const start = now();
  let ready, samples = 0, maxChildren = 0;
  for (;;) {
    signal?.throwIfAborted();
    files(data);
    const rows = table();
    verify(owner, rows, inspect);
    const children = descendants(owner.pid, rows);
    for (const child of children) if (!tracked.some(row => same(row, child))) tracked.push(child);
    const pids = [owner.pid, ...children.map(row => row.pid)];
    let missing;
    try {
      sockets(pids);
    } catch (error) {
      if (!(error instanceof MissingProcesses) || samples) throw error;
      missing = error;
    }
    const after = table();
    verify(owner, after, inspect);
    if (missing?.pids.some(pid => after.some(row => row.pid === pid))) throw missing;
    const current = descendants(owner.pid, after);
    const stable = current.length === children.length && children.every(child =>
      current.some(row => same(row, child) && row.ppid === child.ppid));
    if (stable && children.length) {
      const helpers = inspect(pids.slice(1));
      const renderer = helpers.some(row => children.some(child => same(row, child))
        && row.command.startsWith(bundle + "/Contents/") && argument(row.command, "--type=renderer")
        && !argument(row.command, "--extension-process") && argument(row.command, "--user-data-dir=" + join(data, "Chromium")));
      if (renderer) {
        ready ??= now();
        samples++;
        maxChildren = Math.max(maxChildren, children.length);
        const elapsedMs = Math.round(now() - ready);
        if (elapsedMs >= 10000 && samples >= 10) {
          files(data);
          return { samples, elapsedMs, maxChildren };
        }
      } else {
        ready = undefined;
        samples = 0;
      }
    } else {
      ready = undefined;
      samples = 0;
    }
    assert.ok(now() - start < 60000, "renderer-timeout");
    await pause(500);
  }
}

export async function stop(owner, tracked, {
  now = () => performance.now(), pause = sleep, table = processes, inspect = processes, signal = process.kill,
} = {}) {
  for (const action of ["SIGTERM", "SIGKILL"]) {
    const rows = table();
    if (!rows.some(row => same(row, owner))) break;
    tracked.push(...descendants(owner.pid, rows));
    verify(owner, rows, inspect);
    try { signal(owner.pid, action); } catch (error) { if (error.code !== "ESRCH") throw error; }
    const end = now() + 5000;
    while (table().some(row => same(row, owner)) && now() < end) await pause(100);
  }
  const end = now() + 8000;
  while (table().some(row => same(row, owner) || tracked.some(child => same(row, child)))) {
    assert.ok(now() < end, "process-remains");
    await pause(100);
  }
}

export function checkBundle(bundle, invoke = spawnSync) {
  const plist = join(bundle, "Contents/Info.plist");
  for (const [field, expected] of [["CFBundleExecutable", "yukon"], ["CFBundleIdentifier", "dev.yukon.browser"]]) {
    const response = invoke("/usr/bin/plutil", ["-extract", field, "raw", plist], parameters);
    assert.ok(output(response, "bundle-plist").trim() === expected, "test-build-required");
  }
}

async function run(signal) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  const binary = join(bundle, "Contents/MacOS/yukon");
  assert.ok(realpathSync(bundle) === bundle && realpathSync(binary) === binary && lstatSync(binary).isFile(), "build");
  const plist = join(bundle, "Contents/Info.plist");
  assert.ok(realpathSync(plist) === plist && lstatSync(plist).isFile(), "bundle-plist");
  checkBundle(bundle);
  const data = mkdtempSync(join(realpathSync(homedir()), ".yu-local-"));
  const info = lstatSync(data);
  assert.ok(info.isDirectory() && info.uid === process.getuid() && (info.mode & 0o777) === 0o700, "scratch");
  const watchers = [];
  let launch, owner, events, launched = false;
  const tracked = [];
  return withCleanup(async () => {
    const { env, args, files } = options(data);
    assert.equal(forBuild(binary, env).YUKON_TEST, env.YUKON_TEST, "build-config");
    for (const dir of ["tmp", "Chromium"]) mkdirSync(join(data, dir), { mode: 0o700 });
    for (const [name, value] of Object.entries(files)) {
      writeFileSync(join(data, name), typeof value === "string" ? value : JSON.stringify(value), { mode: 0o600, flag: "wx" });
    }
    for (const dir of [data, join(data, "Chromium")]) {
      const watcher = watch(dir, (_, name) => {
        if (!name || forbidden.includes(name)) events = "endpoint-event";
      });
      watcher.on("error", () => { events = "watch"; });
      watchers.push(watcher);
    }
    const launches = [];
    for (let round = 1; round <= 2; round++) {
      const before = new Set(processes().map(row => row.pid));
      const log = join(data, "app.log");
      signal.throwIfAborted();
      launch = before;
      launched = true;
      const open = spawnSync("/usr/bin/open", [
        "-g", "-n", ...Object.entries(env).flatMap(([k, v]) => ["--env", k + "=" + v]),
        "--stdout", log, "--stderr", log, bundle, "--args", ...args,
      ], { ...parameters, timeout: 30000 });
      assert.ok(!open.error && !open.signal && open.status === 0, "open");
      owner = await findOwner(binary, data, before, 30000);
      assert.ok(args.every(flag => argument(owner.command, flag)), "launch-options");
      assert.ok(!/(^| )--?(?:no-ipc|safe-mode|mock-engine|remote-debugging[^ ]*)($|[ =])/.test(owner.command), "launch-override");
      const stats = await observe(owner, bundle, data, { tracked, signal, files: path => {
        if (events) throw new Error(events);
        checkFiles(path);
      } });
      const denied = await checkRefusals(owner, data, round);
      const rows = processes();
      verify(owner, rows, processes);
      checkSockets([owner.pid, ...descendants(owner.pid, rows).map(row => row.pid)]);
      verify(owner, processes(), processes);
      await stop(owner, tracked);
      owner = launch = undefined;
      tracked.length = 0;
      checkFiles(data);
      launches.push({ ...stats, denied });
    }
    return { complete: true, launches, tokenFile: false, devToolsFile: false, tcpListeners: 0 };
  }, async () => {
    try {
      if (launch) {
        owner ??= await findOwner(binary, data, launch, 5000);
        await stop(owner, tracked);
      }
    } finally {
      for (const watcher of watchers) watcher.close();
    }
    const current = lstatSync(data);
    assert.ok(current.dev === info.dev && current.ino === info.ino && current.isDirectory(), "scratch-changed");
    try {
      if (launched) checkFiles(data);
    } finally {
      rmSync(data, { recursive: true });
    }
    if (events) throw new Error(events);
    signal.throwIfAborted();
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || process.argv[2] !== "--run") {
    console.error("node scripts/verification/local-control.mjs --run");
    process.exitCode = 2;
  } else {
    const abort = new AbortController();
    for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => abort.abort());
    try {
      console.log(JSON.stringify(await run(abort.signal)));
    } catch (error) {
      const reason = error.errors?.at(-1)?.message ?? error.message;
      console.error(JSON.stringify({ complete: false, error: abort.signal.aborted ? "aborted" : /^[A-Za-z-]+$/.test(reason) ? reason : "failed" }));
      process.exitCode = 1;
    }
  }
}
