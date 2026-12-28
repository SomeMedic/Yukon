import assert from "node:assert/strict";
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { basename, dirname, join } from "node:path";
import { engineCommandLine, madeUpLogin, saveLogin, signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { assertEngine, assertMetadata, checkForm, loginHandler } from "./passwords.mjs";
import { buildPath } from "./scenario.mjs";

const names = { A: 301, B: 319, C: 346 };
const site = (id) => "https://" + id + ".example/";
const url = (id) => ({ title: id, url: site(id) });
const pinned = ["mail", "hikes", "river"];
const group = "Маршрут";
const folder = "Карты";
const carbon = { browserTheme: "carbon", appearance: "dark", bookmarksBar: "newTab", newTabUrl: site("start") };
const canoe = { browserTheme: "canoe", appearance: "light", bookmarksBar: "always", newTabUrl: "" };

export function options(root, name, first) {
  assert.ok(Object.hasOwn(names, name));
  const data = join(root, name);
  const opts = {
    data, test: { keychain: "file" },
    instance: { syncFolder: join(root, "Shared"), cliHome: join(data, "CLI") },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"],
    env: { HOME: data, CFFIXED_USER_HOME: data, YUKON_TEST_INPUT: "1", YUKON_TEST_RENDER_HIDDEN: "1", YUKON_FRAME_TAP: "" },
  };
  if (first) {
    opts.onboarded = true;
    opts.files = { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } };
    const pins = name === "A" ? pinned.map((id) => ({
      id, ...url(id), pinned: id === "mail", pinnedAsRow: id === "mail", pinnedUrl: site(id), unloaded: true,
    })) : [];
    opts.session = session({
      profiles: [{ name: "Personal", passwordManager: "yukon" }],
      windows: [{ id: "w1", activeTabIds: { default: "start" } }],
      tabs: [...pins, { id: "start", url: "about:blank" }],
      groups: pins.length ? [{
        id: "places", windowId: "w1", profileId: "default", name: group, color: "green",
        collapsed: false, pinned: true, tabIds: pinned.slice(1), createdAt: 1,
      }] : [],
      settings: {
        restoreSession: true, cliControl: true, warnBeforeQuitting: false, warnBeforeClosingWindow: false,
        language: "ru", searchSuggestions: false, sidebarWidth: names[name],
      },
    });
  }
  return opts;
}

async function ready(ctl, root) {
  const status = await until(async () => {
    const state = await ctl.must("sync.status");
    if (["stalled", "locked", "unavailable"].includes(state.status)) throw new Error("sync " + state.status);
    return state.status === "updated" && state;
  }, "sync up to date", 30000, 120);
  assert.equal(status.folder, join(root, "Shared"));
  assert.equal(status.profiles.default.enabled, true);
  return status;
}

async function sync(ctl, root) {
  await ctl.must("sync.now");
  return ready(ctl, root);
}

async function run(root, bundle, name, first, action) {
  const opts = options(root, name, first);
  assert.equal(realpathSync(opts.data), opts.data);
  assert.equal(existsSync(join(opts.data, "session.json")), !first);
  const wallpapers = join(opts.data, "Wallpapers");
  const custom = join(wallpapers, "ink.media");
  const background = name === "C" ? null : readFileSync(new URL(
    "../../crates/yukon-ui/assets/themes/" + (name === "A" ? "tide" : "paddle") + ".gif", import.meta.url,
  ));
  if (first) {
    writeGpuiAccess(opts.data);
    if (background) {
      mkdirSync(wallpapers, { mode: 0o700 });
      writeFileSync(custom, background, { flag: "wx" });
    }
  }
  const app = await launch(bundle, opts);
  let ctl;
  await withCleanup(async () => {
    assertEngine(await engineCommandLine(app), opts.data);
    ctl = await GpuiControl.open(opts.data, { alive: () => !app.exited, timeoutMs: 30000 });
    const state = await ready(ctl, root);
    for (const type of ["bookmarks", "history", "tabs", "pinned", "settings", "passwords"]) {
      if (!state.types[type]) await ctl.must("sync.setType", { type, on: true });
    }
    await sync(ctl, root);
    await action(ctl, app);
    await sync(ctl, root);
  }, async () => {
    ctl?.close();
    if (!app.exited) assert.equal((await app.quit()).how, "quit");
    assert.ok(app.exited);
  });
  if (background) assert.ok(readFileSync(custom).equals(background));
  else assert.ok(!existsSync(custom));
}

export function layout(tree) {
  assert.equal(tree.truncated, false);
  const outline = (node) => node.kind === "url" ? [node.title, node.url] : [node.title, node.children.map(outline)];
  return { bar: tree.bar.children.map(outline), other: tree.other.children.map(outline) };
}

const link = (id) => [id, site(id)];
const initial = { bar: [link("atlas"), [folder, [link("fjord")]], link("remove"), link("map")], other: [link("archive")] };
const final = { bar: [link("map"), link("sunrise"), ["Поездки", []], link("fjord")], other: [link("archive")] };

async function treeOf(ctl) {
  return ctl.must("bookmarks.tree", { depth: 6 });
}

async function check(ctl, name, expected) {
  const tree = await treeOf(ctl);
  assert.deepEqual(layout(tree), expected);
  const settings = { ...(expected === initial ? carbon : canoe), sidebarWidth: names[name] };
  assert.deepEqual(await ctl.must("settings.get", { keys: Object.keys(settings) }), settings);
  const tabs = await ctl.must("tabs.list");
  for (const id of pinned) assert.equal(tabs.filter((t) => t.url === site(id)).length, 1, id);
  assert.ok(tabs.some((t) => t.pinned && t.url === site("mail")));
  const groups = (await ctl.must("tabGroups.list")).items.filter((g) => g.title === group);
  assert.equal(groups.length, 1, JSON.stringify(await ctl.must("tabGroups.list")));
  assert.ok(groups[0].pinned);
  assert.deepEqual(groups[0].tabs.map((t) => t.url), pinned.slice(1).map(site));
  console.log(name, "bookmarks, NTP links, local geometry, theme, pins and group OK");
  return tree;
}

