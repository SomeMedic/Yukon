import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { stagePhishingList } from "./stage-phishing.mjs";

test("the verified offline list keeps the original update URLs and stays enabled", async t => {
  const root = await mkdtemp(join(tmpdir(), "yukon-list-"));
  t.after(() => rm(root, { force: true, recursive: true }));
  const dir = join(root, "assets");
  await mkdir(dir);
  const registry = join(dir, "assets.json");
  const remote = "https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt";
  const list = { content: "filters", group: "malware", contentURL: remote, cdnURLs: ["https://example.invalid/list"] };
  const bytes = Buffer.from("||example.invalid^\n");
  const digest = createHash("sha256").update(bytes).digest("hex");
  await writeFile(registry, JSON.stringify({ "curben-phishing": list }));
  await assert.rejects(stagePhishingList(root, bytes), /SHA-256/);
  await writeFile(registry, JSON.stringify({ "curben-phishing": { ...list, off: true } }));
  await assert.rejects(stagePhishingList(root, bytes, digest), /metadata/);
  assert.deepEqual(await readdir(dir), ["assets.json"]);
  await writeFile(registry, JSON.stringify({ "curben-phishing": list }));
  await stagePhishingList(root, bytes, digest);
  const staged = JSON.parse(await readFile(registry, "utf8"))["curben-phishing"];
  assert.deepEqual(staged, { ...list, contentURL: [remote, "assets/curben-phishing.txt"] });
  assert.deepEqual(await readFile(join(root, staged.contentURL[1])), bytes);
});
