import { test } from "node:test";
import assert from "node:assert/strict";

import { PDF_BAR, PDF_TILE, PDF_TOP, THUMB_EXTRA, THUMB_GAP, THUMB_TOP, railWidth, thumbWindow } from "../src/chrome.ts";
import { GAP } from "../src/layout.ts";
import { TOP_INSET } from "../src/store.ts";

test("the PDF controls are outside the canvas with room for a portrait strip", () => {
  assert.equal(PDF_BAR, 53);
  assert.equal(railWidth("pages", true), 173);
  assert.equal(railWidth("pages", false), 0);
  assert.equal(railWidth("outline", true), 236);
  assert.equal(PDF_TILE, 112);
  assert.equal(PDF_TOP, 26);
  assert.equal(PDF_BAR + 1 + TOP_INSET + GAP, 80);
});

test("virtualized thumbnail positions are stable at every change of the rendered set", () => {
  const heights = Array.from({ length: 52 }, (_, i) => [148, 92, 246][i % 3]);
  const span = (rows: number[]) => rows.reduce((total, height) => total + THUMB_EXTRA + height, 0);
  for (const view of [120, 665, 730]) {
    for (let top = 0; top < span(heights); top += 31) {
      const { from, to, topSpacer, bottomSpacer } = thumbWindow(heights, top, view);
      const head = topSpacer ? topSpacer + THUMB_GAP : 0;
      const tail = bottomSpacer ? bottomSpacer + THUMB_GAP : 0;
      assert.equal(head, span(heights.slice(0, from)));
      assert.equal(tail, span(heights.slice(to)));
      assert.ok(from === 0 || THUMB_TOP + head <= top);
      assert.ok(to === heights.length || THUMB_TOP + span(heights.slice(0, to)) >= top + view);
      assert.ok(from < to && to <= heights.length);
    }
  }
});

test("changing to an empty PDF or a smaller document does not expand the whole thumbnail list", () => {
  assert.deepEqual(thumbWindow([], 0, 700), { from: 0, to: 0, topSpacer: 0, bottomSpacer: 0 });
  const range = thumbWindow([148, 148, 148], 5000, 700);
  assert.equal(range.from, 2);
  assert.equal(range.to, 3);
});