async function logins(ctl) {
  return ctl.must("passwords.list", { profile: "default" });
}

function checkVault(root, known) {
  const shared = join(root, "Shared");
  const files = readdirSync(shared, { recursive: true, withFileTypes: true }).filter((file) => file.isFile());
  assert.ok(files.length > 0);
  for (const file of files) {
    assert.ok(!file.name.endsWith(".media"));
    const bytes = readFileSync(join(file.parentPath, file.name));
    for (const value of [known.password, known.username, site("atlas"), site("archive")]) {
      assert.ok(!bytes.includes(value), "Unprotected fixture found in the shared folder");
    }
  }
}

async function exchange(root, bundle, login) {
  const origin = "http://" + login.host;
  const page = origin + login.route;
  await run(root, bundle, "A", true, async (ctl, app) => {
    await ctl.must("settings.set", { values: carbon });
    const tree = await treeOf(ctl);
    await ctl.must("bookmarks.add", url("atlas"));
    const parent = (await ctl.must("bookmarks.addFolder", { title: folder })).id;
    await ctl.must("bookmarks.add", { ...url("fjord"), parent });
    await ctl.must("bookmarks.add", url("remove"));
    await ctl.must("bookmarks.add", url("map"));
    await ctl.must("bookmarks.add", { ...url("archive"), parent: tree.other.id });
    await ctl.must("new_tab", { window: "w1", url: page });
    await until(async () => (await ctl.must("history.search", { query: "yukon-route" })).items.some((t) => t.url === page), "local history", 12000, 150);
    assert.equal((await logins(ctl)).length, 0);
    await saveLogin(app, page, login.known);
    await until(async () => (await logins(ctl)).length === 1, "save test login");
    assertMetadata(await logins(ctl), origin, login.known);
    await ctl.must("sync.setOpenTabs", { profile: "default", on: true });
    await check(ctl, "A", initial);
  });
  checkVault(root, login.known);
  await run(root, bundle, "B", true, async (ctl, app) => {
    const tree = await check(ctl, "B", initial);
    const history = await ctl.must("history.search", { query: "yukon-route" });
    assert.ok(history.items.some((t) => t.url === page));
    const { remoteTabs } = await ctl.must("sync.status");
    assert.ok(remoteTabs.default?.some((d) => d.tabs.some((t) => t.url === page)));
    assert.equal((await ctl.must("tabs.list")).filter((t) => t.url === page).length, 1, "one local copy of the synced tab");
    console.log("B received history, a remote tab and one local tab with All Open Tabs on");
    assertMetadata(await logins(ctl), origin, login.known);
    await checkForm(app, ctl.must.bind(ctl), "default", page, login, true);
    assert.equal(login.confirmed, 1);
    const removed = await ctl.must("passwords.remove", { profile: "default", origin, username: login.known.username });
    assert.ok(removed.ok && !(await logins(ctl)).length);
    console.log("B autofilled the synthetic login on loopback and removed it");
    const [atlas, maps, remove, map] = tree.bar.children;
    await ctl.must("bookmarks.update", { id: atlas.id, ...url("sunrise") });
    await ctl.must("bookmarks.update", { id: maps.id, title: "Поездки" });
    await ctl.must("bookmarks.move", { ids: [maps.children[0].id], parent: tree.bar.id });
    await ctl.must("bookmarks.move", { ids: [map.id], parent: tree.bar.id, index: 0 });
    await ctl.must("bookmarks.remove", { ids: [remove.id] });
    await ctl.must("settings.set", { values: canoe });
    await check(ctl, "B", final);
  });
  await run(root, bundle, "A", false, async (ctl) => {
    await check(ctl, "A", final);
    assert.equal((await logins(ctl)).length, 0);
  });
  checkVault(root, login.known);
}

async function verify(stage, root) {
  assert.equal(process.platform, "darwin");
  assert.ok(["exchange", "recover"].includes(stage));
  assert.equal(realpathSync(root), root);
  assert.equal(dirname(root), realpathSync(homedir()));
  assert.match(basename(root), /^\.yu-f-[a-zA-Z0-9]{6}$/);
  assert.equal(statSync(root).mode & 0o777, 0o700);
  const bundle = join(root, "Yukon.app");
  if (stage === "recover") {
    assert.equal(signatureProblem(signatureOf(bundle)), null);
    return withCleanup(() => run(root, bundle, "C", true, async (ctl) => {
      await check(ctl, "C", final);
      assert.equal((await logins(ctl)).length, 0);
    }), async () => assert.ok(forgetAppsChecked([bundle]).ok));
  }
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  assert.equal(signatureProblem(signatureOf(source)), null);
  assert.ok(!existsSync(bundle));
  cloneTree(source, bundle);
  assert.equal(signatureProblem(signatureOf(bundle)), null);
  const login = { route: "/yukon-route", known: madeUpLogin(), confirmed: 0 };
  const server = createServer(loginHandler(login));
  await withCleanup(async () => {
    await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
    login.host = "127.0.0.1:" + server.address().port;
    await exchange(root, bundle, login);
  }, async () => {
    server.close();
    assert.ok(forgetAppsChecked([bundle]).ok);
  });
}

if (process.argv[1] === import.meta.filename) {
  const [stage, root] = process.argv.slice(2);
  await verify(stage, root);
}
