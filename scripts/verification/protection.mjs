import assert from "node:assert/strict";
import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { once } from "node:events";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { until } from "../benchmarks/desktop/vitals/instance.mjs";
import { devtools, launch, UBO_ID, withCleanup } from "../lib/instance.mjs";
import { forgetAppsChecked } from "../lib/launchservices.mjs";
import { buildPath } from "./scenario.mjs";
import { listDigest, refresh } from "./protection-update.mjs";
import { options } from "./traffic.mjs";

export const required = ["curben-phishing", "urlhaus-1", "ublock-badware"];

export function probePhishing(rules, match) {
  let samples = 0;
  let matches = 0;
  if (typeof rules === "string") {
    for (const rule of rules.split(/\r?\n/)) {
      const parts = /^\|(?:\||(?:(https?):\/\/))([a-z0-9.-]+\.[a-z]{2,})(\/[^*^|$\s]*)?(?:\^|\|)?(?:\$.*)?$/i.exec(rule);
      if (!parts) continue;
      const [, scheme = "https", host, path = "/"] = parts;
      if (match(scheme + "://" + host + path)) matches++;
      if (++samples === 16) break;
    }
  }
  return { samples, matches, clean: !match("https://yukon-control.invalid/") };
}

export function verified(result) {
  return result.ready === true && result.auto === true &&
    result.probe?.samples === 16 && Number.isInteger(result.probe.matches) &&
    result.probe.matches > 0 && result.probe.matches <= 16 && result.probe.clean === true &&
    required.every(key => result.lists.some(row => row.key === key && row.enabled === true &&
      Number.isSafeInteger(row.used) && row.used > 0 &&
      Number.isSafeInteger(row.total) && row.total >= row.used));
}

export function keptUpdate(snapshot, loaded) {
  const row = loaded.lists.find(item => item.key === "curben-phishing");
  return !!row && typeof snapshot?.digest === "string" && /^[a-f0-9]{64}$/.test(snapshot.digest) &&
    snapshot.digest === loaded.digest && snapshot.used === row.used && snapshot.total === row.total;
}

export function keptSelection(expected, status) {
  return typeof expected === "string" && expected.length === 64 && expected === status.selection &&
    status.ready === true && status.auto === true && required.every(key =>
      status.lists.some(row => row.key === key && row.enabled === (key !== "curben-phishing")));
}

export function warned(address, expected) {
  try {
    const prefix = "chrome-extension://" + UBO_ID + "/document-blocked.html?";
    return address.startsWith(prefix) &&
      JSON.parse(new URL(address).searchParams.get("details"))?.url === expected;
  } catch {
    return false;
  }
}

async function checkNavigation(app, worker) {
  let served = false;
  let leaked = false;
  const server = createServer((req, res) => {
    if (req.url === "/blocked") leaked = true;
    if (req.url === "/allowed") served = true;
    res.writeHead(200, {
      "Content-Type": "text/html", "Cache-Control": "no-store", "Content-Security-Policy": "default-src 'none'",
    }).end("<!doctype html><title>Yukon local check</title>");
  });
  try {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const origin = "http://127.0.0.1:" + server.address().port;
    const blocked = origin + "/blocked";
    const rule = "|" + blocked + "|$document";
    await worker.eval(`self.µBlock.appendUserFilters(${JSON.stringify(rule)})`);
    const page = await app.page(t => t.url === "about:blank");
    try {
      await page.send("Page.navigate", { url: origin + "/allowed" });
      await until(() => served, "local control page");
      await page.send("Page.navigate", { url: blocked });
      await until(() => app.pageTarget(t => warned(t.url, blocked)), "uBlock warning");
      assert.equal(leaked, false, "The test server received a blocked request");
      console.log(JSON.stringify({ allowed: served, warned: true, blockedRequests: 0 }));
    } finally {
      page.close();
    }
  } finally {
    server.close();
    server.closeAllConnections();
  }
}

