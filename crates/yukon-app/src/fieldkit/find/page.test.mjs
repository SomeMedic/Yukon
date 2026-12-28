import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

function exercise(scan) {
  const args = { url: location.href, query: "наши [42].*", first: 0, limit: 1 };
  const before = scan(args);
  const selectedBefore = String(getSelection());
  const next = scan({ ...args, expected: before, first: 1 });
  const jump = { ...args, first: 1, expected: next, jump: next.samples[0] };
  const found = !!scan(jump);
  const selected = String(getSelection());
  const match = getSelection().anchorNode.parentElement.id;
  const scrolled = document.querySelector("#box").scrollTop > 0;
  getSelection().removeAllRanges();
  document.querySelector("#second").prepend("changed ");
  const changed = scan(jump);
  const stale = scan({ ...args, expected: { revision: "stale" } });
  const moved = scan({ ...args, url: location.href + "#moved" });
  const hidden = scan({ ...args, query: "secluded" }).count;
  const blank = scan({ ...args, query: "  " });
  document.body.replaceChildren("x".repeat(450000) + "beyond");
  const clipped = scan({ ...args, query: "beyond" });
  document.body.replaceChildren();
  for (let i = 0; i < 17000; i++) document.body.append(document.createElement("input"));
  document.body.append("beyond");
  const bounded = scan({ ...args, query: "beyond" });
  return { count: before.count, samples: before.samples.length, selectedBefore, found,
    selected, match, scrolled, changed, stale, moved, hidden, blank, clipped: clipped.clipped,
    omitted: clipped.count, bounded: bounded.clipped, omittedNodes: bounded.count };
}

test("Universal Find searches safe visible text, jumps precisely and rejects stale matches",
  { skip: CHROMIUM_MISSING }, async () => {
    const directory = mkdtempSync(join(tmpdir(), "yukon-universal-find-"));
    const profile = join(directory, "profile");
    const path = join(directory, "page.html");
    const end = dumpEnd();
    const page = readFileSync(new URL("./page.js", import.meta.url), "utf8");
    try {
      writeFileSync(path, `<!doctype html><meta charset="utf-8"><body>
        <div id="first">Наши <strong>[42].*</strong></div>
        <div hidden>secluded</div><div style="display:none">secluded</div>
        <div contenteditable>secluded</div><div aria-hidden="true">secluded</div>
        <div role="textbox">secluded</div><span style="-webkit-text-security:disc">secluded</span>
        <details><summary>Public summary</summary>secluded<span>secluded</span></details>
        <form><input name="parentNode"><input name="nextSibling"><input name="firstChild"></form>
        <textarea>secluded</textarea><input value="secluded"><select><option>secluded</option></select>
        <div id="box" style="height:100px;overflow:auto"><div style="height:1000px"></div>
          <div id="second">НАШИ    <span>[42].*</span></div></div>
        <script>
        let result;
        try { result = (${exercise})(${page}); }
        catch (error) { result = String(error.stack); }
        document.body.replaceChildren(Object.assign(document.createElement("pre"),
          { textContent: btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(result)))) }));
        ${end.script}
        </script>`);
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        `--user-data-dir=${profile}`, "--dump-dom", `file://${path}`], { marker: end.marker, profile });
      const result = JSON.parse(Buffer.from(/<pre>([^<]+)<\/pre>/.exec(dom)[1], "base64").toString("utf8"));
      assert.deepEqual(result, {
        count: 2, samples: 1, selectedBefore: "", found: true, selected: "НАШИ [42].*", match: "second",
        scrolled: true, changed: null, stale: null, moved: null, hidden: 0, blank: null, clipped: true,
        omitted: 0, bounded: true, omittedNodes: 0,
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
});
