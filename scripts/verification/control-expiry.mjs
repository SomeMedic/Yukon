import assert from "node:assert/strict";
import { execFile, execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { APPROVALS_NAME, buildCheckClient, CONTROL_PROTOCOL, seedControlApproval } from "../verify-packaged-features.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { checkBundle } from "./local-control.mjs";
import { buildPath } from "./scenario.mjs";
import { options } from "./traffic.mjs";

export function accepted(reply) {
  return reply?.id === 1 && reply.result?.protocol === CONTROL_PROTOCOL && !Object.hasOwn(reply, "error");
}

export function refused(reply) {
  return reply?.id === null && reply.error?.code === "refused" && !Object.hasOwn(reply, "result");
}

export function revoked({ received, clicked, ended, removed, deadline, grace = 5000 }) {
  return removed === true && received < clicked && clicked <= ended && ended < deadline && ended - clicked <= grace;
}

const runStep = promisify(execFile);
const input = (window, ...actions) => ({ id: 1, method: "input", params: { window, actions } });
const click = (x, y) => [{ type: "move", x, y }, { type: "click", x, y }];
const steps = [
  { id: 1, method: "hello", params: { protocol: CONTROL_PROTOCOL } },
  input("w1", { type: "key", key: "cmd-," }),
  input("settings", ...click(81, 471)),
  input("settings", { type: "scroll", x: 558, y: 508, dy: -550 }),
  input("settings", ...click(850, 545)),
];

function buildRevokeClient(socket, data) {
  assert.match(socket, /^[\x20-\x7e]+$/);
  const client = join(data, "yukon-test");
  const encoded = steps.map(step => JSON.stringify(JSON.stringify(step) + "\n")).join(",");
  execFileSync("/usr/bin/cc", ["-Wall", "-Wextra", "-Werror", "-O2", "-DCONTROL_STEPS={" + encoded + "}",
    "-DCONTROL_SOCKET=" + JSON.stringify(socket), "-o", client, join(import.meta.dirname, "control-expiry-client.c")]);
  execFileSync("/usr/bin/codesign", ["--force", "--sign", "-", client], { stdio: "pipe" });
  return client;
}

async function removeProgram(client, proc, approval) {
  let clicked;
  for (let i = 1; i < steps.length; i++) {
    await sleep(1200);
    assert.ok(proc.exitCode === null && !proc.signalCode, "disconnected before revocation");
    if (i === steps.length - 1) {
      assert.deepEqual(JSON.parse(readFileSync(approval.path, "utf8")), [approval.grant]);
      clicked = Date.now();
    }
    const { stdout } = await runStep(client, [String(i)], { timeout: 6000, maxBuffer: 65536 });
    if (clicked && !stdout) break;
    const reply = JSON.parse(stdout);
    assert.ok(reply?.id === 1 && !Object.hasOwn(reply, "error") && Number.isSafeInteger(reply.result?.queued)
      && reply.result.queued > 0 && reply.result.window === steps[i].params.window, "input rejected");
  }
  return clicked;
}

async function handshake(client, deadline, approval) {
  const proc = spawn(client, [approval ? "0" : "hello"], {
    stdio: ["ignore", "pipe", "ignore"], timeout: deadline ? (approval ? 18000 : 35000) : 8000,
  });
  const closed = new Promise(resolve => {
    proc.once("error", () => resolve(null));
    proc.once("close", code => resolve(code === 0 ? Date.now() : null));
  });
  try {
    let text = "", received, clicked;
    for await (const chunk of proc.stdout.setEncoding("utf8")) {
      text += chunk;
      assert.ok(text.length < 65536, "unexpected control response");
      if (!received && text.includes("\n")) {
        received = Date.now();
        if (deadline && approval) {
          assert.ok(accepted(JSON.parse(text)), "missing approval");
          clicked = await removeProgram(client, proc, approval);
        }
      }
    }
    const ended = await closed;
    assert.ok(ended, "check client stopped unexpectedly");
    assert.ok(received, "missing handshake");
    const reply = JSON.parse(text);
    if (deadline) {
      assert.ok(accepted(reply), "missing approval");
      if (approval) {
        const grants = JSON.parse(readFileSync(approval.path, "utf8"));
        const removed = Array.isArray(grants) && grants.length === 0;
        assert.ok(revoked({ received, clicked, ended, removed, deadline }), "approval or connection survived revocation");
        return ended - clicked;
      }
      assert.ok(received < deadline && ended >= deadline && ended <= deadline + 5000, "unexpected disconnect time");
    } else {
      assert.ok(refused(reply), "expected explicit refusal");
    }
  } finally {
    if (proc.exitCode === null && !proc.signalCode) proc.kill();
    await closed;
  }
}

async function run(revoke) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  checkBundle(bundle);
  const binary = join(bundle, "Contents/MacOS/yukon");
  assert.equal(realpathSync(binary), binary);
  const data = mkdtempSync(join(homedir(), ".yu-grant-"));
  let app;
  return withCleanup(async () => {
    const opts = options(data, "about:blank");
    Object.assign(opts.test, {
      controlDoorbell: "1", appDialog: "1", systemMediaPermission: "denied",
      screenRecording: "denied", systemLocationPermission: "denied",
    });
    Object.assign(opts.session.settings, {
      cliControl: true, cliPrivateWindows: false, searchSuggestions: false, language: "en", warnBeforeClosingWindow: false,
    });
    opts.instance.cliHome = join(data, "CLI");
    opts.args.push("--disable-background-networking", "--disable-sync");
    opts.env = { HOME: data, CFFIXED_USER_HOME: data, YUKON_FRAME_TAP: "" };
    if (revoke) Object.assign(opts.env, { YUKON_TEST_INPUT: "1", YUKON_TEST_RENDER_HIDDEN: "1" });
    const socket = join(data, "YukonControl.sock");
    const client = revoke ? buildRevokeClient(socket, data) : buildCheckClient(socket, data);
    const seeded = seedControlApproval(data, client);
    const deadline = Date.now() + (revoke ? 60000 : 25000);
    const grant = { ...seeded, until: deadline / 1000 };
    const path = join(data, APPROVALS_NAME);
    writeFileSync(path, JSON.stringify([grant]));
    const approval = revoke ? { path, grant } : undefined;
    app = await launch(bundle, opts);
    await until(() => existsSync(socket), "control socket", 8000);
    const disconnectMs = await handshake(client, deadline, approval);
    await handshake(client, undefined, approval);
    assert.equal((await app.quit()).how, "quit");
    delete opts.session;
    app = await launch(bundle, opts);
    await until(() => existsSync(socket), "control socket", 8000);
    await handshake(client, undefined, approval);
    if (revoke) {
      assert.ok(Date.now() < deadline, "revocation cannot be distinguished from expiry");
      assert.deepEqual(JSON.parse(readFileSync(path, "utf8")), []);
    }
    assert.equal((await app.quit()).how, "quit");
    const reason = revoke ? { revoked: true, disconnectMs } : { expired: true };
    return { allowed: true, ...reason, closed: true, refused: true, refusedAfterRestart: true };
  }, async () => {
    try {
      if (app && !app.exited) await app.quit();
    } finally {
      if (!app || app.exited) rmSync(data, { recursive: true, force: true });
      assert.ok(forgetAppsChecked([bundle]).ok);
    }
  });
}

if (process.argv[1] === import.meta.filename) {
  if (process.argv[2] === "--run" && (process.argv.length === 3 || (process.argv.length === 4 && process.argv[3] === "--revoke"))) {
    console.log(JSON.stringify(await run(process.argv[3] === "--revoke")));
  } else {
    console.error("node scripts/verification/control-expiry.mjs --run [--revoke]");
    process.exitCode = 2;
  }
}
