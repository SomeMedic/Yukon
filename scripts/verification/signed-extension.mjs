import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { generateKeyPairSync, hash, randomUUID, sign, verify } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { checkForUpdate, countsForPhase, fixtureServer, isolatedOptions, worker } from "./extension-traffic.mjs";
import { buildPath } from "./scenario.mjs";
import { measure, snapshot } from "./traffic.mjs";

const identity = () => generateKeyPairSync("ec", { namedCurve: "prime256v1" });

function unsigned32(value) {
  const word = Buffer.alloc(4);
  word.writeUInt32LE(value);
  return word;
}

function varint(n) {
  const bytes = [];
  while (n >= 128) {
    bytes.push((n & 127) | 128);
    n >>>= 7;
  }
  return Buffer.from([...bytes, n]);
}

function field(n, data) {
  return Buffer.concat([varint(8 * n + 2), varint(data.length), data]);
}

export function signedFixture({ name, version, permissions = [], icon, probe }, keys = identity()) {
  const temp = mkdtempSync(join(tmpdir(), "yu-signed-"));
  try {
    const manifest = { manifest_version: 3, name, version, permissions };
    const files = ["manifest.json"];
    if (probe) {
      assert.match(probe.script, /^[0-9a-f-]+\.js$/);
      assert.match(probe.url, /^http:\/\/127\.0\.0\.1:\d+\/[0-9a-f-]+\/update\.xml$/);
      manifest.update_url = probe.url;
      manifest.background = { service_worker: probe.script };
      writeFileSync(join(temp, probe.script), [
        "chrome.runtime.onInstalled.addListener(() => {});",
        "chrome.runtime.onUpdateAvailable.addListener(() => setTimeout(() => chrome.runtime.reload(), 500));",
      ].join("\n"), { flag: "wx" });
      files.push(probe.script);
    }
    if (icon) {
      manifest.icons = { 128: "shelf.png" };
      writeFileSync(join(temp, "shelf.png"), icon, { flag: "wx" });
      files.push("shelf.png");
    }
    writeFileSync(join(temp, "manifest.json"), JSON.stringify(manifest), { flag: "wx" });
    const archive = execFileSync("/usr/bin/zip", ["-X", "-q", "-", ...files], { cwd: temp, env: { PATH: "/usr/bin:/bin" } });
    return signArchive(archive, keys);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

export function signArchive(archive, { publicKey, privateKey } = identity()) {
  assert.ok(Buffer.isBuffer(archive) && archive.length > 4 && archive.readUInt32LE(0) === 0x04034b50);
  const der = publicKey.export({ type: "spki", format: "der" });
  const raw = hash("sha256", der, "buffer").subarray(0, 16);
  const id = raw.toString("hex").replace(/./g, c => String.fromCharCode(97 + parseInt(c, 16)));
  const signed = field(1, raw);
  const payload = Buffer.concat([Buffer.from("CRX3 SignedData\0"), unsigned32(signed.length), signed, archive]);
  const signature = sign("sha256", payload, privateKey);
  assert.ok(verify("sha256", payload, publicKey, signature));
  const proof = Buffer.concat([field(1, der), field(2, signature)]);
  const header = Buffer.concat([field(3, proof), field(10000, signed)]);
  const bytes = Buffer.concat([Buffer.from("Cr24"), unsigned32(3), unsigned32(header.length), header, archive]);
  return { id, bytes };
}

const read = path => existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : null;

const toggle = ctl => ctl.must("input", { window: "settings", actions: [{ type: "click", native: true, x: 816, y: 246 }] });

async function openPlugins(ctl) {
  await ctl.must("input", { window: "w1", actions: [{ type: "key", key: "cmd-," }] });
  await sleep(950);
  await ctl.must("input", { window: "settings", actions: [{ type: "move", x: 86, y: 383 }, { type: "click", x: 86, y: 383 }] });
  await sleep(850);
}

export async function enablePlugin(ctl, data, id) {
  const prompt = join(data, "dialog.json");
  const entry = () => read(join(data, "PluginsV3/grants.json"))?.plugins?.[id];
  const plugin = read(join(data, "Plugins", id, "plugin.json"));
  assert.equal(plugin.id, id);
  assert.equal(plugin.capabilities.extensions, true);
  assert.equal(read(prompt), null);
  assert.ok(!entry()?.enabled);
  await openPlugins(ctl);
  await toggle(ctl);
  const dialog = await until(() => read(prompt), "plugin consent dialog", 5000);
  assert.equal(dialog.kind, "confirm");
  assert.ok(dialog.title.includes(plugin.name));
  assert.match(dialog.message, /расширения Chrome/i);
  await sleep(600);
  assert.ok(!entry()?.enabled);
  writeFileSync(prompt + ".pick", "confirm\n", { flag: "wx" });
  await toggle(ctl);
  await until(() => entry()?.enabled, "plugin consent", 5000);
}

const pluginId = "yukon-signed-test";
const title = "Yukon Signed Test";

export function signedOptions(data, fixture) {
  const opts = isolatedOptions(data, fixture);
  opts.instance.cliHome = join(data, "CLI");
  opts.test.appDialog = "1";
  opts.env.YUKON_TEST_INPUT = "1";
  opts.env.YUKON_TEST_RENDER_HIDDEN = "1";
  opts.env.YUKON_FRAME_TAP = "";
  opts.session = session({
    profiles: ["Test"], windows: [{ id: "w1", frame: [20, 40, 1360, 852] }],
    tabs: [{ id: "one", url: "about:blank", title: "Yukon" }],
    settings: {
      restoreSession: true, cliControl: true, warnBeforeQuitting: false,
      warnBeforeClosingWindow: false, language: "ru", searchSuggestions: false,
    },
  });
  return opts;
}

export function prepareSignedPlugin(data, id = pluginId, name = "signed") {
  assert.match(id, /^[a-z][a-z0-9_-]+$/);
  const directory = join(data, "Plugins", id);
  mkdirSync(directory, { recursive: true });
  const manifest = {
    manifest: 3, id, name: "Yukon QA", version: "1.0.0", description: "Yukon QA", main: "main.ts",
    capabilities: { extensions: true }, contributes: { extensions: [{ name, path: "probe.crx" }] },
  };
  writeFileSync(join(directory, "plugin.json"), JSON.stringify(manifest), { flag: "wx" });
  writeFileSync(join(directory, "main.ts"), "export {};", { flag: "wx" });
  writeGpuiAccess(data);
  return join(directory, "probe.crx");
}

export function signedVerdict({
  install, check, upgrade, restart, remove, afterRemoval, installed, upgraded, restarted, removed, stillRemoved, status, truncated = false, startup = false,
}) {
  const phases = [install, check, upgrade, restart, remove, afterRemoval];
  const measured = phases.every(row => row.samples > 0 && row.maxChildren > 0 && !Object.keys(row.errors).length);
  const active = (row, version) => row?.version === version && row.enabled === true && row.blockedByPolicy === false;
  const expected = truncated ? "1.0" : "1.1";
  const signedLifecycle = active(installed, "1.0") && active(upgraded, expected) && active(restarted, expected)
    && removed === true && stillRemoved === true;
  const updateRequestObserved = check.requests > 0;
  const trigger = startup ? status === undefined && !truncated : status === "update_available";
  const fetched = updateRequestObserved && trigger && check.downloads + upgrade.downloads > 0;
  const delivered = !truncated && fetched && active(upgraded, "1.1");
  const retained = truncated && fetched && restart.requests > 0 && active(upgraded, "1.0") && active(restarted, "1.0");
  const complete = measured && signedLifecycle && (truncated ? retained : delivered)
    && phases.every(row => row.rejected === 0 && (!truncated || !row.current))
    && [install, remove, afterRemoval].every(row => !row.downloads && !row.requests)
    && !restart.downloads && (truncated || !restart.requests) && !afterRemoval.current;
  return { measured, signedLifecycle, updateRequestObserved, delivered, retained, complete };
}

async function run(signal, report) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const counters = () => ({ ...countsForPhase(), current: 0, downloads: 0 });
  const fixture = { path: "/" + randomUUID(), signed: true, stats: counters() };
  const server = fixtureServer(fixture);
  const data = mkdtempSync(join(realpathSync(homedir()), ".yu-signed-"));
  let app, ctl, client;
  return withCleanup(async () => {
    assert.equal(statSync(data).mode & 0o777, 0o700);
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    fixture.host = "127.0.0.1:" + server.address().port;
    const probe = { script: randomUUID() + ".js", url: "http://" + fixture.host + fixture.path + "/update.xml" };
    const keys = identity();
    const release = version => signedFixture({ name: title, version, probe }, keys);
    const first = release("1.0"), next = release("1.1");
    assert.equal(first.id, next.id);
    fixture.id = first.id;
    const crx = prepareSignedPlugin(data);
    writeFileSync(crx, first.bytes, { flag: "wx" });
    const opts = signedOptions(data, fixture);
    const start = async () => {
      signal.throwIfAborted();
      app = await launch(bundle, opts);
      delete opts.session;
      delete opts.files;
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
    };
    const stop = async () => {
      ctl.close();
      assert.equal((await app.quit()).how, "quit");
      assert.ok(app.exited);
    };
    const installed = async () => {
      const row = (await ctl.must("extensions.list")).find(item => item.id === fixture.id);
      if (!row) return null;
      assert.equal(row.name, title);
      return { version: row.version, enabled: row.enabled, blockedByPolicy: row.blockedByPolicy };
    };
    const active = version => until(async () => {
      const state = await installed();
      return state?.enabled && state.blockedByPolicy === false && state.version === version && state;
    }, "extension " + version, 12000, 160);
    const phase = async (name, action) => {
      report.stage = name;
      signal.throwIfAborted();
      let done = false;
      const measurement = measure(3000, () => snapshot(app), { signal, ready: () => done });
      const [stats, outcome] = await Promise.allSettled([measurement, action().finally(() => { done = true; })]);
      if (stats.status === "rejected") throw stats.reason;
      report[name] = { ...stats.value, ...fixture.stats };
      fixture.stats = counters();
      if (outcome.status === "rejected") throw outcome.reason;
    };
    report.stage = "launch";
    await start();
    await phase("install", async () => {
      await sleep(1200);
      assert.equal(await installed(), null);
      await enablePlugin(ctl, data, pluginId);
      await sleep(1900);
      assert.equal(await installed(), null);
      await ctl.must("input", { window: "w1", actions: [{ type: "click", native: true, x: 950, y: 527 }] });
      report.installed = await active("1.0");
      client = await worker(app, probe.script, signal);
      assert.equal(await client.eval("chrome.runtime.id"), fixture.id);
      assert.equal(await client.eval("chrome.runtime.getManifest().update_url"), probe.url);
    });
    if (report.startup) {
      report.stage = "automatic-restart";
      client.close();
      await stop();
      fixture.bytes = next.bytes;
      fixture.offer = true;
      await start();
      await phase("check", () => until(() => fixture.stats.downloads > 0, "startup download", 20000, 150));
    } else {
      await phase("check", async () => {
        fixture.bytes = report.truncated ? next.bytes.subarray(0, Math.floor(next.bytes.length / 2)) : next.bytes;
        fixture.offer = true;
        report.status = await client.eval("(" + checkForUpdate + ")()", { timeout: 15000 });
        client.close();
      });
    }
    const expected = report.truncated ? "1.0" : "1.1";
    await phase("upgrade", async () => {
      if (report.truncated) await sleep(3000);
      report.upgraded = await active(expected);
    });
    assert.deepEqual(readFileSync(crx), first.bytes);
    fixture.offer = false;
    report.stage = "restart-launch";
    await stop();
    await start();
    await phase("restart", async () => { report.restarted = await active(expected); });
    await phase("remove", async () => {
      await openPlugins(ctl);
      await toggle(ctl);
      await until(() => read(join(data, "PluginsV3/grants.json"))?.plugins?.[pluginId]?.enabled === false, "deactivation", 5000);
      await until(async () => await installed() === null, "uninstall", 8000, 150);
      report.removed = true;
    });
    assert.equal(await installed(), null);
    report.stage = "post-remove-launch";
    await stop();
    await start();
    await phase("afterRemoval", async () => {
      await sleep(2000);
      assert.equal(read(join(data, "PluginsV3/grants.json")).plugins[pluginId].enabled, false);
      assert.equal(await installed(), null);
    });
    assert.equal(await installed(), null);
    report.stillRemoved = true;
    await stop();
    report.stage = "cleanup";
  }, async () => {
    client?.close();
    ctl?.close();
    try {
      if (app && !app.exited) await app.quit();
    } finally {
      server.close();
      server.closeAllConnections();
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || !["--run", "--truncated", "--startup"].includes(process.argv[2])) {
    console.error("node scripts/verification/signed-extension.mjs --run | --truncated | --startup");
    process.exitCode = 2;
  } else {
    const abort = new AbortController();
    for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => abort.abort());
    const report = { stage: "setup", truncated: process.argv[2] === "--truncated", startup: process.argv[2] === "--startup" };
    try {
      await run(abort.signal, report);
      delete report.stage;
      Object.assign(report, signedVerdict(report));
      if (!report.complete) process.exitCode = 1;
    } catch (error) {
      report.complete = false;
      report.error = abort.signal.aborted ? "aborted" : report.stage;
      report.cleanupFailed = error instanceof AggregateError || report.stage === "cleanup";
      process.exitCode = 1;
    }
    console.log(JSON.stringify(report, null, 2));
  }
}
