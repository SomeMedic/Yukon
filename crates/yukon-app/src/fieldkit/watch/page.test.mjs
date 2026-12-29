import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

function exercise(read) {
  const url = location.href;
  const selection = window.getSelection();
  const el = id => document.getElementById(id);
  const select = (element, start, end) => {
    const range = document.createRange();
    if (element instanceof HTMLImageElement) range.selectNode(element);
    else if (start === undefined) range.selectNodeContents(element);
    else {
      range.setStart(element.firstChild, start);
      range.setEnd(element.firstChild, end);
    }
    selection.removeAllRanges();
    selection.addRange(range);
    return JSON.parse(read({ url }));
  };
  const refresh = ({ parts }) => JSON.parse(read({ url, parts }))?.text ?? null;
  const price = select(el("price"), 7, 10);
  selection.removeAllRanges();
  const empty = read({ url });
  el("price").textContent = "Price: $1299 USD";
  const updated = refresh(price);
  const moved = read({ url: url + "#moved", parts: price.parts });
  el("price").setAttribute("contenteditable", "true");
  const editable = refresh(price);
  const story = select(el("story"));
  el("story").querySelector("b").textContent = "tomorrow";
  const headline = refresh(story);
  el("story").querySelector("b").remove();
  const gone = refresh(story);
  const refused = ["private", "hidden", "masked", "mixed", "field"].map(id => select(el(id)));
  el("private").focus();
  const focusedImage = select(el("cover"));
  el("private").blur();
  const image = select(el("cover"));
  el("cover").alt = "sunset";
  const alt = refresh(image);
  el("cover").alt = "A".repeat(513);
  const tooLong = refresh(image);
  return { price: price.text, empty, updated, moved, editable, story: story.text,
    headline, gone, refused, focusedImage, image: image.text, alt, tooLong };
}

test("live tiles and Radar re-read only bounded, visible selections on the original page",
  { skip: CHROMIUM_MISSING }, async () => {
    const directory = mkdtempSync(join(tmpdir(), "yukon-watch-"));
    const profile = join(directory, "profile");
    const file = join(directory, "test.html");
    const end = dumpEnd();
    const page = readFileSync(new URL("./page.js", import.meta.url), "utf8");
    try {
      writeFileSync(file, `<!doctype html><meta charset="utf-8"><body>
        <p id="price">Price: $13 USD</p><div id="story">News <b>today</b></div>
        <img id="cover" alt="sunrise"><p id="private" contenteditable>private</p>
        <p id="hidden" hidden>hidden</p><p id="masked" style="-webkit-text-security:disc">secret</p>
        <div id="mixed">a <input type="password" value="password"> z</div>
        <textarea id="field">private</textarea>
        <script>
        let result;
        try { result = (${exercise})(${page}); }
        catch (error) { result = String(error.stack); }
        document.body.replaceChildren(Object.assign(document.createElement("pre"),
          { textContent: encodeURIComponent(JSON.stringify(result)) }));
        ${end.script}
        </script>`);
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--host-resolver-rules=MAP * ~NOTFOUND", `--user-data-dir=${profile}`, "--dump-dom",
        pathToFileURL(file).href], { marker: end.marker, profile });
      const result = JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1]));
      assert.deepEqual(result, {
        price: "$13", empty: null, updated: "$1299", moved: null, editable: null,
        story: "News today", headline: "News tomorrow", gone: null,
        refused: [null, null, null, null, null], focusedImage: null,
        image: "sunrise", alt: "sunset", tooLong: null,
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
