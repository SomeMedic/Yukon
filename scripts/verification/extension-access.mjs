import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import {
  existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { GpuiControl } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";
import { enablePlugin, prepareSignedPlugin, signArchive, signedOptions } from "./signed-extension.mjs";

const fixture = name => readFileSync(join(import.meta.dirname, "fixtures/extension-access", name), "utf8");
const put = (file, data, mode = 0o600) => writeFileSync(file, data, { flag: "wx", mode });
const plugin = "yukon-access-test";
const matches = ["http://127.0.0.1/*", "http://localhost/*"];

export function prepareAccess(data, { port, prefix, forbidPrivate = false }) {
  assert.equal(statSync(data).mode & 0o777, 0o700);
  assert.deepEqual(readdirSync(data), []);
  assert.ok(Number.isInteger(port) && port > 0 && port <= 65535);
  assert.match(prefix, /^\/[0-9a-f-]{36}\/$/);
  const origins = matches.map(pattern => new URL(pattern).origin + ":" + port);
  const hostName = "dev.yukon.qa_" + randomUUID().replaceAll("-", "");
  const manifest = {
    manifest_version: 3, name: "Yukon Access Test", version: "1.0", incognito: forbidPrivate ? "not_allowed" : "spanning",
    permissions: ["nativeMessaging"], host_permissions: matches, background: { service_worker: "worker.js" },
    content_scripts: [{ matches, js: ["rules.js", "fill.js"], run_at: "document_end" }],
  };
  const dir = join(data, "fixture");
  mkdirSync(dir, { mode: 0o700 });
  const files = ["manifest.json", "rules.js", "worker.js", "fill.js"];
  put(join(dir, "manifest.json"), JSON.stringify(manifest));
  put(join(dir, "rules.js"), "const { origins, prefix, hostName } = " + JSON.stringify({ origins, prefix, hostName }) + ";");
  for (const name of files.slice(2)) put(join(dir, name), fixture(name));
  const archive = execFileSync("/usr/bin/zip", ["-X", "-q", "-", ...files], { cwd: dir, env: { PATH: "/usr/bin:/bin" } });
  const { id, bytes } = signArchive(archive);
  put(prepareSignedPlugin(data, plugin), bytes);
  const allowedOrigin = "chrome-extension://" + id + "/";
  put(join(dir, "rules.json"), JSON.stringify({ allowedOrigin }));
  const hosts = join(data, "Chromium", "NativeMessagingHosts");
  mkdirSync(hosts, { recursive: true, mode: 0o700 });
  assert.match(process.execPath, /^\/\S+$/);
  const register = (name, origin) => {
    const path = join(dir, name + ".cjs");
    put(path, "#!" + process.execPath + "\n" + fixture("host.cjs"), 0o700);
    const spec = { name, path, description: "Yukon QA", type: "stdio", allowed_origins: [origin] };
    put(join(hosts, name + ".json"), JSON.stringify(spec));
    return path + ".calls";
  };
  const calls = register(hostName, allowedOrigin);
  const blocked = register(hostName + "_denied", "chrome-extension://" + (id.startsWith("a") ? "b" : "a").repeat(32) + "/");
  return { id, origins, calls, blocked };
}

const formKeys = ["injected", "complete", "privateWindow", "blank", "filled"];

export function loopback(routes) {
  const page = fixture("form.html");
  const server = createServer((req, res) => {
    const route = routes.get(req.url);
    const reply = (status, body = "") => {
      res.writeHead(status, {
        "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store",
        "Content-Security-Policy": "default-src 'none'; script-src 'unsafe-inline'; connect-src 'self'; form-action 'none'",
      }).end(body);
    };
    if (!route || req.headers.host !== route.host || req.headers.cookie || req.headers.authorization) return reply(403);
    if (req.method === "GET") {
      route.seen = true;
      return reply(200, page);
    }
    if (req.method !== "POST" || !route.seen || route.report || req.headers.origin !== "http://" + route.host ||
        !(Number(req.headers["content-length"]) <= 256)) return reply(403);
    let body = "";
    req.setEncoding("utf8").on("data", chunk => { body += chunk; }).on("end", () => {
      try {
        const report = JSON.parse(body);
        if (Object.keys(report).length !== formKeys.length || formKeys.some(key => typeof report[key] !== "boolean")) {
          return reply(400);
        }
        if (route.report) return reply(403);
        route.report = report;
        reply(204);
      } catch {
        reply(400);
      }
    });
  });
  server.on("connect", (_, socket) => socket.end("HTTP/1.1 403 Forbidden\r\n\r\n"));
  return server;
}

export function checkForm(report, { filled, hidden }) {
  assert.deepEqual(report, {
    injected: filled, complete: filled, privateWindow: filled && hidden, blank: !filled, filled,
  });
}

export function accessOptions(data, { port, prefix }) {
  const opts = signedOptions(data, { host: "127.0.0.1:" + port, path: prefix });
  opts.args = opts.args.map(arg => arg.startsWith("--host-resolver-rules=") ? arg + ", EXCLUDE localhost" : arg);
  opts.args.push("--disable-background-networking");
  opts.test.appMenu = "1";
  opts.session.settings.cliPrivateWindows = true;
  return opts;
}

async function grantSite(ctl, data, setting) {
  const input = (...actions) => ctl.must("input", { window: "settings", actions });
  await setting(88, 210);
  await input({ type: "scroll", x: 558, y: 508, dy: -1150 });
  await sleep(500);
  await setting(400, 628);
  await setting(821, 267);
  const menu = join(data, "menu.json");
  const choices = JSON.parse(readFileSync(menu, "utf8"));
  assert.equal(choices.find(item => item.checked)?.title, "По нажатию");
  const specific = choices.find(item => item.title === "На определённых сайтах");
  assert.ok(specific?.enabled && !specific.checked);
  put(menu + ".pick", specific.id);
  await setting(821, 267);
  await input({ type: "text", text: "http://127.0.0.1" });
  await sleep(220);
  await input({ type: "key", key: "enter" });
}

async function inspect(ctl, data, { id, origins, calls, blocked, routes, prefix }, signal, report) {
  const entry = async () => (await ctl.must("extensions.list")).find(item => item.id === id);
  const click = (window, x, y) => ctl.must("input", { window, actions: [{ type: "click", native: true, x, y }] });
  report.stage = "install";
  await sleep(1200);
  assert.equal(await entry(), undefined);
  await enablePlugin(ctl, data, plugin);
  const journal = join(data, "PluginExtensions/journal.json");
  await until(() => existsSync(journal) && JSON.parse(readFileSync(journal)).pending
    .some(row => row.plugin === plugin && row.expectedId === id && row.crx), "signed CRX request", 7000);
  await sleep(1500);
  assert.equal(await entry(), undefined);
  await click("w1", 950, 583);
  const verify = async (sites, incognito) => {
    await until(async () => {
      signal.throwIfAborted();
      const row = await entry();
      return row?.enabled && row.blockedByPolicy === false && row.incognito === incognito && row.sites.length === sites.length &&
        sites.every(name => row.sites.includes(name));
    }, report.stage, 9000, 120);
  };
  await verify(matches, false);
  let expected = 0;
  const visit = async (label, filled, { hidden = false, neighbor = false } = {}) => {
    signal.throwIfAborted();
    report.stage = label;
    const origin = origins[Number(neighbor)];
    const path = prefix + randomUUID();
    const route = { host: new URL(origin).host };
    routes.set(path, route);
    const win = await ctl.must("windows.create", { profile: "default", url: origin + path, private: hidden });
    try {
      assert.equal(!!win.private, hidden);
      await until(() => route.report, label, 9000);
      checkForm(route.report, { filled, hidden });
      if (filled) expected++;
      report.nativeStarts = existsSync(calls) ? statSync(calls).size : 0;
      report.forbiddenStarts = existsSync(blocked) ? statSync(blocked).size : 0;
      assert.equal(report.nativeStarts, expected);
      assert.equal(report.forbiddenStarts, 0);
      report[label] = true;
    } finally {
      assert.equal((await ctl.must("windows.close", { window: win.id })).ok, true);
      routes.delete(path);
    }
  };
  await visit("regular", true);
  await visit("privateDefault", false, { hidden: true });
  if (report.forbidPrivate) {
    report.stage = "manifestRestriction";
    const { error, result } = await ctl.call("extensions.configure", { id, incognito: true });
    assert.equal(result, undefined);
    assert.equal(error?.code, "refused");
    assert.match(error.message, /says it can't run in Incognito/);
    await verify(matches, false);
    await visit("manifestDenied", false, { hidden: true });
    await visit("regularUnaffected", true);
    return;
  }
  await visit("neighbor", true, { neighbor: true });
  report.stage = "withhold";
  const withheld = await ctl.must("extensions.configure", { id, siteAccess: "onClick" });
  assert.equal(withheld.siteAccess, "ON_CLICK");
  await verify([], false);
  await visit("withheld", false);
  report.stage = "siteMenu";
  const setting = async (x, y) => {
    await click("settings", x, y);
    await sleep(420);
  };
  await grantSite(ctl, data, setting);
  const selected = [matches[0]];
  await verify(selected, false);
  await visit("selected", true);
  await visit("neighborWithheld", false, { neighbor: true });
  report.stage = "privateAllow";
  await setting(840, 492);
  await verify(selected, true);
  await visit("privateAllowed", true, { hidden: true });
  await visit("privateNeighbor", false, { hidden: true, neighbor: true });
  report.stage = "privateDeny";
  await setting(840, 492);
  await verify(selected, false);
  await visit("privateDenied", false, { hidden: true });
  report.stage = "revokeSite";
  await setting(850, 312);
  await verify([], false);
  await visit("revoked", false);
  report.stage = "restore";
  const restored = await ctl.must("extensions.configure", { id, siteAccess: "allSites" });
  assert.equal(restored.siteAccess, "ON_ALL_SITES");
  await verify(matches, false);
  await visit("restored", true);
  await visit("neighborRestored", true, { neighbor: true });
  for (const incognito of [true, false]) {
    report.stage = incognito ? "controlEnable" : "controlDisable";
    const result = await ctl.must("extensions.configure", { id, incognito });
    assert.equal(result.incognito, incognito);
    await verify(matches, incognito);
    await visit(incognito ? "controlAllowed" : "controlDenied", incognito, { hidden: true });
  }
}

async function run(signal, report) {
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  const routes = new Map();
  const server = loopback(routes);
  const scratch = mkdtempSync(join(realpathSync(homedir()), ".yu-access-"));
  const bundle = join(scratch, "Yukon.app");
  const data = join(scratch, "d");
  let app, ctl;
  return withCleanup(async () => {
    assert.equal(statSync(scratch).mode & 0o777, 0o700);
    execFileSync("/bin/cp", ["-cR", source, bundle]);
    mkdirSync(data, { mode: 0o700 });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const port = server.address().port;
    const prefix = "/" + randomUUID() + "/";
    const pack = prepareAccess(data, { port, prefix, forbidPrivate: report.forbidPrivate });
    const opts = accessOptions(data, { port, prefix });
    report.stage = "launch";
    app = await launch(bundle, opts);
    ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
    await inspect(ctl, data, { ...pack, routes, prefix }, signal, report);
    report.stage = "cleanup";
  }, async () => {
    ctl?.close();
    try {
      if (app && !app.exited) assert.equal((await app.quit()).how, "quit");
    } finally {
      server.close();
      server.closeAllConnections();
      if (!app || app.exited) {
        try {
          if (app) assert.ok(forgetAppsChecked([bundle]).ok);
        } finally {
          rmSync(scratch, { recursive: true, force: true });
        }
      }
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv.length !== 3 || !["--run", "--not-allowed"].includes(process.argv[2])) {
    console.error("node scripts/verification/extension-access.mjs --run | --not-allowed");
    process.exitCode = 2;
  } else {
    const abort = new AbortController();
    for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => abort.abort());
    const report = { stage: "setup", forbidPrivate: process.argv[2] === "--not-allowed" };
    try {
      await run(abort.signal, report);
      report.complete = true;
      delete report.stage;
    } catch (error) {
      report.complete = false;
      if (/confirm incognito eligibility/.test(error.message)) report.error = "incognitoEligibility";
      else if (abort.signal.aborted) report.error = "aborted";
      else report.error = error instanceof assert.AssertionError ? "assertion" : "operation";
      report.cleanupFailed = error instanceof AggregateError || report.stage === "cleanup";
      process.exitCode = 1;
    }
    console.log(JSON.stringify(report, null, 2));
  }
}