async function inspect(app, exercise, update) {
  const target = await until(async () => (await app.targets()).find(t =>
    t.type === "background_page" && t.url.startsWith("chrome-extension://" + UBO_ID + "/")),
  "uBlock Origin", 30000, 150);
  const worker = await devtools(target);
  try {
    await until(() => worker.eval("Boolean(self.µBlock?.isReadyPromise)"),
      "инициализация uBlock Origin", 30000, 100);
    const status = await worker.eval(`(async () => {
      const u = self.µBlock;
      await u.isReadyPromise;
      const { default: assets } = await import(chrome.runtime.getURL("js/assets.js"));
      const { default: engine } = await import(chrome.runtime.getURL("js/static-net-filtering.js"));
      const cached = await assets.fromCache("curben-phishing");
      const probe = (${probePhishing.toString()})(cached, url => {
        const context = new u.FilteringContext();
        context.setURL(url).setDocOriginFromURL(url);
        return engine.matchRequest(context.setType("main_frame"), 3) === 1 ||
          engine.matchRequest(context.setType("no_type"), 3) === 1;
      });
      return {
        digest: await (${listDigest.toString()})(cached),
        selection: await (${listDigest.toString()})(JSON.stringify(u.selectedFilterLists.toSorted())),
        probe, ready: u.readyToFilter, auto: u.userSettings.autoUpdate,
        lists: ${JSON.stringify(required)}.map(key => {
          const row = u.availableFilterLists[key];
          return { key, enabled: u.selectedFilterLists.includes(key), total: row?.entryCount, used: row?.entryUsedCount };
        }),
      };
    })()`, { timeout: 70000 });
    if (exercise) await checkNavigation(app, worker);
    if (update === "--selection") {
      status.snapshot = await worker.eval(`(async () => {
        const u = self.µBlock;
        const keys = u.selectedFilterLists.filter(key => key !== "curben-phishing");
        await u.saveSelectedFilterLists(keys);
        await u.loadFilterLists();
        return (${listDigest.toString()})(JSON.stringify(keys.toSorted()));
      })()`, { timeout: 70000 });
    } else if (update) {
      status.snapshot = await refresh(worker, update === "--scheduled");
    }
    return status;
  } finally {
    worker.close();
  }
}

async function run(update) {
  assert.equal(process.platform, "darwin");
  const bundle = buildPath();
  assert.equal(realpathSync(bundle), bundle);
  const data = mkdtempSync(join(homedir(), ".yu-prot-"));
  let app;
  await withCleanup(async () => {
    const opts = options(data, "about:blank");
    opts.env = { HOME: data, CFFIXED_USER_HOME: data };
    const stages = ["first", "restart"];
    if (update) stages.push(update === "--selection" ? "custom" : "refreshed");
    let applied;
    for (const stage of stages) {
      app = await launch(bundle, opts);
      const { digest, selection, snapshot, ...status } = await inspect(app, stage === "restart", stage === "restart" && update);
      if (stage === "restart") applied = snapshot;
      if (stage === "refreshed") {
        status.persisted = keptUpdate(applied, { ...status, digest });
        assert.ok(status.persisted, "После перезапуска изменились данные или счётчики обновлённого списка");
      }
      if (stage === "custom") {
        assert.ok(keptSelection(applied, { ...status, selection }), "Сохранённый выбор фильтров изменился");
        console.log(JSON.stringify({ stage, selectionPreserved: true, phishingEnabled: false }));
      } else {
        assert.ok(verified(status), "Проверьте активные правила и автообновление");
        console.log(JSON.stringify({ stage, ...status }));
      }
      assert.equal((await app.quit()).how, "quit");
      delete opts.session;
    }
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
  const [, , flag, update, ...extra] = process.argv;
  if (flag === "--run" && !extra.length && [undefined, "--refresh", "--scheduled", "--selection"].includes(update)) {
    await run(update);
  } else {
    console.error("node scripts/verification/protection.mjs --run [--refresh|--scheduled|--selection]");
    process.exitCode = 2;
  }
}
