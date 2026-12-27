import assert from "node:assert/strict";
import { existsSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { spawn } from "node:child_process";
import { homedir } from "node:os";
import { join } from "node:path";
import { APPROVALS_NAME, buildCheckClient, seedControlApproval } from "../verify-packaged-features.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";
import { options } from "./traffic.mjs";

export function accepted(reply) {
  return reply?.id === 1 && !!reply.result && !Object.hasOwn(reply, "error");
}

export function refused(reply) {
  return reply?.id === null && reply.error?.code === "refused" && !Object.hasOwn(reply, "result");
}

async function handshake(client, deadline) {
  const proc = spawn(client, ["hello"], { stdio: ["ignore", "pipe", "ignore"], timeout: deadline ? 35000 : 8000 });
  const closed = new Promise(resolve => {
    proc.once("error", () => resolve(false));
    proc.once("close", code => resolve(code === 0));
  });
  try {
    let text = "", received;
    for await (const chunk of proc.stdout.setEncoding("utf8")) {
      text += chunk;
      assert.ok(text.length < 65536, "unexpected control response");
      if (!received && text.includes("\n")) received = Date.now();
    }
    const ended = Date.now();
    assert.ok(await closed, "check client stopped unexpectedly");
    assert.ok(received, "missing handshake");
    const reply = JSON.parse(text);
    if (deadline) {
      assert.ok(accepted(reply), "missing approval");
      assert.ok(received < deadline && ended >= deadline && ended <= deadline + 5000, "unexpected disconnect time");
    } else {
      assert.ok(refused(reply), "expected explicit refusal");
    }
  } finally {
    if (proc.exitCode === null && !proc.signalCode) proc.kill();
    await closed;
  }
}

async function run() {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const data = mkdtempSync(join(homedir(), ".yu-grant-"));
  let app;
  await withCleanup(async () => {
    const opts = options(data, "about:blank");
    opts.test.controlDoorbell = "1";
    opts.session.settings.cliControl = true;
    opts.session.settings.cliPrivateWindows = false;
    opts.session.settings.searchSuggestions = false;
    opts.instance.cliHome = join(data, "CLI");
    opts.args.push("--disable-background-networking", "--disable-sync");
    opts.env = { HOME: data, CFFIXED_USER_HOME: data };
    const socket = join(data, "YukonControl.sock");
    const client = buildCheckClient(socket, data);
    const grant = seedControlApproval(data, client);
    const deadline = Date.now() + 25000;
    writeFileSync(join(data, APPROVALS_NAME), JSON.stringify([{ ...grant, until: deadline / 1000 }]));
    app = await launch(bundle, opts);
    await until(() => existsSync(socket), "control socket", 8000);
    await handshake(client, deadline);
    await handshake(client);
    assert.equal((await app.quit()).how, "quit");
    delete opts.session;
    app = await launch(bundle, opts);
    await until(() => existsSync(socket), "control socket", 8000);
    await handshake(client);
    assert.equal((await app.quit()).how, "quit");
    console.log(JSON.stringify({ allowed: true, expired: true, closed: true, refused: true, refusedAfterRestart: true }));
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
  if (process.argv.length === 3 && process.argv[2] === "--run") await run();
  else {
    console.error("node scripts/verification/control-expiry.mjs --run");
    process.exitCode = 2;
  }
}
