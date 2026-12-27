import assert from "node:assert/strict";
import test from "node:test";
import { linkCenter } from "./edges.mjs";

function picture(scale = 2, topDown = false, depth = 3) {
  const w = 181 * scale, h = 104 * scale;
  const stride = (w * depth + 3) & ~3;
  const bmp = Buffer.alloc(54 + h * stride);
  bmp.write("BM");
  bmp.writeUInt32LE(54, 10);
  bmp.writeInt32LE(w, 18);
  bmp.writeInt32LE(topDown ? -h : h, 22);
  bmp.writeUInt16LE(depth * 8, 28);
  for (let y = 55 * scale; y < 85 * scale; y++) {
    for (let x = 38 * scale; x < 142 * scale; x++) {
      const i = 54 + (topDown ? y : h - y - 1) * stride + x * depth;
      bmp[i] = bmp[i + 2] = 255;
    }
  }
  return bmp;
}

test("link center uses window points, including flipped and padded rows", () => {
  for (const scale of [1, 2]) for (const topDown of [true, false]) for (const depth of [3, 4]) {
    assert.deepEqual(linkCenter(picture(scale, topDown, depth), 181, 104), { x: 90, y: 70, bottom: 19 });
  }
});

test("rejects clipped windows, missing pixels and ambiguous click targets", () => {
  const bmp = picture();
  const extra = Buffer.from(bmp);
  extra[54] = extra[56] = 255;
  for (const invalid of [bmp.subarray(0, 60), Buffer.alloc(bmp.length), extra, Buffer.from(bmp).fill(0, 54)]) {
    assert.throws(() => linkCenter(invalid, 181, 104));
  }
  assert.throws(() => linkCenter(bmp, 181, 110));
});
