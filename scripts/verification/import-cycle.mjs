import assert from "node:assert/strict";
import { hash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { engineCommandLine, signatureOf, signatureProblem } from "../../.agents/skills/release/scripts/lib/saved-login.mjs";
import { GpuiControl, writeGpuiAccess } from "../benchmarks/desktop/gpui-driver.mjs";
import { readPlist } from "../benchmarks/desktop/speedometer.mjs";
import { cloneTree } from "../benchmarks/desktop/template-cache.mjs";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { launch, session, sleep, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { assertEngine } from "./passwords.mjs";
import { buildPath } from "./scenario.mjs";
import { layout } from "./sync-profiles.mjs";

const localTitle = "Моя закладка";
const firefox = {
  id: "f",
  name: "Firefox",
  resume: "https://a.example/",
  folder: "Profiles/abcd1234.default-release",
  files: ["places.sqlite", "places.sqlite-wal", "sessionstore-backups/recovery.jsonlz4"],
  config: ["profiles.ini", "[Profile0]\nName=Yukon QA\nIsRelative=1\nPath=Profiles/abcd1234.default-release\nDefault=1\n"],
  bookmarks: {
    bar: [["Mozilla", "https://www.mozilla.example/"], ["Dev & Docs", [["MDN", "https://developer.mozilla.example/docs"]]]],
    other: [["Bookmarks Menu", [["Never visited", "https://bookmarked-never-visited.example/"]]], ["WAL bookmark", "https://in-wal.example/"]],
  },
  pin: "https://www.mozilla.example/",
  windows: [["about:blank", "https://a.example/"], ["https://second.example/"]],
  group: ["Shopping", "orange", false, ["https://a.example/"]],
  history: [
    ["https://in-wal.example/", "Only in WAL", 1, 1788220800000],
    ["https://developer.mozilla.example/docs", "MDN Docs", 4, 1788220750000],
    ["https://www.mozilla.example/", "Mozilla", 10, 1788220700000],
    ["https://tagged.example/", "Tagged", 1, 1788220400000],
  ],
};

const chrome = {
  id: "c",
  name: "Google/Chrome",
  folder: "Default",
  files: ["Bookmarks", "AccountBookmarks", "History", "Sessions/Session_13432694400000000", "Sessions/Tabs_13432694400000000"],
  config: ["Local State", JSON.stringify({ profile: { info_cache: { Default: { name: "Yukon QA" } }, last_used: "Default" } })],
  bookmarks: {
    bar: [
      ["Yukon", "https://yukon.example/"],
      ["Dev", [["Swift Forums", "https://forums.swift.example/"], ["Docs", [["SQLite — Docs", "https://sqlite.example/docs.html"]]]]],
      ["From account", "https://account.example/"],
    ],
    other: [["Café ☕", "https://cafe.example/menu?a=1&b=2"], ["Mobile bookmarks", [["Phone link", "https://phone.example/"]]]],
  },
  pin: "https://mail.example.com/",
  windows: [
    ["about:blank", "https://c.example.com/", "https://news.example.com/", "https://docs.example.com/"],
    ["https://second.example.com/"],
  ],
  group: ["Research", "green", true, ["https://docs.example.com/"]],
  history: [
    ["https://newest.example/", "Newest", 42, 1788220800000],
    ...Array.from({ length: 2500 }, (_, i) => [
      "https://site" + (i % 97) + ".example/page/" + i, "Page " + i, i % 7 + 1, 1788220740000 - i * 60000,
    ]),
    ["https://no-title.example/", "", 1, 1756684800000],
  ],
};

const vivaldi = { ...chrome, id: "v", name: "Vivaldi", source: chrome.name };
const fixtures = [firefox, chrome, vivaldi];

export function prepareSource(home, name) {
  const fixture = fixtures.find(item => item.name === name);
  assert.ok(fixture, "Only repository fixtures are supported");
  const support = "Library/Application Support";
  const browser = join(home, support, fixture.name);
  const origin = join(import.meta.dirname, "../../packages/import/fixtures/home", support, fixture.source ?? fixture.name);
  mkdirSync(home, { mode: 0o700 });
  mkdirSync(browser, { recursive: true });
  const [file, contents] = fixture.config;
  const config = join(browser, file);
  writeFileSync(config, contents, { flag: "wx" });
  const inputs = [config];
  for (const entry of fixture.files) {
    const source = join(origin, fixture.folder, entry);
    assert.equal(realpathSync(source), source);
    const to = join(browser, fixture.folder, entry);
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(source, to);
    inputs.push(to);
  }
  const digest = () => inputs.map(file => hash("sha256", readFileSync(file)));
  const before = digest();
  return () => assert.deepEqual(digest(), before, fixture.name + " source changed");
}

export function options(data, home, first) {
  const opts = {
    data, test: { keychain: "file" },
    instance: { syncFolder: join(data, "Sync"), cliHome: join(data, "CLI"), downloadsDir: join(data, "Downloads") },
    args: ["--disable-background-networking", "--disable-sync", "--use-mock-keychain", "--host-resolver-rules=MAP * ~NOTFOUND",
      "--proxy-server=http://127.0.0.1:1", "--disable-quic"],
    env: { HOME: home, CFFIXED_USER_HOME: home, YUKON_TEST_INPUT: "1", YUKON_TEST_RENDER_HIDDEN: "1", YUKON_FRAME_TAP: "" },
  };
  if (first) {
    opts.onboarded = true;
    opts.files = { "telemetry.json": { sharing: false, installId: null, decidedAt: 1, askDoneAt: 1 } };
    opts.session = session({
      profiles: ["Yukon Test"], windows: [{ id: "w1", frame: [20, 40, 1360, 852] }],
      tabs: [{ id: "one", url: "about:blank", title: "Yukon" }],
      settings: {
        restoreSession: true, cliControl: true, warnBeforeQuitting: false, warnBeforeClosingWindow: false,
        language: "en", searchSuggestions: false, browserTheme: "lagoon", appearance: "light",
      },
    });
  }
  return opts;
}

export async function checkHistory(ctl, expected) {
  let offset = 0;
  do {
    const page = await ctl.must("history.search", { offset, limit: 500 });
    assert.equal(page.truncated, false, page.reason);
    if (page.nextOffset === null || page.total !== null) assert.equal(page.total, expected.length, "Unexpected history size");
    assert.ok(page.items.length > 0);
    for (const { url, title, visits, lastVisit } of page.items) {
      assert.deepEqual([url, title, visits, lastVisit], expected[offset], "History item " + offset);
      offset++;
    }
    assert.equal(page.nextOffset, offset < expected.length ? offset : null);
  } while (offset < expected.length);
}

const treeOf = ctl => ctl.must("bookmarks.tree", { depth: 7 });

async function checkProfile(ctl, fixture, edited) {
  const tree = await treeOf(ctl);
  const expected = structuredClone(fixture.bookmarks);
  if (edited) expected.bar[0][0] = localTitle;
  assert.deepEqual(layout(tree), expected);
  const tabs = await ctl.must("tabs.list");
  const windows = [...new Set(tabs.map(t => t.window))].sort((a, b) => Number(b === "w1") - Number(a === "w1"));
  assert.equal(windows.length, fixture.windows.length);
  for (const [i, window] of windows.entries()) {
    const here = tabs.filter(t => t.window === window);
    assert.deepEqual(here.filter(t => t.pinned).map(t => [t.pinned, t.url, t.pinnedUrl]), [["tile", fixture.pin, fixture.pin]]);
    assert.deepEqual(here.filter(t => !t.pinned).map(t => t.url), fixture.windows[i]);
  }
  const groups = await ctl.must("tabGroups.list");
  assert.equal(groups.total, 1);
  const [group] = groups.items;
  assert.equal(group.windowId, windows[0]);
  assert.deepEqual([group.title, group.color, group.collapsed, group.tabs.map(t => t.url)], fixture.group);
  assert.deepEqual(tabs.filter(t => t.group === group.id).map(t => t.id), group.tabIds);
  await checkHistory(ctl, fixture.history);
  return { tree, tabs: tabs.map(t => [t.id, t.window, t.group]).sort(), group: group.id };
}

async function waitForWindow(ctl, category, open = true) {
  await until(async () => {
    const { windows } = await ctl.must("debug.windows");
    const matching = windows.filter(w => w.category === category);
    return open ? matching.some(w => w.first_frame_drawn) : matching.length === 0;
  }, category + (open ? " open" : " closed"), 10000, 100);
}

async function importOnce(ctl, fixture, previous) {
  const input = (window, ...actions) => ctl.must("input", { window, actions });
  const click = (window, x, y) => input(window, { type: "move", x, y }, { type: "click", x, y });
  if (!previous) {
    await input("w1", { type: "key", key: "cmd-," });
    await waitForWindow(ctl, "settings");
    await input("settings", { type: "click", x: 79, y: 115 }, { type: "text", text: "Import from another browser" });
    await sleep(850);
  }
  await click("settings", 827, 487);
  await waitForWindow(ctl, "import");
  await sleep(750);
  await click("import", 578, 574);
  console.log(fixture.name, previous ? "reimport" : "import");
  await until(async () => {
    const tree = await treeOf(ctl);
    return tree.other.children.length === 2
      && (await ctl.must("history.search", { limit: 1, offset: fixture.history.length - 1 })).total === fixture.history.length;
  }, fixture.name + " bookmark and history import", 20000, 150);
  await until(async () => {
    const tabs = await ctl.must("tabs.list");
    return fixture.windows.every(urls => urls.every(url => tabs.some(tab => tab.url === url)));
  }, fixture.name + " restored window tabs", 15000, 100);
  const resume = previous && fixture.resume;
  await sleep(1100);
  await click("import", resume ? 95 : 578, 574);
  await waitForWindow(ctl, "import", false);
  if (resume) {
    const target = (await ctl.must("tabs.list")).find(t => t.window === "w1" && t.url === resume);
    assert.ok(target, "Expected to reuse the previously selected tab");
    await until(async () => (await ctl.must("windows.get", { window: "w1" })).activeTab === target.id,
      "resume the selected tab in the original window", 5000, 100);
  }
  const state = await checkProfile(ctl, fixture, !!previous);
  if (previous) {
    const edited = structuredClone(previous);
    edited.tree.bar.children[0].title = localTitle;
    assert.deepEqual(state, edited, "Unchanged bookmarks, tabs and groups must retain their IDs");
  }
  return state;
}

async function exercise(root, open, fixture) {
  const data = join(root, fixture.id);
  const home = data + "-home";
  const checkSource = prepareSource(home, fixture.name);
  mkdirSync(data, { mode: 0o700 });
  writeGpuiAccess(data);
  let result;
  for (const first of [true, false]) {
    assert.equal(existsSync(join(data, "session.json")), !first);
    const app = await open(options(data, home, first));
    let ctl;
    await withCleanup(async () => {
      assertEngine(await engineCommandLine(app), data);
      ctl = await GpuiControl.open(data, { alive: () => !app.exited, timeoutMs: 30000 });
      await waitForWindow(ctl, "main");
      if (first) {
        const initial = await importOnce(ctl, fixture);
        checkSource();
        await ctl.must("bookmarks.update", { id: initial.tree.bar.children[0].id, title: localTitle });
        const url = fixture.history[0][0];
        await ctl.must("history.remove", { urls: [url] });
        await until(async () => (await ctl.must("history.search", { query: url })).total === 0, "history deletion", 5000, 100);
        result = await importOnce(ctl, fixture, initial);
      } else {
        assert.deepEqual(await checkProfile(ctl, fixture, true), result, "Restored profile differs after restart");
      }
      checkSource();
    }, async () => {
      ctl?.close();
      assert.equal((await app.quit()).how, "quit");
      assert.ok(app.exited);
    });
  }
  console.log(fixture.name, "import, local edits, reimport, restart OK,", fixture.history.length, "history entries");
}

if (process.argv[1] === import.meta.filename) {
  assert.deepEqual(process.argv.slice(2), ["--run"], "Use node scripts/verification/import-cycle.mjs --run");
  assert.equal(process.platform, "darwin");
  const source = buildPath();
  assert.equal(realpathSync(source), source);
  assert.equal(signatureProblem(signatureOf(source)), null);
  const root = mkdtempSync(join(realpathSync(homedir()), ".yu-im-"));
  const bundle = join(root, "Yukon.app");
  let active;
  const open = async opts => {
    active = await launch(bundle, opts);
    return active;
  };
  await withCleanup(async () => {
    assert.equal(statSync(root).mode & 0o777, 0o700);
    cloneTree(source, bundle);
    assert.equal(signatureProblem(signatureOf(bundle)), null);
    console.log("Yukon build", readPlist(join(bundle, "Contents/Info.plist")).CFBundleVersion);
    for (const fixture of fixtures) await exercise(root, open, fixture);
  }, async () => {
    assert.ok(!active || active.exited, "Test copy is still running, keeping " + root);
    const ok = !existsSync(bundle) || forgetAppsChecked([bundle]).ok;
    rmSync(root, { recursive: true, force: true });
    assert.ok(ok, "LaunchServices cleanup failed");
  });
}
