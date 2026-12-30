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
const origin = "https://example.org";

function useTiming(records, embedded = false) {
  const window = {};
  window.top = embedded ? {} : window;
  return runInNewContext(`(${script})`, {
    window, URL, location: new URL(origin), document: { baseURI: origin },
    performance: {
      getEntriesByType(type) {
        if (type === "resource") return records;
        assert.equal(type, "navigation");
        return [{ name: origin + "/?token=hidden", duration: 1523, loadEventEnd: 1522, responseStatus: 200 }];
      },
    },
  });
}

test("Request snapshots include failures, keep unknown status separate, and exclude private URLs", () => {
  const rows = [
    { name: "/data?key=hidden", initiatorType: "fetch", transferSize: 301, responseStatus: 404, duration: 11 },
    { name: "/data?key=hidden", initiatorType: "xmlhttprequest", responseStatus: 204, duration: 18 },
    { name: "https://cdn.example.org/module.js#hidden", initiatorType: "script", responseStatus: 0 },
    { name: "/summit.woff2?hidden", initiatorType: "css", duration: 71 },
    { name: "https://alice:hidden@example.org/a" }, { name: "data:image/png,hidden" },
    { name: "file:///private/hidden.png" }, { name: "blob:https://example.org/hidden" },
    { name: "javascript:alert(1)" }, { name: "x".repeat(8193) },
  ];
  const inspect = useTiming(rows);
  const snapshot = JSON.parse(JSON.stringify(inspect({ origin, assets: false })));
  assert.equal(snapshot.load, 1522);
  assert.equal(snapshot.truncated, false);
  assert.deepEqual(snapshot.rows.map(r => [r.kind, r.status, r.duration]), [
    ["document", 200, 1523], ["font", null, 71], ["script", null, null], ["xhr", 204, 18], ["fetch", 404, 11],
  ]);
  assert.equal(snapshot.rows[4].bytes, 301);
  assert(!JSON.stringify(snapshot).includes("hidden"));
  assert.equal(inspect({ origin: "https://other.example" }), null);
  assert.equal(useTiming([], true)({ origin }), null);
  const limited = useTiming(Array.from({ length: 1700 }, (_, i) => ({ name: "/entry-" + i })))({ origin });
  assert.equal(limited.truncated, true);
  assert.equal(limited.rows.length, 500);
  assert.equal(limited.rows[1].path, origin + "/entry-1699");
});

async function exercise(inspect) {
  const origin = "https://example.org";
  const canvas = document.createElement("canvas");
  canvas.width = 700;
  canvas.height = 350;
  const context = canvas.getContext("2d");
  context.fillStyle = "#fc781b";
  context.fillRect(0, 0, canvas.width, canvas.height);
  const tag = document.querySelector("img");
  tag.src = canvas.toDataURL();
  await tag.decode();
  Object.defineProperty(tag, "currentSrc", { value: origin + "/coast.png?private=hidden" });
  document.fonts.add(new FontFace("Summit", 'local("Not Installed")', { weight: "600" }));
  const count = document.querySelectorAll("*").length;
  const first = inspect({ origin, assets: true });
  const result = inspect({ origin, assets: true, preview: 0 });
  const { w, h, rgba } = result.picture;
  const bytes = atob(rgba);
  return {
    listOnly: first.picture === null,
    same: JSON.stringify(first.rows) === JSON.stringify(result.rows),
    noEdits: count === document.querySelectorAll("*").length,
    rows: result.rows, w, h, bytes: bytes.length, color: [...bytes.slice(0, 4)].map(ch => ch.charCodeAt(0)),
  };
}

test("The asset list reads a local DOM, inline SVG, declared fonts and a bounded on-demand thumbnail",
  { skip: CHROMIUM_MISSING }, async () => {
    const directory = mkdtempSync(join(tmpdir(), "yukon-assets-"));
    const profile = join(directory, "profile");
    const path = join(directory, "page.html");
    const end = dumpEnd();
    try {
      writeFileSync(path, `<!doctype html><meta charset="utf-8"><body>
        <img><svg width="48" height="48"><rect width="48" height="48"/></svg>
        <script type="module">
          const records = [
            { name: "https://example.org/coast.png?private=hidden", duration: 900, responseStatus: 502 },
            { name: "https://example.org/coast.png?private=hidden", duration: 51, responseStatus: 200, startTime: 1001 },
            { name: "https://example.org/logo.svg", initiatorType: "fetch", responseStatus: 200 },
            { name: "https://example.org/stage.svg#hidden", duration: 4, responseStatus: 200 },
            { name: "https://example.org/seal.woff2?hidden", initiatorType: "xmlhttprequest", responseStatus: 200 },
            { name: "https://example.org/styles.css", duration: 40, responseStatus: 200 },
          ];
          const inspect = ((location, performance) => (${script}))(new URL(${JSON.stringify(origin)}),
            { getEntriesByType: type => type === "resource" ? records : [] });
          let result;
          try { result = await (${exercise})(inspect); }
          catch (error) { result = String(error.stack); }
          document.body.replaceChildren(Object.assign(document.createElement("pre"),
            { textContent: encodeURIComponent(JSON.stringify(result)) }));
          ${end.script}
        </script>`);
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--host-resolver-rules=MAP * ~NOTFOUND", `--user-data-dir=${profile}`,
        "--virtual-time-budget=3000", "--dump-dom", pathToFileURL(path).href], { marker: end.marker, profile });
      const result = JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1]));
      assert.equal(typeof result, "object", JSON.stringify(result));
      assert(result.listOnly && result.same && result.noEdits);
      assert(!JSON.stringify(result.rows).includes("hidden"));
      assert.deepEqual(result.rows.map(row => row.kind), ["image", "svg", "font", "css", "font", "svg", "svg"]);
      assert.equal(result.rows[0].duration, 51);
      assert.equal(result.rows[0].start, 1001);
      assert.equal(result.rows[0].status, 200);
      assert.equal(result.rows[1].name, "SVG 1");
      assert.deepEqual([result.rows[1].w, result.rows[1].h], [48, 48]);
      assert.equal(result.rows[2].name, "Summit");
      assert.deepEqual([result.w, result.h, result.bytes], [320, 160, 320 * 160 * 4]);
      assert.deepEqual(result.color, [252, 120, 27, 255]);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
