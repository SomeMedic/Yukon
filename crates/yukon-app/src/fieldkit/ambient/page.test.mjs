import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";
import { runInNewContext } from "node:vm";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

const script = readFileSync(new URL("./page.js", import.meta.url), "utf8");
const origin = "https://example.test";

function video(overrides = {}) {
  return {
    paused: false, ended: false, videoWidth: 720, videoHeight: 480, readyState: 3,
    currentSrc: "blob:https://example.test/local", checkVisibility: () => true,
    getBoundingClientRect: () => ({ top: 0, bottom: 480, left: 0, right: 720 }),
    ...overrides,
  };
}

function sample({ videos = [], embedded = false, hidden = false, expected = origin, tainted = false, pip } = {}) {
  const window = {};
  window.top = embedded ? {} : window;
  const drawn = [];
  const document = {
    body: {}, documentElement: {}, pictureInPictureElement: pip,
    visibilityState: hidden ? "hidden" : "visible",
    getElementsByTagName: name => name === "video" ? videos : [],
    elementFromPoint: () => document.body,
  };
  class OffscreenCanvas {
    constructor(width, height) {
      this.width = width;
      this.height = height;
    }
    getContext() { return this; }
    clearRect() {}
    fillRect() {}
    drawImage(source) { drawn.push(source); }
    getImageData() {
      if (this.width === 1) return { data: [17, 34, 51, 255] };
      if (tainted) throw new Error("not origin clean");
      const data = new Uint8ClampedArray(this.width * this.height * 4);
      for (let y = 0; y < this.height; y++) {
        for (let x = 0; x < this.width; x++) {
          const index = (y * this.width + x) * 4;
          data[index + (y >= 5 ? 2 : x < 6 ? 0 : 1)] = 255;
          data[index + 3] = 255;
        }
      }
      return { data };
    }
  }
  const read = runInNewContext("(" + script + ")", {
    window, document, location: new URL(origin), innerWidth: 1024, innerHeight: 768,
    OffscreenCanvas, getComputedStyle: () => ({ backgroundColor: "#112233" }),
    CSS: { supports: () => true },
  });
  return { colors: structuredClone(read(expected)), drawn };
}

test("Only a visible top-level document of the expected origin is sampled", () => {
  for (const options of [{ hidden: true }, { embedded: true }, { expected: "https://elsewhere.test" }]) {
    assert.deepEqual(sample({ ...options, videos: [video()] }), { colors: null, drawn: [] });
  }
});

test("The largest visible playing video yields three colors without a frame or URL", () => {
  const small = video({ getBoundingClientRect: () => ({ top: 0, bottom: 120, left: 0, right: 160 }) });
  const large = video();
  const result = sample({ videos: [small, large] });
  assert.deepEqual(result.colors, [[0xff0000, 0x00ff00, 0x0000ff], true]);
  assert.deepEqual(result.drawn, [large]);
});

test("Paused, protected, camera, PiP and offscreen video fall back to page colors without pixels", () => {
  const pip = video();
  const videos = [
    pip, video({ paused: true }), video({ ended: true }), video({ mediaKeys: {} }),
    video({ srcObject: {} }), video({ checkVisibility: () => false }), video({ readyState: 1 }),
    video({ getBoundingClientRect: () => ({ top: -400, bottom: -1, left: 0, right: 720 }) }),
  ];
  const site = [[0x112233, 0x112233, 0x112233], false];
  assert.deepEqual(sample({ videos, pip }), { colors: site, drawn: [] });
  assert.deepEqual(sample({ videos: [video()], tainted: true }).colors, site);
});

test("A local Chromium document yields CSS and matching meta colors without DOM mutations",
  { skip: CHROMIUM_MISSING }, async () => {
    const directory = mkdtempSync(join(tmpdir(), "yukon-ambient-"));
    const profile = join(directory, "profile");
    const path = join(directory, "page.html");
    const end = dumpEnd();
    try {
      writeFileSync(path, `<!doctype html><meta charset="utf-8">
        <meta name="theme-color" media="(width: 1px)" content="red">
        <meta name="theme-color" content="#abcdef">
        <style>
          body { background: white; }
          main, aside { position: fixed; top: 0; width: 40vw; height: 40vh; }
          main { left: 0; background: #663399; }
          aside { right: 0; background: rgb(25 144 99); }
        </style>
        <body><main></main><aside></aside>
        <script type="module">
          const sample = ((location) => (${script}))(new URL(${JSON.stringify(origin)}));
          const before = document.body.innerHTML;
          const colors = sample(${JSON.stringify(origin)});
          const result = { colors, unchanged: before === document.body.innerHTML };
          document.body.replaceChildren(Object.assign(document.createElement("pre"),
            { textContent: encodeURIComponent(JSON.stringify(result)) }));
          ${end.script}
        </script>`);
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--host-resolver-rules=MAP * ~NOTFOUND", "--user-data-dir=" + profile,
        "--virtual-time-budget=3000", "--dump-dom", pathToFileURL(path).href], { marker: end.marker, profile });
      const result = JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1]));
      assert.deepEqual(result, { colors: [[0x663399, 0x199063, 0xabcdef], false], unchanged: true });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
