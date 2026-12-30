import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { dumpDom, dumpEnd, QUIET_CHROME_FLAGS } from "../../../../../packages/yukoncore/tests/headless-dom.mjs";
import { CHROMIUM, CHROMIUM_MISSING } from "../../../../../scripts/lib/test-chromium.mjs";

async function exercise(marker) {
  const url = location.href;
  const get = id => document.getElementById(id);
  const selection = getSelection();
  const select = (el, start, end) => {
    const range = document.createRange();
    if (start === undefined) range.selectNodeContents(el);
    else {
      range.setStart(el.firstChild, start);
      range.setEnd(el.firstChild, end);
    }
    selection.removeAllRanges();
    selection.addRange(range);
    return marker({ url });
  };
  const duplicate = select(get("two"), 0, 5);
  const phrase = select(get("phrase"));
  const refused = ["form", "masked", "edit", "hidden", "inert", "mixed", "field", "textbox", "details", "aria"].map(id => select(get(id)));
  get("edit").focus();
  refused.push(select(get("two")));
  get("edit").blur();
  selection.removeAllRanges();
  refused.push(marker({ url }));
  get("long").textContent = "z".repeat(1025);
  refused.push(select(get("long")));
  selection.removeAllRanges();
  const foreign = new Highlight();
  CSS.highlights.set("foreign", foreign);
  const shown = () => [...CSS.highlights].filter(([key]) => key !== "foreign")
    .flatMap(([name, group]) => [...group].map(range => [
      name.split("-").at(-1), range.startContainer.parentElement.id, range.toString(),
    ])).sort();
  const marks = [
    { id: "one", anchor: duplicate, color: "yellow" },
    { id: "two", anchor: phrase, color: "blue" },
  ];
  const apply = (serial, list = marks, jump = null) => marker({ url, marks: list, serial, jump });
  const result = { refused, first: apply(1, marks, "two"), shown: shown(),
    jumped: window.scrollY > 0, untouched: selection.rangeCount === 0 && !document.querySelector("mark") };
  const repaint = new Promise(resolve => {
    const add = Highlight.prototype.add;
    Highlight.prototype.add = function(range) {
      Highlight.prototype.add = add;
      resolve();
      return add.call(this, range);
    };
  });
  get("prefix").textContent = "inserted article content";
  get("two").replaceChildren("River delta");
  get("phrase").innerHTML = "<span>Great </span>river";
  await repaint;
  result.rerender = shown();
  marks[0].color = "pink";
  apply(3, [marks[0]]);
  apply(2);
  result.recolor = shown();
  get("two").setAttribute("contenteditable", "true");
  apply(4, [marks[0]]);
  result.removed = shown();
  get("two").removeAttribute("contenteditable");
  apply(5);
  history.pushState({}, "", "/other");
  result.stale = marker({ url });
  result.route = shown();
  history.replaceState({}, "", url);
  apply(6);
  apply(7, []);
  result.cleared = shown();
  const section = document.createElement("section");
  document.body.append(section);
  for (const id of ["east", "west"]) {
    const node = document.createElement("p");
    node.id = id;
    node.textContent = "x".repeat(64) + "Yukon" + "x".repeat(64);
    section.append(node);
  }
  const twin = [{ id: "third", anchor: select(get("west"), 64, 69), color: "green" }];
  section.prepend(get("west"));
  apply(8, twin);
  result.reordered = shown();
  get("west").remove();
  apply(9, twin);
  result.ambiguous = shown();
  apply(10, []);
  const scroll = document.createElement("section");
  scroll.style.cssText = "height:90px;overflow:auto";
  const chapter = document.createElement("p");
  chapter.style.whiteSpace = "pre";
  chapter.textContent = "A\n".repeat(150) + "Valley";
  scroll.append(chapter);
  document.body.append(scroll);
  const target = { id: "inside", anchor: select(chapter, 300, 306), color: "blue" };
  selection.removeAllRanges();
  scroll.scrollTop = 0;
  apply(11, [target], "inside");
  const highlight = [...CSS.highlights.values()].find(group => group.size);
  const rect = [...highlight][0].getBoundingClientRect();
  const box = scroll.getBoundingClientRect();
  result.nested = rect.top >= box.top && rect.bottom <= box.bottom && rect.bottom <= innerHeight;
  apply(12, []);
  result.kept = CSS.highlights.get("foreign") === foreign && document.adoptedStyleSheets.length === 0;
  return result;
}

test("marker follows the selected occurrence and drops stale, private and removed ranges",
  { skip: CHROMIUM_MISSING }, async () => {
    const page = readFileSync(new URL("./page.js", import.meta.url), "utf8");
    const end = dumpEnd();
    const directory = mkdtempSync(join(tmpdir(), "yukon-marker-"));
    const profile = join(directory, "profile");
    const server = createServer((req, res) => {
      if (req.url !== "/") return res.writeHead(404).end();
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
      res.end(`<!doctype html><body>
        <div id="prefix"></div><p id="one">River bank</p><p id="two">River delta</p>
        <form><span id="form">never</span></form>
        <div id="masked" style="-webkit-text-security:disc">secret</div>
        <div id="hidden" hidden>hidden</div><div id="inert" inert>inert</div>
        <p id="mixed">a<input type=password>b</p><textarea id="field">secret</textarea>
        <span id="textbox" role="textbox">secret</span><p id="edit" contenteditable>draft</p>
        <div id="details">Visible<details>private</details></div><p id="aria" role="TEXTBOX">secret</p>
        <p id="long"></p><div style="height:200vh"></div>
        <p id="phrase">Great <strong>river</strong></p>
        <script type="module">
          let result;
          try { result = await (${exercise})(${page}); }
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
        refused: Array(13).fill(null), first: ["one", "two"], jumped: true, untouched: true,
        shown: [["blue", "phrase", "Great river"], ["yellow", "two", "River"]],
        rerender: [["blue", "", "Great river"], ["yellow", "two", "River"]],
        recolor: [["pink", "two", "River"]], removed: [], stale: null, route: [], cleared: [], kept: true,
        reordered: [["green", "west", "Yukon"]], ambiguous: [], nested: true,
      });
    } finally {
      server.close();
      rmSync(directory, { recursive: true, force: true });
    }
  });
