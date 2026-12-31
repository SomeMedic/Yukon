import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const revision = "45ab4a3f8b360ca848eceab9bb0da10b1cbe2277";
const url = `https://raw.githubusercontent.com/curbengh/phishing-filter/${revision}/phishing-filter.txt`;
const digest = "5b5be5b29d0fac2f61876c1c23881e3c986ce32fa06fcce2347bf4f428039c7b";
const local = "assets/curben-phishing.txt";

export async function stagePhishingList(root, bytes, expected = digest) {
  if (createHash("sha256").update(bytes).digest("hex") !== expected) {
    throw new Error("Phishing URL Blocklist SHA-256 mismatch");
  }
  const registry = join(root, "assets", "assets.json");
  const assets = JSON.parse(await readFile(registry, "utf8"));
  const list = assets["curben-phishing"];
  if (list?.content !== "filters" || list.group !== "malware" || list.off ||
      list.contentURL !== "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt") {
    throw new Error("Unexpected uBlock phishing list metadata");
  }
  list.contentURL = [list.contentURL, local];
  await writeFile(join(root, local), bytes, { flag: "wx" });
  await writeFile(registry, JSON.stringify(assets, null, 2) + "\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const res = await fetch(url, { redirect: "error", signal: AbortSignal.timeout(60000) });
  if (!res.ok) throw new Error(`Phishing URL Blocklist download failed (HTTP ${res.status})`);
  await stagePhishingList(process.argv[2], Buffer.from(await res.arrayBuffer()));
  console.log(`Verified and staged Phishing URL Blocklist ${revision}`);
}
