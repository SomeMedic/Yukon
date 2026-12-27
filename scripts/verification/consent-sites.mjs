import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl } from "../benchmarks/desktop/gpui-driver.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { seed } from "./privacy.mjs";
import { buildPath } from "./scenario.mjs";
import { options } from "./traffic.mjs";

export const kinds = ["camera", "microphone", "location", "notifications"];

export function checkRules(rules, mode) {
  assert.equal(rules.length, 3);
  for (const [i, rule] of rules.entries()) {
    for (const key of kinds) {
      const standard = i > 0 || mode === "default";
      assert.equal(rule[key]?.isDefault, standard, key);
      if (!standard) assert.equal(rule[key].value, mode, key);
    }
  }
}

export function checkTransitions(actual, expected, location = expected) {
  assert.deepEqual(actual, kinds.map(kind => kind === "location" ? location : expected));
}

async function listen() {
  window.yukonStates = await Promise.all(["camera", "microphone", "geolocation", "notifications"]
    .map(name => navigator.permissions.query({ name })));
  window.yukonEvents = window.yukonStates.map(state => {
    const values = [state.state];
    state.onchange = () => values.push(state.state);
    return values;
  });
}

async function abortKey() {
  if (!isSecureContext || location.hostname !== "localhost" || window !== top) throw new Error("expected local page");
  const abort = new AbortController();
  const timeout = setTimeout(() => abort.abort(), 350);
  const bytes = n => crypto.getRandomValues(new Uint8Array(n));
  try {
    await navigator.credentials.create({ signal: abort.signal, publicKey: {
      challenge: bytes(32), rp: { id: "localhost", name: "Yukon" },
      user: { id: bytes(16), name: "river", displayName: "River" },
      pubKeyCredParams: [{ type: "public-key", alg: -7 }],
      authenticatorSelection: { authenticatorAttachment: "platform", residentKey: "required", userVerification: "required" },
      timeout: 8000,
    } });
    return "created";
  } catch (error) {
    return abort.signal.aborted ? error.name : "unexpected";
  } finally { clearTimeout(timeout); }
}

export async function checkAbort(page) {
  await page.send("WebAuthn.enable", { enableUI: false });
  try {
    const { authenticatorId } = await page.send("WebAuthn.addVirtualAuthenticator", { options: {
      protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true,
      isUserVerified: true, automaticPresenceSimulation: false,
    } });
    assert.ok(authenticatorId);
    await withCleanup(async () => {
      await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      assert.equal((await page.send("WebAuthn.getCredentials", { authenticatorId })).credentials.length, 0);
      assert.equal(await page.eval("(" + abortKey + ")()", { userGesture: true, timeout: 10000 }), "AbortError");
      const { credentials } = await page.send("WebAuthn.getCredentials", { authenticatorId });
      assert.equal(credentials.length, 0);
    }, async () => {
      try { await page.send("Emulation.setFocusEmulationEnabled", { enabled: false }); }
      finally { await page.send("WebAuthn.removeVirtualAuthenticator", { authenticatorId }); }
    });
  } finally { await page.send("WebAuthn.disable"); }
}

async function checkDismiss(ctl, page, site) {
  await page.eval("void Notification.requestPermission().then(result => window.yukonAnswer = result)", { userGesture: true });
  const [prompt] = await until(async () => {
    assert.equal(await page.eval("window.yukonAnswer ?? null"), null, "unexpected early response");
    const pending = await ctl.must("permissions.prompts");
    return pending.length === 1 && pending;
  }, "notification prompt", 8000);
  assert.deepEqual(prompt.permissions, ["notifications"]);
  assert.equal(new URL(prompt.origin).origin, site.origin);
  for (const decision of ["allow", "allowOnce", "block", "dismiss"]) {
    const answer = await ctl.call("permissions.respond", { id: prompt.id, decision });
    assert.equal(answer.error?.code, "refused", decision);
    assert.deepEqual(await ctl.must("permissions.prompts"), [prompt]);
  }
  await sleep(900);
  await ctl.must("input", { window: prompt.window, actions: [{ type: "key", key: "escape" }] });
  await until(async () => !(await ctl.must("permissions.prompts")).length, "dismissal", 5000);
  assert.equal(await until(() => page.eval("window.yukonAnswer"), "notification response", 5000), "default");
  assert.equal((await ctl.must("sites.get", site)).notifications.isDefault, true);
}

