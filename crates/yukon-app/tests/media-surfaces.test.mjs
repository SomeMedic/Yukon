import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const source = (name) => readFileSync(new URL("../assets/" + name, import.meta.url), "utf8");

function reader() {
  const window = {};
  runInNewContext(source("reader/install.js"), { window });
  const view = window[Symbol.for("yukon.reader")];
  const properties = new Map();
  view.bar = {};
  view.duration = {};
  view.minutes = 7;
  view.leading = "1.5";
  view.paper = null;
  view.scroller = { dataset: {}, style: { setProperty: (key, value) => properties.set(key, value) } };
  view.updateBar = (text) => { view.title = text.heading; };
  return { view, properties };
}

function style(theme, dark, locale = "ru") {
  return { look: { theme, dark, size: 2, font: "serif", locale }, palette: { ground: theme + "-" + dark } };
}

test("reader surfaces follow the six browser looks without touching document styles", () => {
  const { view, properties } = reader();
  for (const [theme, lights] of [["lagoon", [0, 3]], ["carbon", [0, 3]], ["canoe", [1, 2]]]) {
    for (const dark of [false, true]) {
      view.setLook(style(theme, dark));
      assert.equal(view.defaultPaper(), lights[Number(dark)]);
      assert.equal(view.scroller.dataset.theme, dark ? "dark" : "light");
      assert.equal(view.scroller.dataset.layout, theme);
      assert.equal(properties.get("--ground"), theme + "-" + dark);
      assert.equal(properties.get("--size"), "20px");
      assert.match(properties.get("--font"), /^Georgia,/);
      assert.equal(properties.get("--leading"), "1.5");
      assert.equal(view.title, "Чтение");
      assert.equal(view.duration.textContent, "7 минут чтения");
    }
  }
});

test("reader-only changes survive a palette push, and changed font preferences take priority", () => {
  const { view, properties } = reader();
  view.setLook(style("lagoon", true));
  view.paper = 1;
  view.leading = "1.75";
  view.look.font = "sans";
  view.look.size = 4;
  view.paint();
  assert.equal(properties.get("--ground"), "#ffefd2");
  assert.equal(view.scroller.dataset.theme, "light");
  view.setLook(style("carbon", true, "en"));
  assert.equal(properties.get("--ground"), "carbon-true");
  assert.equal(properties.get("--size"), "26px");
  assert.equal(properties.get("--font"), "var(--ui)");
  assert.equal(properties.get("--leading"), "1.75");
  assert.equal(view.duration.textContent, "7 min read");
  const next = style("carbon", true);
  next.look.size = 0;
  next.look.font = "sans";
  view.setLook(next);
  assert.equal(properties.get("--size"), "16px");
  view.setLook(style("carbon", true));
  assert.equal(properties.get("--font").startsWith("Georgia"), true);
  assert.equal(properties.get("--size"), "20px");
});

test("the video document player leaves site players, frames, audio, duplicate installs and errors alone", () => {
  const code = source("video-document.js");
  for (const condition of ["html", "frame", "audio", "disabled", "installed", "wrong-url", "error", "multiple"]) {
    class HTMLVideoElement {}
    const video = Object.assign(new HTMLVideoElement(), { controls: condition !== "disabled", error: condition === "error" });
    const window = {};
    window.top = condition === "frame" ? {} : window;
    const document = {
      contentType: condition === "html" ? "text/html" : condition === "audio" ? "audio/ogg" : "video/webm",
      body: { firstElementChild: video },
      querySelector: () => condition === "installed" ? {} : null,
      querySelectorAll: () => condition === "multiple" ? [video, video] : [video],
    };
    const location = { href: condition === "wrong-url" ? "https://example.org/movie" : "https://example.org/clip.webm" };
    const install = runInNewContext(code, { URL, window, document, location, HTMLVideoElement });
    assert.equal(install("ru"), false, condition);
    assert.equal(video.controls, condition !== "disabled", condition);
  }
});

function standalonePlayer() {
  class Element extends EventTarget {
    children = [];
    classList = { add() {}, remove() {} };
    style = { setProperty(name, value) { this[name] = value; } };
    dataset = {};
    get valueAsNumber() { return Number(this.value); }
    get firstChild() { return this.children[0]; }
    get firstElementChild() { return this.children[0]; }
    append(...nodes) { this.children.push(...nodes); }
    setAttribute(name, value) { this[name] = value; }
    attachShadow() { this.shadow = new Element(); return this.shadow; }
    replaceChildren(...nodes) { this.children = nodes; }
    add(option) { this.append(option); }
    remove() { this.removed = true; }
  }
  class HTMLVideoElement extends Element {}
  const video = Object.assign(new HTMLVideoElement(), {
    controls: true, volume: 0.8, duration: 1831, paused: true, currentTime: 758,
    videoWidth: 1920, videoHeight: 1080,
    textTracks: Object.assign([], { addEventListener() {} }),
    buffered: { length: 1, start: () => 0, end: () => 1200 },
  });
  const window = {};
  window.top = window;
  const location = { href: "https://example.org/Trail%20test.webm" };
  const document = Object.assign(new Element(), {
    contentType: "video/webm", body: new Element(),
    querySelector: () => null, querySelectorAll: () => [video],
    createElement: () => new Element(),
    createElementNS: (namespaceURI) => Object.assign(new Element(), { namespaceURI }),
  });
  document.body.append(video);
  const install = runInNewContext(source("video-document.js"), {
    URL, window, document, location, HTMLVideoElement, navigator: {}, history: { length: 1 },
    Option: class {}, CSSStyleSheet: class { replaceSync() {} }, AbortController, clearTimeout, setTimeout,
  });
  assert.equal(install("ru"), true);
  assert.equal(video.controls, false);
  const host = document.body.children.at(-1);
  const [timeline, transport] = host.shadow.firstChild.children.at(-1).children;
  return { host, timeline, transport, video };
}

test("a standalone video tracks playback, seeks, and returns to native controls on failure", () => {
  const { host, video, timeline } = standalonePlayer();
  const seek = timeline.children[1];
  assert.equal(timeline.firstChild.textContent, "12:38");
  assert.equal(timeline.children.at(-1).textContent, "30:31");
  assert.equal(Number(seek.max), 1831);
  assert.equal(Number(seek.value), 758);
  seek.value = "1592";
  seek.dispatchEvent(new Event("input"));
  assert.equal(video.currentTime, 1592);
  video.dispatchEvent(new Event("timeupdate"));
  assert.equal(timeline.firstChild.textContent, "26:32");
  video.dispatchEvent(new Event("error"));
  assert.equal(video.controls, true);
  assert.ok(host.removed);
});

test("video framing is uncropped by default and filling the window leaves playback untouched", () => {
  const { video, transport, host } = standalonePlayer();
  const settings = transport.children.find((node) => node.className === "settings").children.at(-1);
  assert.equal(video.style.objectFit, "contain");
  settings.value = "fill";
  settings.dispatchEvent(new Event("change"));
  assert.equal(video.style.objectFit, "cover");
  assert.equal(video.currentTime, 758);
  assert.equal(video.paused, true);
  settings.value = "fit";
  settings.dispatchEvent(new Event("change"));
  assert.equal(video.style.objectFit, "contain");
  settings.value = "native";
  settings.dispatchEvent(new Event("change"));
  assert.equal(video.controls, true);
  assert.ok(host.removed);
  assert.equal(video.style.objectFit, undefined);
  assert.equal(video.currentTime, 758);
  assert.equal(video.paused, true);
});
