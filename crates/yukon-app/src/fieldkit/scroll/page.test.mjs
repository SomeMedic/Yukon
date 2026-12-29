import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

async function exercise(open, incoming, outgoing) {
  const url = location.href;
  const token = "42";
  const key = Symbol.for("yukon.split-sync");
  const root = document.scrollingElement;
  const room = root.scrollHeight - root.clientHeight;
  const start = open({ url, token });
  const call = globalThis[key];
  const stale = call("other", "set", 0, 1);
  const waiting = call(token, "wait", 0);
  const applied = call(token, "set", 0, incoming);
  const received = root.scrollTop;
  const noEcho = await waiting;
  const motion = call(token, "wait", 0);
  window.scrollTo({ top: outgoing * room, behavior: "instant" });
  const conflict = call(token, "set", 0, 0);
  const event = await motion;
  const untouched = root.scrollTop;
  const invalid = call(token, "set", event.version, 1.5);
  const pending = call(token, "wait", event.version);
  const stopped = call(token, "stop");
  const aborted = await pending;
  const removed = !globalThis[key];
  open({ url, token: "second" });
  location.hash = "other";
  const staleURL = globalThis[key]("second", "set", 0, 0);
  return { start, room, stale, applied, received, noEcho, conflict, event, untouched,
    invalid, stopped, aborted, removed, staleURL };
}

test("Split Sync transfers both ways without echoes and refuses old documents and competing scrolls",
  { skip: CHROMIUM_MISSING }, async () => {
    const directory = mkdtempSync(join(tmpdir(), "yukon-split-sync-"));
    const page = readFileSync(new URL("./page.js", import.meta.url), "utf8");
    const run = async (height, incoming, outgoing) => {
      const profile = join(directory, "profile-" + height);
      const file = join(directory, height + ".html");
      const end = dumpEnd();
      writeFileSync(file, `<!doctype html><meta charset="utf-8"><style>
        html { scroll-behavior: smooth } body { margin: 0; height: ${height}px }
        </style><body><script>
        (${exercise})(${page}, ${incoming}, ${outgoing}).catch(error => String(error.stack)).then(result => {
          document.body.replaceChildren(Object.assign(document.createElement("pre"),
            { textContent: encodeURIComponent(JSON.stringify(result)) }));
          ${end.script}
        });
        </script>`);
      const dom = await dumpDom(CHROMIUM, ["--headless", "--disable-gpu", ...QUIET_CHROME_FLAGS,
        "--virtual-time-budget=3000", "--host-resolver-rules=MAP * ~NOTFOUND",
        `--user-data-dir=${profile}`, "--dump-dom", pathToFileURL(file).href], { marker: end.marker, profile });
      const result = JSON.parse(decodeURIComponent(/<pre>([^<]+)<\/pre>/.exec(dom)[1]));
      assert.ok(result.room > 0, JSON.stringify(result));
      assert.deepEqual(result.start, { version: 0, ratio: 0 });
      assert.equal(result.stale, null);
      assert.equal(result.applied, true);
      assert.ok(Math.abs(result.received - result.room * incoming) <= 1);
      assert.equal(result.noEcho.version, 0);
      assert.equal(result.conflict, false);
      assert.equal(result.event.version, 1);
      assert.ok(Math.abs(result.untouched - result.room * outgoing) <= 1);
      assert.equal(result.invalid, null);
      assert.equal(result.stopped, true);
      assert.equal(result.aborted, null);
      assert.equal(result.removed, true);
      assert.equal(result.staleURL, null);
      return result.event.ratio;
    };
    try {
      const down = await run(3200, 0, 0.72);
      const up = await run(10500, down, 0.33);
      await run(3201, up, 1);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