async function checkRound(app, data, origin, round) {
  const ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 12000 });
  const site = { profile: "default", origin };
  const controls = [site, { ...site, profile: "ridge" }, { ...site, origin: origin.replace("127.0.0.1", "localhost") }];
  const page = await app.page(t => t.url === origin + "/" && t.title === "Yukon");
  try {
    if (round === 0) {
      await until(async () => (await ctl.must("tabs.list")).some(t => t.url === origin + "/" && !t.loading), "initial tab");
      await checkDismiss(ctl, page, site);
    }
    const url = controls[2].origin + "/ridge";
    const ridge = await ctl.must("windows.create", { profile: "ridge", url });
    const other = await app.page(t => t.url === url && t.title === "Yukon");
    try {
      if (round === 2) {
        await until(() => other.eval("document.readyState === 'complete' && location.hostname === 'localhost' && document.querySelector('p')?.textContent === 'Yukon'"), "local test page");
        await sleep(1000);
        await checkAbort(other);
      }
    } finally {
      other.close();
      assert.ok((await ctl.must("windows.close", { window: ridge.id })).ok);
    }
    await page.eval("(" + listen.toString() + ")()");
    const observe = async (mode, expected, location = expected) => {
      checkRules(await Promise.all(controls.map(c => ctl.must("sites.get", c))), mode);
      await until(async () => (await page.eval("yukonEvents")).every((events, i) =>
        events.length >= (kinds[i] === "location" ? location : expected).length), "permission change", 5000);
      checkTransitions(await page.eval("yukonEvents"), expected, location);
      assert.deepEqual(await ctl.must("permissions.prompts"), []);
    };
    const set = async value => {
      for (const type of kinds) await ctl.must("sites.set", { ...site, type, value });
    };
    if (round === 0) {
      await observe("default", ["prompt"]);
      await set("allow");
      await observe("allow", ["prompt", "granted"], ["prompt"]);
    } else if (round === 1) {
      await observe("allow", ["granted"], ["prompt"]);
      await set("block");
      await observe("block", ["granted", "denied"], ["prompt", "denied"]);
      await ctl.must("sites.reset", site);
      await observe("default", ["granted", "denied", "prompt"], ["prompt", "denied", "prompt"]);
    } else {
      await observe("default", ["prompt"]);
    }
    console.log(JSON.stringify({ round, permissions: kinds.length, isolated: true, states: await page.eval("yukonEvents") }));
  } finally {
    page.close();
    ctl.close();
  }
}

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const data = mkdtempSync(join(homedir(), ".yu-allow-"));
  const host = createServer((req, res) => {
    const hostname = req.url === "/" ? "127.0.0.1" : req.url === "/ridge" ? "localhost" : null;
    if (req.method !== "GET" || !hostname || req.headers.host !== hostname + ":" + host.address().port) {
      return res.writeHead(404).end();
    }
    res.writeHead(200, { "Content-Type": "text/html", "Permissions-Policy": "display-capture=()", "Cache-Control": "no-store" });
    res.end("<!doctype html><title>Yukon</title><p>Yukon</p>");
  });
  let app;
  await withCleanup(async () => {
    host.listen(0, "127.0.0.1");
    await once(host, "listening");
    const origin = "http://127.0.0.1:" + host.address().port;
    const opts = options(data, origin + "/");
    opts.cast = false;
    opts.session = seed(origin + "/");
    opts.env = { HOME: data, CFFIXED_USER_HOME: data, YUKON_FRAME_TAP: "" };
    opts.args.push("--disable-background-networking", "--disable-sync");
    Object.assign(opts.test, { systemMediaPermission: "denied", screenRecording: "denied", systemLocationPermission: "denied" });
    for (const round of [0, 1, 2]) {
      if (round === 0) opts.env.YUKON_TEST_INPUT = "1";
      else delete opts.env.YUKON_TEST_INPUT;
      assert.equal(signatureProblem(signatureOf(bundle)), null);
      app = await launch(bundle, opts);
      await checkRound(app, data, origin, round);
      assert.equal((await app.quit()).how, "quit");
      delete opts.session;
    }
  }, async () => {
    host.close();
    host.closeAllConnections();
    try {
      if (app && !app.exited) await app.quit();
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  assert.deepEqual(process.argv.slice(2), ["--run"], "node scripts/verification/consent-sites.mjs --run");
  await run();
}
