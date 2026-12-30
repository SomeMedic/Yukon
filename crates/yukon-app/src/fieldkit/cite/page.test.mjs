import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

function exercise(cite) {
  const url = location.href;
  const get = id => document.getElementById(id);
  const selection = getSelection();
  const select = node => {
    const range = document.createRange();
    range.selectNodeContents(node);
    selection.removeAllRanges();
    selection.addRange(range);
    return cite(url);
  };
  const blank = cite(url);
  const lines = select(get("lines"));
  const retained = selection.toString();
  const unicode = select(get("unicode").firstChild);
  const refused = [...document.querySelectorAll(".refuse")].map(select);
  get("input").focus();
  refused.push(select(get("lines")));
  get("input").blur();
  get("limit").textContent = "🍁".repeat(4096);
  const limit = select(get("limit"))?.length;
  get("limit").append("x");
  refused.push(select(get("limit")));
  get("lines").textContent = "hello";
  select(get("lines"));
  history.replaceState({}, "", "/other");
  const stale = cite(url);
  return { blank, lines, retained, unicode, refused, limit, stale };
}

test("Cite reads visible multiline text without changing selection or crossing private fields",
  { skip: CHROMIUM_MISSING }, async () => {
    const script = readFileSync(new URL("./page.js", import.meta.url), "utf8");
    const directory = mkdtempSync(join(tmpdir(), "yukon-cite-"));
    const profile = join(directory, "profile");
    const end = dumpEnd();
    const server = createServer((req, res) => {
      if (req.url !== "/") return res.writeHead(404).end();
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
      res.end(`<!doctype html><body>
        <p id="lines">North <em>wind</em><br>南</p>
        <p id="unicode">Юкон 🍁</p><p id="limit"></p>
        <p class="refuse">left<input id="input" type="password">right</p>
        <div class="refuse">left<span hidden>hidden</span>right</div>
        <div class="refuse">left<span style="opacity:0">hidden</span>right</div>
        <div class="refuse">left<span aria-hidden="true">hidden</span>right</div>
        <div class="refuse">left<details>hidden</details>right</div>
        <div class="refuse">left<textarea>hidden</textarea>right</div>
        <div class="refuse" role="TEXTBOX">hidden</div>
        <form><span class="refuse">hidden</span></form>
        <p style="-webkit-text-security:disc"><em class="refuse">hidden</em></p>
        <p contenteditable><span class="refuse">hidden</span></p>
        <p inert><span class="refuse">hidden</span></p>
        <script type="module">
          let result;
          try { result = (${exercise})(${script}); }
          catch (error) { result = String(error.stack); }
          document.body.replaceChildren(Object.assign(document.createElement("pre"),
            { textContent: encodeURIComponent(JSON.stringify(result)) }));
          ${end.script}
        </script>`);
    });
    try {
      await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", `--user-data-dir=${profile}`,
        "--virtual-time-budget=2000", "--dump-dom", `http://127.0.0.1:${server.address().port}/`],
      { marker: end.marker, profile });
      assert.deepEqual(JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1])), {
        blank: null, lines: "North wind\n南", retained: "North wind\n南", unicode: "Юкон 🍁",
        refused: Array(13).fill(null), limit: 8192, stale: null,
      });
    } finally {
      server.close();
      rmSync(directory, { recursive: true, force: true });
    }
  });
