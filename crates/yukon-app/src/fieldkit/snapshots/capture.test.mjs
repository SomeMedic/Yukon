import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

test("offline copies omit private and hidden fields and mark truncated text", {skip: CHROMIUM_MISSING}, async () => {
  const capture = readFileSync(new URL("./capture.js", import.meta.url), "utf8");
  const end = dumpEnd();
  const server = createServer((req, res) => {
    if (req.url !== "/") return res.writeHead(404).end();
    res.writeHead(200, {"Content-Type":"text/html; charset=utf-8"});
    res.end(`<!doctype html><p>Yukon <b>River</b></p>
      <form><p>account</p><input value="password"></form>
      <p contenteditable>draft</p><p style="opacity:0">invisible</p>
      <p hidden>hidden</p><span aria-hidden="true">private</span>
      <details><summary>Visible</summary>hidden</details>
      <p style="-webkit-text-security:disc">masked</p>
      <script>
        const capture = () => ${capture};
        const initial = capture();
        document.body.append("z".repeat(97000));
        const long = capture();
        const result = [initial.text, initial.truncated, long.truncated, long.text.length <= 96000];
        document.body.replaceChildren(Object.assign(document.createElement("pre"),
          { textContent: encodeURIComponent(JSON.stringify(result)) }));
        ${end.script}
      </script>`);
  });
  const directory = mkdtempSync(join(tmpdir(), "yukon-snapshots-"));
  try {
    await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
    const profile = join(directory, "profile");
    const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
      "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", `--user-data-dir=${profile}`, "--dump-dom",
      `http://127.0.0.1:${server.address().port}/`], { marker:end.marker, profile });
    assert.deepEqual(JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1])),
      ["Yukon River\nVisible", false, true, true]);
  } finally {
    server.close();
    rmSync(directory, { recursive:true, force:true });
  }
});
