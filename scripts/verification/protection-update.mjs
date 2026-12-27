import assert from "node:assert/strict";

const sources = [
  "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt",
  "https://curbengh.github.io/phishing-filter/phishing-filter.txt",
  "https://phishing-filter.pages.dev/phishing-filter.txt",
];

function cleanHeaders(headers) {
  return headers && Object.entries(headers).every(([name, value]) =>
    !(/^referer$/i.test(name) && value !== "") && !/^(cookie|authorization)$/i.test(name) &&
    !/127\.0\.0\.1|localhost|\/blocked|\/allowed/i.test(value));
}

export function listRequest(request) {
  if (request.method !== "GET" || request.hasPostData || request.postData || !cleanHeaders(request.headers)) return false;
  return listSource(request.url);
}

export function listSource(url) {
  const [base, token, ...rest] = url.split("?");
  return sources.includes(base) && !rest.length &&
    (token === undefined || (/^_=\d{1,5}$/.test(token) && Number(token.slice(2)) < 86413));
}

export function refreshed(row, natural = false) {
  return row.scheduled === true && row.expired === true && row.updated === true && row.cached === true && row.applied === true &&
    Number.isSafeInteger(row.requests) && row.requests > 0 && row.unexpected === 0 &&
    Number.isSafeInteger(row.successful) && row.successful > 0 && row.successful <= row.requests &&
    row.headersChecked === row.requests &&
    (!natural || (Number.isSafeInteger(row.waitMs) && row.waitMs >= 540000));
}

export async function listDigest(text) {
  if (typeof text !== "string" || text.length === 0) return null;
  const raw = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(raw), x => x.toString(16).padStart(2, "0")).join("");
}

async function runTimer(natural, digestOf) {
  const u = self.µBlock;
  const { default: assets } = await import(chrome.runtime.getURL("js/assets.js"));
  const key = "curben-phishing";
  const metadata = async () => (await assets.metadata())[key];
  const alarm = await new Promise(resolve => chrome.alarms.get("assetUpdater", resolve));
  const scheduled = u.userSettings.autoUpdate === true && u.hiddenSettings.autoUpdateDelayAfterLaunch === 600 &&
    alarm?.scheduledTime > Date.now();
  if (!scheduled || !(await metadata()).cached) return { scheduled };
  await assets.purge(key);
  const row = await metadata();
  const expired = row.writeTime === 0 && row.obsolete;
  if (!expired) return { scheduled, expired };
  const start = Date.now();
  let prior;
  const updated = await new Promise(resolve => {
    const finish = ok => {
      clearTimeout(timeout);
      assets.removeObserver(observer);
      resolve(ok);
    };
    const observer = (topic, info) => {
      if (topic === "after-assets-updated") {
        prior = u.yukonBuiltFrom;
        finish(info.assetKeys.includes(key));
      }
      if (topic === "asset-update-failed" && info.assetKey === key) finish(false);
    };
    const timeout = setTimeout(() => finish(false), natural ? 840000 : 90000);
    assets.addObserver(observer);
    if (!natural) u.scheduleAssetUpdater({ auto: true, updateDelay: 2400, fetchDelay: 1200 });
  });
  const after = await metadata();
  const digest = await digestOf(await assets.fromCache(key));
  const cached = after.cached && after.writeTime >= start + 2000 && !!digest;
  const deadline = Date.now() + 30000;
  while (updated && (!u.yukonBuiltFrom || u.yukonBuiltFrom === prior) && Date.now() < deadline) {
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  const loaded = u.yukonBuiltFrom;
  const applied = loaded !== prior && loaded?.chosen.includes(key) && !loaded.missing.includes(key);
  const rowAfter = u.availableFilterLists[key];
  const snapshot = { digest, total: rowAfter?.entryCount, used: rowAfter?.entryUsedCount };
  return { scheduled, expired, updated, cached, applied, snapshot, waitMs: after.writeTime - start };
}

export async function refresh(worker, natural) {
  let requests = 0, unexpected = 0, successful = 0;
  const ids = new Set();
  const headers = new Map();
  const stopHeaders = worker.on("Network.requestWillBeSentExtraInfo", info => {
    headers.set(info.requestId, cleanHeaders(info.headers));
  });
  const stopRequest = worker.on("Network.requestWillBeSent", ({ requestId, request }) => {
    if (!request.url.includes("phishing-filter")) return;
    requests++;
    if (!listRequest(request)) unexpected++;
    else ids.add(requestId);
  });
  const stopResponse = worker.on("Network.responseReceived", ({ requestId, response }) => {
    if (ids.has(requestId) && response.status === 200 && !response.fromDiskCache && !response.fromServiceWorker) successful++;
  });
  try {
    await worker.send("Network.enable");
    await worker.send("Network.setCacheDisabled", { cacheDisabled: true });
    const script = `(${runTimer.toString()})(${JSON.stringify(natural)}, ${listDigest.toString()})`;
    const { snapshot, ...timer } = await worker.eval(script, {
      timeout: natural ? 890000 : 140000,
    });
    const headersChecked = [...ids].filter(id => headers.get(id) === true).length;
    const stats = { ...timer, requests, unexpected, successful, headersChecked };
    console.log(JSON.stringify(stats));
    assert.ok(refreshed(stats, natural), "Не подтверждено автоматическое обновление Phishing URL Blocklist");
    return snapshot;
  } finally {
    stopHeaders();
    stopRequest();
    stopResponse();
    await worker.send("Network.disable");
  }
}
