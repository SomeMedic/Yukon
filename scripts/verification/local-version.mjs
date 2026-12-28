import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { launch, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { recoveryOptions } from "./plugin-recovery.mjs";
import { buildPath } from "./scenario.mjs";

export function localVersion(plist, receipt) {
  assert.ok(!plist.SUFeedURL && !plist.SUPublicEDKey, "Requires a local package without Sparkle credentials");
  const version = plist.CFBundleShortVersionString, build = plist.CFBundleVersion;
  assert.match(version, /^\d+\.\d+\.\d+$/);
  assert.match(build, /^\d+$/);
  assert.equal(receipt.version, version);
  assert.equal(receipt.build, build);
  return { version, build };
}

export function assertManual(updates, requests) {
  assert.equal(updates.buildConfigured, false);
  assert.equal(updates.startsOnLaunch, false);
  assert.equal(updates.started, false);
  assert.equal(updates.backendStart, null);
  assert.equal(updates.canCheck, undefined);
  assert.equal(updates.channel, undefined);
  assert.equal(requests, 0);
}

async function inspect(app, ctl, dir) {
  await sleep(900);
  const before = app.windows();
  await ctl.must("input", { window: "w1", actions: [{ type: "key", key: "cmd-," }] });
  await sleep(1100);
  await ctl.must("input", { window: "settings", actions: [{ type: "scroll", x: 558, y: 508, dy: -3200 }] });
  await sleep(800);
  const added = app.windows().filter(id => !before.includes(id));
  assert.equal(added.length, 1);
  const [id] = added;
  assert.ok(Number.isSafeInteger(id) && id > 0 && app.stillOwned() && app.windows().includes(id));
  execFileSync("/usr/sbin/screencapture", ["-x", "-o", "-l" + id, join(dir, "version.png")], { timeout: 8000 });
}

async function run(dir) {
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  assert.equal(signatureProblem(signatureOf(source)), null);
  const plist = JSON.parse(execFileSync("plutil", ["-convert", "json", "-o", "-", join(source, "Contents/Info.plist")]));
  const receipt = JSON.parse(readFileSync(join(dirname(source), "Yukon-build.json"), "utf8"));
  const identity = localVersion(plist, receipt);
  mkdirSync(dir, { mode: 0o700 });
  const root = mkdtempSync(join(realpathSync(homedir()), ".yu-lv-"));
  const data = join(root, "d");
  const bundle = join(root, "Yukon.app");
  let app, ctl, requests = 0;
  const server = createServer((_, res) => {
    requests++;
    res.writeHead(404).end();
  });
  await withCleanup(async () => {
    assert.equal(statSync(root).mode & 0o777, 0o700);
    cloneTree(source, bundle);
    assert.equal(signatureProblem(signatureOf(bundle)), null);
    mkdirSync(data, { mode: 0o700 });
    writeGpuiAccess(data);
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const opts = recoveryOptions(data, "enabled");
    opts.env.YUKON_UPDATE_FEED = "http://127.0.0.1:" + server.address().port + "/appcast.xml";
    opts.args.push("--disable-quic", "--proxy-server=http://127.0.0.1:9");
    app = await launch(bundle, opts);
    ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
    const status = async () => (await ctl.must("features.status")).updates;
    const initial = await status();
    console.log(JSON.stringify({ ...identity, initial }));
    await inspect(app, ctl, dir);
    const menu = await ctl.must("menus.bar");
    const check = menu.flatMap(row => row.submenu ?? []).find(item => item.command === "checkForUpdates");
    assert.ok(check);
    await assert.rejects(
      ctl.must("menus.runBar", { path: check.path, ref: check.ref, window: "w1" }),
      /isn't an editing or window item/,
    );
    await sleep(14000);
    const after = await status();
    console.log(JSON.stringify({ after, requests }));
    assertManual(initial, requests);
    assertManual(after, requests);
    ctl.close();
    ctl = undefined;
    assert.equal((await app.quit()).how, "quit");
    assert.ok(app.exited);
    assert.equal(requests, 0);
  }, async () => {
    ctl?.close();
    if (app && !app.exited) await app.quit();
    server.close();
    if (!app || app.exited) {
      const forgotten = !existsSync(bundle) || forgetAppsChecked([bundle]).ok;
      rmSync(root, { recursive: true, force: true });
      assert.ok(forgotten);
    }
  });
  assert.ok(!existsSync(root));
  console.log(JSON.stringify({ complete: true, removed: true, requests }));
}

if (process.argv[1] === import.meta.filename) {
  assert.ok(process.argv.length === 4 && process.argv[2] === "--run", "node scripts/verification/local-version.mjs --run <new-output-dir>");
  await run(resolve(process.argv[3]));
}
