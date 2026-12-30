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
const origin = "https://cinema.example.test";

test("Cinema rejects background, nested, non-web and changed-origin documents before traversal", () => {
  for (const variation of ["background", "nested", "other", "local", "zero", "no body", "fullscreen"]) {
    const window = {};
    window.top = variation === "nested" ? {} : window;
    const location = new URL(variation === "local" ? "file:///test.html" : origin);
    const document = {
      visibilityState: variation === "background" ? "hidden" : "visible",
      body: variation === "no body" ? null : {},
      fullscreenElement: variation === "fullscreen" ? {} : null,
    };
    const read = runInNewContext("(" + script + ")", {
      window, document, location, innerWidth: variation === "zero" ? 0 : 800, innerHeight: 600,
    });
    assert.equal(read(variation === "other" ? "https://other.invalid" : location.origin), null, variation);
  }
});

test("Traversal is bounded and cross-origin frames never become video candidates", () => {
  const window = {};
  window.top = window;
  let frames = 0, nodes = 0;
  const frame = Object.freeze({
    localName: "iframe",
    get contentDocument() { frames++; return null; },
    get contentWindow() { assert.fail("Entered a cross-origin frame"); },
  });
  const document = Object.freeze({
    visibilityState: "visible", body: {}, getElementsByTagName: () => [],
    createTreeWalker: () => ({
      nextNode() {
        assert.ok(++nodes <= 3200);
        return frame;
      },
    }),
  });
  const read = runInNewContext("(" + script + ")", {
    window, document, location: new URL(origin), innerWidth: 800, innerHeight: 600, NodeFilter: { SHOW_ELEMENT: 1 },
  });
  assert.equal(read(origin), null);
  assert.equal(frames, 8);
});

test("Chromium finds the playing video, clips the player, follows layout and never changes page state",
  { skip: CHROMIUM_MISSING }, async () => {
    const directory = mkdtempSync(join(tmpdir(), "yukon-cinema-"));
    const profile = join(directory, "profile");
    const path = join(directory, "cinema.html");
    const end = dumpEnd();
    try {
      writeFileSync(path, `<!doctype html><meta charset="utf-8">
        <style>
          body { margin: 0; overflow: hidden; }
          video, section, article, iframe { position: absolute; border: 0; }
          #paused { inset: 0; width: 100vw; height: 45vh; }
          #box { left: 10vw; top: 50vh; width: 50vw; height: 45vh; overflow: hidden; }
          #player { left: -10vw; top: 5vh; width: 65vw; height: 50vh; }
          #ad, #cover, #hidden { inset: 0; width: 100vw; height: 100vh; }
          #ad { pointer-events: none; }
          #cover { background: white; z-index: 1; }
          #hidden { opacity: 0; pointer-events: none; }
          #tiny { top: 55vh; left: 70vw; width: 5vw; height: 5vh; }
        </style>
        <body><video id="paused"></video><section id="box"><video id="player"></video></section>
        <video id="hidden"></video><video id="ad" data-ad-slot="1"></video><video id="tiny"></video>
        <article id="cover" hidden></article>
        <script type="module">
          const probe = ((location) => (${script}))(new URL(${JSON.stringify(origin)}));
          const sample = () => probe(${JSON.stringify(origin)});
          function ready(node, paused = false) {
            Object.defineProperties(node, {
              paused: { value: paused }, readyState: { value: 4 }, videoWidth: { value: 1280 },
              videoHeight: { value: 720 }, ended: { value: false, configurable: true },
            });
            return node;
          }
          for (const node of document.querySelectorAll("video")) ready(node, node.id === "paused");
          const before = document.body.innerHTML;
          const result = { initial: sample(), unchanged: document.body.innerHTML === before };
          const box = document.getElementById("box");
          box.style.left = "75vw";
          result.shift = sample();
          document.getElementById("cover").hidden = false;
          result.covered = sample();
          document.getElementById("cover").remove();
          Object.defineProperty(document.getElementById("player"), "ended", { value: true });
          result.paused = sample();
          document.getElementById("paused").remove();
          result.none = sample();
          const host = document.createElement("main");
          document.body.append(host);
          const shadow = host.attachShadow({ mode: "open" });
          const nested = ready(document.createElement("video"));
          nested.style.cssText = "position:absolute; left:10vw;top:10vh;width:60vw;height:30vh";
          shadow.append(nested);
          result.shadow = sample();
          host.remove();
          const frame = document.createElement("iframe");
          frame.style.cssText = "left:10vw;top:10vh;width:60vw;height:60vh";
          document.body.append(frame);
          const inside = ready(frame.contentDocument.createElement("video"));
          inside.style.cssText = "position:absolute;left:25%;top:25%;width:100%;height:100%";
          frame.contentDocument.body.append(inside);
          result.frame = sample();
          frame.style.visibility = "hidden";
          result.hiddenFrame = sample();
          document.body.replaceChildren(Object.assign(document.createElement("pre"),
            { textContent: encodeURIComponent(JSON.stringify(result)) }));
          ${end.script}
        </script>`);
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--host-resolver-rules=MAP * ~NOTFOUND", "--user-data-dir=" + profile, "--window-size=1000,800",
        "--virtual-time-budget=3000", "--dump-dom", pathToFileURL(path).href], { marker: end.marker, profile });
      const result = JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1]));
      assert.deepEqual(result, {
        initial: [1000, 5500, 5000, 4000], unchanged: true, shift: [7500, 5500, 2500, 4000],
        covered: null, paused: [0, 0, 10000, 4500], none: null,
        shadow: [1000, 1000, 6000, 3000], frame: [2500, 2500, 4500, 4500], hiddenFrame: null,
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
