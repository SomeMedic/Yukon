async ids => {
  const block = chrome.extension.getBackgroundPage()?.µBlock;
  if (!block?.readyToFilter || !Array.isArray(ids) || !ids.length || ids.length > 128 ||
      new Set(ids).size !== ids.length || !ids.every(id => Number.isSafeInteger(id) && id > 0)) return null;
  const number = n => Number.isSafeInteger(n) && n >= 0;
  const domain = host => block.domainFromHostname(host) || host;
  const stats = { tabs: 0, paused: 0, blocked: 0, total: 0, third: 0, thirdBlocked: 0 };
  const names = new Map();
  let examined = 0;
  for (const id of ids) {
    const page = block.pageStoreFromTabId(id);
    if (!page || page.tabId !== id || !page.tabHostname || !/^https?:\/\//.test(page.rawURL) ||
        !page.hostnameDetailsMap || typeof page.isTrusted !== "function") continue;
    const site = domain(page.tabHostname);
    const paused = page.isTrusted();
    if (!site || typeof paused !== "boolean") continue;
    let blocked = 0, allowed = 0;
    for (const [host, detail] of page.hostnameDetailsMap) {
      if (++examined > 16384 || !host || host.length > 255) return null;
      const n = detail.counts?.blocked?.any;
      const pass = detail.counts?.allowed?.any;
      if (!number(n) || !number(pass)) return null;
      blocked += n;
      allowed += pass;
      const external = domain(host) !== site;
      if (external) {
        stats.third += n + pass;
        stats.thirdBlocked += n;
      }
      if (!n) continue;
      const pair = names.get(host) ?? { all: 0, third: 0 };
      pair.all += n;
      if (external) pair.third += n;
      names.set(host, pair);
    }
    if (blocked !== page.counts?.blocked?.any || allowed !== page.counts?.allowed?.any) return null;
    stats.tabs++;
    if (paused) stats.paused++;
    stats.total += allowed + blocked;
    stats.blocked += blocked;
  }
  if (!stats.tabs || !Object.values(stats).every(number)) return null;
  const hosts = new Set();
  for (let host of names.keys()) {
    while (host.includes(".")) {
      hosts.add(host);
      if (hosts.size > 32768) return null;
      host = host.slice(host.indexOf(".") + 1);
    }
  }
  const matches = async list => {
    if (!stats.blocked) return 0;
    try {
      const file = "assets/thirdparties/easylist/" + list + ".txt";
      const url = chrome.runtime.getURL(file);
      if (url !== extensionOrigin + "/" + file) return null;
      const response = await fetch(url, { credentials: "omit", redirect: "error", mode: "same-origin" });
      if (!response.ok || Number(response.headers.get("content-length")) > 4194304) return null;
      const text = await response.text();
      if (text.length > 4194304) return null;
      const rules = new Map();
      let valid = false;
      for (const [, host, flag] of text.matchAll(/^\|\|([a-z0-9.-]+)\^(\$third-party|\$3p)?\r?$/gm)) {
        valid = true;
        if (hosts.has(host) && !rules.get(host)) rules.set(host, !flag);
      }
      if (!valid) return null;
      let count = 0;
      for (let [host, pair] of names) {
        let match = 0;
        while (host.includes(".")) {
          if (rules.get(host)) {
            match = pair.all;
            break;
          }
          if (rules.has(host)) match = pair.third;
          host = host.slice(host.indexOf(".") + 1);
        }
        count += match;
      }
      return count;
    } catch {
      return null;
    }
  };
  const [trackers, ads] = await Promise.all([matches("easyprivacy"), matches("easylist")]);
  return { ...stats, trackers, ads };
}
