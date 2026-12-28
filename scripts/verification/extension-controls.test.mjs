import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { decodePng } from "../lib/png.mjs";
import { controlsOptions, findControl, prepareControls, verifyCommands } from "./extension-controls.mjs";
import { variants } from "./extension-scene.mjs";

test("the default invocation does not launch a browser", () => {
  const script = join(import.meta.dirname, "extension-controls.mjs");
  for (const args of [[], ["--run"], ["--unknown", "output"]]) {
    const { status, stderr } = spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
    assert.equal(status, 2);
    assert.match(stderr, /--run <new-screenshots-directory>/);
  }
});

test("the controls fixture uses the extension origin and needs only sidePanel", t => {
  const data = mkdtempSync(join(tmpdir(), "yu-controls-"));
  t.after(() => rmSync(data, { recursive: true, force: true }));
  const { folder, script } = prepareControls(data);
  const get = name => readFileSync(join(folder, name));
  const manifest = JSON.parse(get("manifest.json"));
  assert.equal(manifest.manifest_version, 3);
  assert.deepEqual(manifest.permissions, ["sidePanel"]);
  assert.equal(manifest.host_permissions, undefined);
  assert.equal(manifest.content_scripts, undefined);
  assert.equal(manifest.background.service_worker, script);
  assert.match(get(script).toString(), /chrome\.commands\.onCommand/);
  for (const name of [manifest.action.default_popup, manifest.side_panel.default_path]) {
    assert.match(get(name).toString(), /<script src="view\.js">/);
    assert.doesNotMatch(get(name).toString(), /https?:/);
  }
  assert.match(get("view.js").toString(), /isTrusted/);
  const icon = decodePng(get(manifest.action.default_icon));
  assert.deepEqual([icon.width, icon.height, ...icon.data.subarray(0, 4)], [32, 32, 241, 32, 151, 255]);
});

test("the local controls run keeps browser, keychain and network isolated", () => {
  const data = "/tmp/yu-ctrl", host = "127.0.0.1:58131", path = "/local";
  const opts = controlsOptions(data, { host, path }, join(data, "extension"));
  assert.equal(opts.data, data);
  assert.equal(opts.test.keychain, "file");
  assert.equal(opts.env.HOME, data);
  assert.equal(opts.env.CFFIXED_USER_HOME, data);
  assert.equal(opts.env.YUKON_TEST_RENDER_HIDDEN, "1");
  assert.equal(opts.env.YUKON_TEST_INPUT, "1");
  assert.equal(opts.instance.syncFolder, join(data, "Sync"));
  for (const arg of [
    "--use-mock-keychain", "--disable-sync", "--disable-background-networking", "--disable-quic",
    "--proxy-server=http://" + host, "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
    "--load-extension=" + join(data, "extension"),
  ]) assert.ok(opts.args.includes(arg), arg);
  assert.deepEqual(Object.values(opts.session.tabs).map(tab => tab.url), ["http://" + host + path]);
  assert.deepEqual(variants, ["lagoon-light", "lagoon-dark", "carbon-light", "carbon-dark", "canoe-light", "canoe-dark"]);
});

test("a keyboard shortcut must reach the expected tab exactly once per theme", () => {
  const call = ["verify", 13];
  verifyCommands([call, call], 13, 2);
  for (const calls of [[], [call], [call, call, call], [call, ["verify", 18]], [call, ["other", 13]]]) {
    assert.throws(() => verifyCommands(calls, 13, 2));
  }
});

for (const scale of [1, 2]) {
  test("only a visible toolbar icon gives a click position at scale " + scale, () => {
    const image = frame(scale);
    paint(image, [1120, 92, 16, 16], [221, 59, 149]);
    paint(image, [280, 22, 18, 18], [241, 32, 151]);
    paint(image, [1150, 22, 4, 4], [241, 32, 151]);
    assert.equal(findControl(image, "button"), null);
    paint(image, [1150, 22, 18, 18], [221, 59, 149]);
    const box = findControl(image, "button");
    assert.deepEqual([box.x, box.y], [1159, 31]);
    paint(image, [1160, 22, 48, 18], [221, 59, 149]);
    assert.equal(findControl(image, "button"), null);
  });

  test("popup and side panel reject missing, clipped and misplaced content at scale " + scale, () => {
    const image = frame(scale);
    for (const [kind, x, y, w, h, rgb] of [
      ["popup", 1040, 84, 280, 156, [114, 35, 229]],
      ["side", 980, 108, 360, 728, [52, 119, 105]],
    ]) {
      image.data.fill(0);
      paint(image, [x, y, w - 28, h], rgb);
      assert.equal(findControl(image, kind), null);
      paint(image, [x, y, w, h], rgb);
      assert.ok(findControl(image, kind));
      image.data.fill(0);
      paint(image, [48, 64, w, h], rgb);
      assert.equal(findControl(image, kind), null);
    }
  });
}

function frame(scale) {
  const width = 1360 * scale, height = 852 * scale;
  return { width, height, data: Buffer.alloc(width * height * 4), channels: 4 };
}

function paint(image, rect, rgb) {
  const [x, y, w, h] = rect.map(n => n * image.width / 1360);
  for (let row = y; row < y + h; row++) {
    const start = (row * image.width + x) * 4;
    image.data.fill(Buffer.from([...rgb, 255]), start, start + w * 4);
  }
}
