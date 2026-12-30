import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

function exercise(read) {
  const url = location.href;
  const body = document.body;
  const pre = document.createElement("pre");
  pre.append('{"name":', '"Юкон 🍁",', '"large":11223344556677889900}');
  body.replaceChildren(" \n", pre, "\n");
  const size = new TextEncoder().encode(pre.textContent).length;
  const valid = read(url, size);
  const stale = read(url + "#stale", size);
  const large = read(url, size - 1);
  const refused = [];
  for (const html of [
    "<pre></pre>",
    "<pre>[0]</pre><pre>[1]</pre>",
    "<pre>[2]</pre> and other content",
    "<pre><textarea>3</textarea></pre>",
    "<pre><input type=password value=4></pre>",
    "<pre style='opacity:0'>5</pre>",
    "<pre style='-webkit-text-security:disc'>6</pre>",
    "<pre aria-hidden=true>7</pre>",
    "<pre aria-hidden=TRUE>[0]</pre>",
    "<pre role=TEXTBOX>[1]</pre>",
    "<pre inert>8</pre>",
    "<pre contenteditable>9</pre>",
    "<pre hidden>10</pre>",
    "<pre style='visibility:hidden'>11</pre>",
    "<pre>12<span hidden>3</span></pre>",
  ]) {
    body.innerHTML = html;
    refused.push(read(url, size));
  }
  body.replaceChildren(pre);
  pre.replaceChildren('"\ud800"');
  refused.push(read(url, size));
  pre.replaceChildren(...Array(1025).fill("1"));
  const fragmented = read(url, 2048);
  return { valid, stale, large, refused, fragmented };
}

test("JSON reads only one visible plain document, preserving number precision and bounding UTF-8 bytes",
  { skip: CHROMIUM_MISSING }, async () => {
    const script = readFileSync(new URL("./page.js", import.meta.url), "utf8");
    const directory = mkdtempSync(join(tmpdir(), "yukon-json-"));
    const profile = join(directory, "profile");
    const end = dumpEnd();
    const html = `<!doctype html><body><script type="module">
      let result;
      try { result = (${exercise})(${script}); }
      catch (error) { result = String(error.stack); }
      document.body.replaceChildren(Object.assign(document.createElement("pre"),
        { textContent: encodeURIComponent(JSON.stringify(result)) }));
      ${end.script}
    </script>`;
    try {
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--host-resolver-rules=MAP * ~NOTFOUND", "--user-data-dir=" + profile,
        "--virtual-time-budget=2000", "--dump-dom", "data:text/html;charset=utf-8," + encodeURIComponent(html)],
      { marker: end.marker, profile });
      assert.deepEqual(JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1])), {
        valid: '{"name":"Юкон 🍁","large":11223344556677889900}',
        stale: null, large: false, refused: Array(16).fill(null), fragmented: false,
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
