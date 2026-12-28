import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import {
  closeSync, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readlinkSync,
  readSync, realpathSync, renameSync, rmSync, writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { engineCommandLine, madeUpLogin, saveLogin, signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { assertEngine, assertMetadata, checkForm, loginHandler } from "./passwords.mjs";
import { buildPath } from "./scenario.mjs";

const name = "Yukon.app";
const file = "Yukon-build.json";
const read = path => JSON.parse(readFileSync(path, "utf8"));
const image = path => path.endsWith(".dmg");
const settings = { browserTheme: "carbon", appearance: "dark", language: "ru" };
const updated = { ...settings, browserTheme: "canoe", appearance: "light" };
const user = "Тестовый профиль";
const pin = "https://pinned.example/";
const background = "Wallpapers/ink.media";

function sha(path) {
  const fd = openSync(path, "r");
  try {
    const hash = createHash("sha256");
    const data = Buffer.allocUnsafe(1024 * 1024);
    for (let n; (n = readSync(fd, data)) > 0;) hash.update(data.subarray(0, n));
    return hash.digest("hex");
  } finally {
    closeSync(fd);
  }
}

export function treeDigest(dir) {
  const hash = createHash("sha256");
  const root = lstatSync(dir);
  assert.ok(root.isDirectory());
  hash.update(String(root.mode));
  for (const entry of readdirSync(dir).sort()) {
    const path = join(dir, entry);
    const stat = lstatSync(path);
    const content = stat.isDirectory() ? treeDigest(path) : stat.isSymbolicLink() ? readlinkSync(path) : stat.isFile() ? sha(path) : null;
    hash.update(JSON.stringify([entry, stat.mode, content]));
  }
  return hash.digest("hex");
}

export function checkReceipt(receipt, installed) {
  assert.equal(receipt.platform, "mac-arm64");
  assert.match(receipt.version, /^\d+\.\d+\.\d+$/);
  assert.match(receipt.build, /^[1-9]\d*$/);
  for (const key of ["embeddedEngineSha256", "executableSha256"]) assert.match(receipt[key], /^[a-f\d]{64}$/);
  for (const key of ["platform", "version", "build", "embeddedEngineSha256", "executableSha256"]) {
    assert.equal(installed[key], receipt[key], key);
  }
}

export function ensureUpgrade(old, next) {
  assert.ok(BigInt(next.build) > BigInt(old.build), "Use two increasing build numbers");
  assert.notEqual(old.executableSha256, next.executableSha256, "Expected a new executable");
}

function verifyBundle(app, receipt) {
  assert.equal(realpathSync(app), app);
  assert.equal(signatureProblem(signatureOf(app)), null);
  execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", app]);
  const content = join(app, "Contents");
  const field = key => execFileSync("/usr/bin/plutil", ["-extract", key, "raw", join(content, "Info.plist")], { encoding: "utf8" }).trim();
  assert.equal(field("CFBundleIdentifier"), "dev.yukon.browser");
  assert.equal(field("CFBundleExecutable"), "yukon");
  const executable = join(content, "MacOS/yukon");
  const engine = join(content, "Frameworks/Chromium Framework.framework/Chromium Framework");
  for (const path of [executable, engine]) {
    assert.ok(realpathSync(path).startsWith(content + "/"));
    execFileSync("/usr/bin/lipo", [path, "-verify_arch", "arm64"]);
  }
  checkReceipt(receipt, {
    platform: "mac-arm64", build: field("CFBundleVersion"), version: field("CFBundleShortVersionString"),
    executableSha256: sha(executable), embeddedEngineSha256: sha(engine),
  });
}

function source(input) {
  const path = realpathSync(resolve(input));
  const dir = image(path) ? dirname(path) : path;
  const receipt = read(join(dir, file));
  const bundle = buildPath(dir);
  if (image(path)) {
    const rows = readFileSync(join(dir, "SHA256SUMS"), "utf8").split("\n");
    for (const item of [path, join(dir, file)]) {
      assert.ok(rows.includes(sha(item) + "  " + basename(item)), "Disk image or receipt checksum mismatch");
    }
    execFileSync("/usr/bin/codesign", ["--verify", "--strict", path]);
    execFileSync("/usr/bin/hdiutil", ["verify", "-quiet", path]);
  } else verifyBundle(bundle, receipt);
  return { path, receipt, bundle };
}

function stage(src, root, target) {
  if (image(src.path)) {
    const mount = join(root, "volume");
    mkdirSync(mount, { recursive: true });
    execFileSync("/usr/bin/hdiutil", ["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mount, src.path]);
    try {
      assert.equal(readlinkSync(join(mount, "Applications")), "/Applications");
      const bundle = join(mount, name);
      verifyBundle(bundle, src.receipt);
      execFileSync("/usr/bin/ditto", [bundle, target]);
    } finally {
      execFileSync("/usr/bin/hdiutil", ["detach", mount]);
    }
  } else cloneTree(src.bundle, target);
  verifyBundle(target, src.receipt);
}

export function options(root, step) {
  assert.ok(["clean", "seed", "upgrade", "reinstall", "rollback"].includes(step));
  const data = join(root, step === "clean" ? "empty" : "d");
  const opts = {
    data, log: join(root, step + ".log"), test: { keychain: "file" },
    env: { HOME: data, CFFIXED_USER_HOME: data, YUKON_FRAME_TAP: "", YUKON_TEST_RENDER_HIDDEN: "1" },
    instance: { syncFolder: join(data, "Sync"), downloadsDir: join(data, "Downloads"), cliHome: join(data, "CLI") },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"],
  };
  if (step === "seed") {
    opts.onboarded = true;
    opts.files = { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } };
    opts.session = session({
      profiles: [{ name: user, passwordManager: "yukon" }], windows: [{ activeTabIds: { default: "start" } }],
      tabs: [{ id: "pin", url: pin, pinned: true, pinnedUrl: pin, pinnedAsRow: true, unloaded: true }, { id: "start", url: "about:blank" }],
      settings: {
        ...settings, restoreSession: true, cliControl: true, searchSuggestions: false,
        warnBeforeQuitting: false, warnBeforeClosingWindow: false,
      },
    });
  }
  return opts;
}

export function verifyState(expected, state) {
  assert.equal(state.user, expected.user);
  assert.deepEqual(state.bookmark, expected.bookmark);
  assert.deepEqual(state.settings, expected.settings);
}

async function checkState(ctl, expected) {
  verifyState(expected, {
    user: (await ctl.must("profiles.list")).find(p => p.id === "default")?.name,
    settings: await ctl.must("settings.get", { keys: Object.keys(settings) }),
    bookmark: await ctl.must("bookmarks.get", { id: expected.bookmark.id }),
  });
  assert.equal((await ctl.must("tabs.list")).filter(t => t.pinned && t.url === pin).length, 1);
}

export function copyProfile(source, target) {
  assert.equal(realpathSync(source), source);
  assert.equal(lstatSync(target, { throwIfNoEntry: false }), undefined);
  const snapshot = treeDigest(source);
  execFileSync("/bin/cp", ["-Rc", "-p", source, target]);
  assert.equal(treeDigest(target), snapshot);
  return snapshot;
}

async function credentials(step, app, ctl, login) {
  const profile = "default";
  const origin = "http://" + login.host;
  const url = origin + login.route;
  const rows = () => ctl.must("passwords.list", { profile });
  if (step === "reinstall") return assert.equal((await rows()).length, 0);
  if (step === "seed") {
    assert.equal((await rows()).length, 0);
    const win = await ctl.must("windows.create", { url, profile });
    await until(async () => (await app.targets()).some(t => t.url === url && t.title === "Yukon"), "seed form");
    await saveLogin(app, url, login.known);
    await until(async () => (await rows()).length === 1, "save login");
    assert.ok((await ctl.must("windows.close", { window: win.id })).ok);
  }
  assertMetadata(await rows(), origin, login.known);
  if (step === "seed") return;
  await checkForm(app, ctl.must.bind(ctl), profile, url, login, true);
  if (step === "upgrade") {
    const removed = await ctl.must("passwords.remove", { profile, origin, username: login.known.username });
    assert.ok(removed.ok && !(await rows()).length);
  }
}

function removeLocks(data) {
  const location = join(data, "Chromium");
  assert.equal(realpathSync(location), location);
  for (const item of readdirSync(location)) {
    if (item.startsWith("Singleton") || item === "yukon-profile-owner") rmSync(join(location, item));
  }
}

async function run(previous, candidate) {
  assert.equal(process.platform, "darwin");
  const old = source(previous);
  const next = candidate ? source(candidate) : old;
  if (candidate) ensureUpgrade(old.receipt, next.receipt);
  const root = mkdtempSync(join(realpathSync(homedir()), ".yu-i-"));
  assert.equal(lstatSync(root).mode & 0o777, 0o700);
  const bundle = join(root, "Applications", name);
  const saved = join(root, "saved");
  const data = join(root, "d");
  const backup = join(saved, "d");
  const fresh = join(root, name);
  const login = { route: "/restore", known: madeUpLogin(), confirmed: 0 };
  const server = createServer(loginHandler(login));
  let app, expected, wallpaper;
  const forget = () => {
    if (!app) return;
    assert.ok(app.exited);
    const { failures } = forgetAppsChecked([bundle], { installed: join(root, "unused.app") });
    app = undefined;
    assert.deepEqual(failures, []);
  };
  const start = async (step, receipt) => {
    verifyBundle(bundle, receipt);
    const opts = options(root, step);
    if (step === "clean") assert.ok(!existsSync(opts.data));
    if (step === "seed") {
      mkdirSync(join(data, "Wallpapers"), { recursive: true });
      writeGpuiAccess(data);
      writeFileSync(join(data, background), readFileSync(new URL("../../crates/yukon-ui/assets/themes/tide.gif", import.meta.url)), { flag: "wx" });
      wallpaper = sha(join(data, background));
    }
    app = await launch(bundle, opts);
    let ctl;
    await withCleanup(async () => {
      assertEngine(await engineCommandLine(app), opts.data);
      if (step === "clean") return;
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
      if (step === "seed") {
        const title = randomUUID();
        const parent = (await ctl.must("bookmarks.addFolder", { title: "Путешествия" })).id;
        const bookmark = await ctl.must("bookmarks.add", { parent, title, url: "https://trip.example/" + title });
        assert.ok(parent && bookmark.id && bookmark.title === title && bookmark.parent === parent);
        expected = { bookmark, settings, user };
      }
      await checkState(ctl, { ...expected, settings: step === "reinstall" ? updated : settings });
      await credentials(step, app, ctl, login);
      if (step === "upgrade") {
        await ctl.must("settings.set", { values: updated });
        await checkState(ctl, { ...expected, settings: updated });
      }
    }, async () => {
      ctl?.close();
      if (!app.exited) assert.equal((await app.quit()).how, "quit");
      assert.ok(app.exited);
    });
    if (step !== "clean") {
      assert.equal(sha(join(data, background)), wallpaper);
      assert.equal(read(join(data, "onboarding.json")).completedAt, 1);
    }
    console.log(JSON.stringify({ step, build: receipt.build, checked: true }));
  };
  await withCleanup(async () => {
    await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
    login.host = "127.0.0.1:" + server.address().port;
    mkdirSync(dirname(bundle));
    mkdirSync(saved);
    stage(next, root, fresh);
    cloneTree(fresh, bundle);
    await start("clean", next.receipt);
    forget();
    rmSync(bundle, { recursive: true });
    if (candidate) stage(old, root, bundle);
    else cloneTree(fresh, bundle);
    await start("seed", old.receipt);
    forget();
    cloneTree(bundle, join(saved, name));
    writeFileSync(join(saved, file), JSON.stringify(old.receipt), { flag: "wx" });
    const snapshot = copyProfile(data, backup);
    renameSync(bundle, join(root, "previous.app"));
    cloneTree(fresh, bundle);
    await start("upgrade", next.receipt);
    const current = treeDigest(data);
    assert.notEqual(current, snapshot);
    forget();
    rmSync(bundle, { recursive: true });
    assert.ok(!existsSync(bundle));
    assert.equal(treeDigest(data), current);
    cloneTree(fresh, bundle);
    await start("reinstall", next.receipt);
    forget();
    assert.equal(treeDigest(backup), snapshot);
    const original = read(join(saved, file));
    assert.deepEqual(original, old.receipt);
    verifyBundle(join(saved, name), original);
    renameSync(data, join(root, "new-data"));
    renameSync(bundle, join(root, "new.app"));
    cloneTree(join(saved, name), bundle);
    assert.equal(copyProfile(backup, data), snapshot);
    removeLocks(data);
    await start("rollback", original);
    assert.equal(login.confirmed, 2);
  }, async () => {
    server.close();
    if (app && !app.exited) await app.quit();
    assert.ok(!app || app.exited);
    try {
      forget();
    } finally {
      const volume = lstatSync(join(root, "volume"), { throwIfNoEntry: false });
      assert.ok(!volume || volume.dev === lstatSync(root).dev, "Test image is still mounted");
      rmSync(root, { recursive: true, force: true });
    }
  });
  assert.ok(!existsSync(root));
  console.log(JSON.stringify({ complete: true, launches: 5, logins: login.confirmed, removed: true, distinctBuilds: Boolean(candidate), dmg: image(next.path) }));
}

if (process.argv[1] === import.meta.filename) {
  const [mode, previous, candidate, ...rest] = process.argv.slice(2);
  assert.ok(previous && !rest.length && ((mode === "--rehearse" && !candidate) || (mode === "--run" && candidate)),
    "node scripts/verification/install-cycle.mjs --run <old-build-dir> <new-build-dir-or-dmg>");
  await run(previous, candidate);
}
