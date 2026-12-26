import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HELPER = fileURLToPath(new URL("./yukon-update", import.meta.url));

function kind(t, { flatpak, app = "dev.yukon.Yukon" }) {
  const root = mkdtempSync(join(tmpdir(), "yukon-update-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const runtime = join(root, "lib/yukon");
  mkdirSync(runtime, { recursive: true });
  writeFileSync(join(runtime, "yukon-update"), readFileSync(HELPER, "utf8").replaceAll("/.flatpak-info", `${root}/.flatpak-info`));
  chmodSync(join(runtime, "yukon-update"), 0o755);
  writeFileSync(join(runtime, "yukon"), "");
  if (flatpak) writeFileSync(join(root, ".flatpak-info"), "[Application]\nname=dev.yukon.Yukon\n");
  const result = spawnSync(join(runtime, "yukon-update"), ["kind"], { env: { PATH: process.env.PATH, ...(flatpak ? { FLATPAK_ID: app } : {}) }, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

test("a Flatpak leaves updates to Flatpak, so Yukon never installs one there itself", (t) => {
  assert.equal(kind(t, { flatpak: true }), "managed");
});

test("outside a Flatpak an install no package manager owns is still the helper's to judge", (t) => {
  assert.match(kind(t, { flatpak: false }), /^unsupported [A-Za-z0-9]+$/);
});

test("an Yukon started inside another app's Flatpak is not the Flatpak install", (t) => {
  assert.match(kind(t, { flatpak: true, app: "org.gnome.Builder" }), /^unsupported [A-Za-z0-9]+$/);
});
