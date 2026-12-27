import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { catalog, preparePlugin, readArtwork, variants } from "./extension-scene.mjs";

test("the listing is local and inert, with all six theme variants and no simulated consent", () => {
  const routes = catalog({ "house.png": Buffer.from("house"), "range.jpg": Buffer.from("range") });
  const html = routes.get("/shelf").toString();
  assert.match(html, /<h1>Полка<\/h1>/);
  assert.doesNotMatch(html, /<script|<dialog|https?:|Установить «|Отменить/);
  for (const [, path] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
    assert.ok(routes.get(path), path);
  }
  assert.equal(routes.has("/probe.crx"), false);
  assert.equal(routes.has("/../plugin.json"), false);
  assert.equal(new Set(variants).size, 6);
  for (const mode of variants) assert.ok(routes.get("/style.css").includes(mode), mode);
});

test("unapproved graphics fail validation before a browser instance starts", t => {
  const dir = mkdtempSync(join(tmpdir(), "yu-art-test-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  writeFileSync(join(dir, "house.png"), "unapproved");
  assert.throws(() => readArtwork(dir), /approved Yukon-Themes-Source/);
});

test("the signed extension is available only through the temporary local plugin", t => {
  const data = mkdtempSync(join(tmpdir(), "yu-catalog-test-"));
  t.after(() => rmSync(data, { recursive: true, force: true }));
  const { plugin, id } = preparePlugin(data);
  const path = join(data, "Plugins", plugin);
  const manifest = JSON.parse(readFileSync(join(path, "plugin.json")));
  assert.deepEqual(manifest.contributes.extensions, [{ name: "shelf", path: "probe.crx" }]);
  assert.match(id, /^[a-p]{32}$/);
  const crx = readFileSync(join(path, "probe.crx"));
  assert.equal(crx.toString("ascii", 0, 4), "Cr24");
  const zip = join(data, "extension.zip");
  writeFileSync(zip, crx.subarray(12 + crx.readUInt32LE(8)));
  const member = name => execFileSync("/usr/bin/unzip", ["-p", zip, name]);
  assert.deepEqual(JSON.parse(member("manifest.json")), {
    manifest_version: 3, name: "Полка", version: "1.0.0",
    permissions: ["bookmarks", "activeTab"], icons: { 128: "shelf.png" },
  });
  assert.deepEqual(member("shelf.png"), readFileSync(join(import.meta.dirname, "fixtures/extension-scene/shelf.png")));
  assert.equal(readFileSync(join(path, "main.ts"), "utf8").trim(), "export {};");
});
