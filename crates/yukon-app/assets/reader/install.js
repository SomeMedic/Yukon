
const KEY = Symbol.for("yukon.reader");
if (!window[KEY]) {
  const SIZES = [16,18,20,23,26];
  const FONTS = { serif: 'Georgia, Charter, "Iowan Old Style", serif', sans: 'var(--ui)' };
  const LABELS = {
    en: {
      heading: "Reading", exit: "Close Reader (Esc)", collapse: "Hide reading settings", smaller: "Smaller text", larger: "Larger text",
      font: "Typeface", spacing: "Line spacing", points: " pt", papers: ["White", "Sepia", "Slate", "Night"],
      time: (n) => n + " min read"
    },
    ru: {
      heading: "Чтение", exit: "Закрыть режим чтения (Esc)", collapse: "Скрыть настройки чтения", smaller: "Уменьшить текст", larger: "Увеличить текст",
      font: "Шрифт", spacing: "Интервал", points: " пт", papers: ["Белый", "Сепия", "Сланцевый", "Ночной"],
      time(n) {
        const forms = { one: "минута", few: "минуты", many: "минут" };
        return n + " " + (forms[new Intl.PluralRules("ru").select(n)] || "минут") + " чтения";
      }
    },
    "zh-Hans": {
      heading: "阅读", exit: "退出阅读 (Esc)", collapse: "收起阅读设置", smaller: "缩小文字", larger: "放大文字",
      font: "字体", spacing: "行距", points: " 磅", papers: ["白色", "棕褐色", "石板灰", "夜间"],
      time: (n) => "阅读时间 " + n + " 分钟"
    }
  };
  const SHEET = `
:host{all:initial !important;display:block !important;position:fixed !important;inset:0 !important;width:auto !important;height:auto !important;max-width:none !important;max-height:none !important;margin:0 !important;padding:0 !important;border:0 !important;overflow:hidden !important;z-index:2147483647 !important;background:none !important;contain:strict !important;visibility:visible !important;opacity:1 !important}
.scroller{position:absolute;inset:0;overflow-x:hidden;overflow-y:auto;outline:none;background:var(--ground);color:var(--ink);color-scheme:light;--ui:-apple-system,BlinkMacSystemFont,system-ui,sans-serif;--wash:color-mix(in srgb,var(--ink) 4.6%,transparent);--edge:var(--rule);--aside:var(--quiet);--code:var(--wash);--radius:21px;--tile:14px;--width:min(709px,calc(100vw - 392px));-webkit-font-smoothing:auto;text-rendering:optimizeLegibility}
.scroller[data-theme=dark]{color-scheme:dark;--wash:color-mix(in srgb,var(--ink) 7.5%,transparent)}
.scroller[data-layout=carbon]{--radius:10px;--tile:7px}
.scroller[data-layout=canoe]{--radius:15px;--tile:2px;--edge:color-mix(in srgb,var(--ink) 38%,transparent)}
.column{box-sizing:border-box;width:var(--width);margin:0 auto;padding:52px 0 160px;position:relative;right:100px;font-family:var(--font);font-size:var(--size);line-height:var(--leading);overflow-wrap:anywhere}
.masthead{margin:0 0 12.5px}
.headline{font-family:var(--font);font-size:clamp(32px,6vw,53px);font-weight:700;line-height:1.18;letter-spacing:-.047em;margin:16px 0 0}
.credit{display:flex;align-items:center;flex-wrap:wrap;gap:11px;font:400 14px/20px var(--ui);color:var(--quiet);margin:0}
.credit strong{font:600 15px/20px var(--ui);color:var(--ink);max-width:100%;overflow-wrap:anywhere}
.credit span::before{content:"";display:inline-block;vertical-align:.22em;width:3px;height:3px;border-radius:50%;background:var(--quiet);margin-right:11px}
.mountains{width:33px;height:16px;background:var(--paint);clip-path:path("M2.5 12.8L6 8.5L9 10L11.5 8.8L12.3 9.2L10.3 12Q9 13.6 10 15.4H3.8Q.9 15.4 2.5 12.8ZM6.7 7.6L9.1 4.9Q10.1 3.5 11.4 4.9L13.6 7.6L13 8.4L11.5 7.6L9 8.8ZM15.9 5.8L19.2 1.3Q20.6 -.1 21.9 1.3L25.3 5.8L23 6.9L20.5 5.7L18 6.9ZM11.2 12.8L15.2 6.8L18 8.2L20.5 7L23 8.2L26 6.8L30.6 12.8Q32.3 15.4 29.4 15.4H12.5Q9.6 15.4 11.2 12.8Z")}
.body p{margin:0 0 1.2em;line-height:calc(var(--leading) - .05)}
.body .lead{font-size:1.05em;line-height:calc(var(--leading) / 1.05);margin-bottom:21.5px}
.body h1,.body h2,.body h3,.body h4,.body h5,.body h6{font-family:var(--font);line-height:1.3;margin:1.8em 0 .6em;}
.body h1{font-size:1.45em;}
.body h2{font-size:1.3em;}
.body h3{font-size:1.15em;}
.body h4,.body h5,.body h6{font-size:1em;}
.body a{color:inherit;text-decoration:underline;text-decoration-color:var(--quiet);text-underline-offset:3px;}
.body a:hover{text-decoration-color:var(--ink);}
.body img,.body video,.body iframe,.body svg{max-width:100%;}
.body img,.body video{height:auto;display:block;margin:1.5em auto;border-radius:var(--tile);}
.body iframe{display:block;width:100%;aspect-ratio:16/9;height:auto;border:0;margin:1.5em 0;}
.body blockquote{margin:1.5em 0;padding:0 0 0 1.1em;border-left:3px solid var(--rule);color:var(--aside);}
.body ul,.body ol{margin:0 0 1.2em;padding-left:1.4em;}
.body ul{list-style:disc outside;}
.body ol{list-style:decimal outside;}
.body li{margin:.3em 0;}
.body li>ul,.body li>ol{margin-bottom:0;}
.body pre,.body code,.body kbd,.body samp{font-family:ui-monospace, "SF Mono", Menlo, monospace;font-size:.82em;}
.body pre{background:var(--code);padding:14px 16px;border-radius:8px;overflow:auto;line-height:1.5;}
.body :not(pre)>code{background:var(--code);padding:.1em .35em;border-radius:4px;}
.body hr{border:0;border-top:1px solid var(--rule);margin:2.4em 0;}
.body table{border-collapse:collapse;display:block;overflow-x:auto;max-width:100%;font:400 15px/1.5 -apple-system, BlinkMacSystemFont, system-ui, "Helvetica Neue", sans-serif;margin:0 0 1.2em;}
.body th,.body td{border-bottom:1px solid var(--rule);padding:8px 12px 8px 0;text-align:left;vertical-align:top;}
.body th{font-weight:600;}
.body sup,.body sub{line-height:0;}
.body details{margin:0 0 1.2em;}
.body summary{cursor:pointer;}
.body figure{margin:21.5px 0 20px}
.body figure img,.body figure video{margin:0 auto}
.body figure.lead-art img{width:100%;height:clamp(145px,32vw,235px);object-fit:cover}
.body figcaption{font:500 13px/15px var(--ui);color:var(--quiet);margin-top:10px}
.bar{position:fixed;top:49px;left:calc(50% + var(--width)/2 - 55px);z-index:1;display:flex;flex-direction:column;gap:17px;box-sizing:border-box;padding:18px;width:224px;border-radius:var(--radius);background:var(--panel);border:1px solid var(--edge);box-shadow:0 7px 38px #00000017;font:400 14px/1.25 var(--ui);max-height:calc(100vh - 65px);overflow:auto}
.bar button,.bar select,.reopen{appearance:none;box-sizing:border-box;display:inline-flex;align-items:center;justify-content:center;color:inherit;border:none;font:inherit;padding:0;background:none;border-radius:6px;cursor:pointer}
.bar button:hover,.bar select:hover{background:var(--wash)}
.bar button:focus-visible,.bar select:focus-visible,.reopen:focus-visible{outline:2px solid var(--paint);outline-offset:1px}
.bar button:disabled{opacity:.35;cursor:default}
.bar .top,.bar .size,.bar .line,.bar .chips{display:flex;align-items:center;justify-content:space-between}
.bar .top{font-size:16px;font-weight:600;height:19px}
.bar .close{position:relative;width:23px;height:23px;color:var(--quiet);margin-right:-5px}
.bar .close::before,.bar .close::after{content:"";position:absolute;width:14px;height:1.5px;border-radius:1px;background:currentColor;transform:rotate(45deg)}
.bar .close::after{transform:rotate(-45deg)}
.bar .size{width:100%;height:40px;flex-shrink:0;background:var(--wash);border-radius:10px;font-weight:500}
.bar .smaller,.bar .larger{width:38px;height:40px;font-size:15px}
.bar .larger{font-size:22px;width:44px}
.bar .face{position:relative;height:20px}
.bar .face::before,.bar .face::after{content:"";position:absolute;right:3px;top:10px;width:5px;height:5px;border:solid currentColor;border-width:0 1.5px 1.5px 0;transform:rotate(45deg);pointer-events:none}
.bar .face::before{top:4px;transform:rotate(225deg)}
.bar .font{font:400 17px/20px var(--font);width:100%;letter-spacing:-.047em}
.bar .line{border-top:1px solid var(--rule);padding-top:17px;line-height:17px}
.bar .line::before{content:"";background:currentColor;height:1px;width:14px;border-radius:1px;box-shadow:0 -3px currentColor,0 3px currentColor;margin:0 10px 0 1px}
.bar .leading{font-weight:600;color:var(--paint);margin-left:auto;padding-left:5px;text-align:right}
.bar .chip{width:37px;height:37px;border:2px solid transparent;border-radius:50%;padding:1px}
.bar .chip::after{content:"";width:100%;height:100%;border-radius:50%;background:var(--dot);box-shadow:inset 0 0 0 1px #0000002b}
.bar .chip[aria-pressed=true]{border-color:var(--paint)}
.reopen{position:fixed;top:14px;right:14px;padding:8px 13px;z-index:1;font:600 15px/1.2 var(--ui);color:var(--ink);background:var(--panel);border:1px solid var(--edge);border-radius:20px}
.scroller.folded .column{width:min(709px,calc(100vw - 48px));right:0;padding-top:64px}
.scroller.folded .bar,.scroller:not(.folded) .reopen{display:none}
@media(max-width:839px),(max-height:360px){
.scroller:not(.folded) .column{width:min(709px,calc(100vw - 48px));right:0;padding-top:24px}
.bar{position:relative;inset:auto;margin:20px auto 0;max-height:none;width:min(calc(100vw - 28px),320px);gap:12px;padding:15px}
.bar .line{padding-top:12px}
}
@media(prefers-contrast:more){.scroller{--quiet:var(--ink)!important;--edge:currentColor}}
@media(forced-colors:active){.bar .chip[aria-pressed=true]{outline:2px solid Highlight}.bar .chip::after{forced-color-adjust:none}}
`;
  const MAX_MARKED = 40000;
  const ICON_MAX = 48;
  const LAZY = ["data-src", "data-srcset", "data-lazy-src", "data-original", "data-lazy", "data-url"];
  const isIcon = (img) => img.complete && img.naturalWidth > 0 && img.naturalWidth < ICON_MAX && img.naturalHeight < ICON_MAX && !LAZY.some((name) => img.hasAttribute(name)) && !(img.parentElement?.textContent || "").trim();
  const UNMARKED = /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|SOURCE|TRACK|PARAM|BR|WBR|META|LINK)$/;
  const SCREEN_READER_ONLY = /(^|[\s_-])(sr-only|visually-?hidden|screen-reader-text|a11y-hidden|offscreen)($|[\s_-])/i;
  const CLUTTER = "script,style,link,meta,noscript,template,button,input,select,textarea,nav,aside,dialog,[hidden],[aria-hidden=true]";
  const make = (tag, cls, text) => {
    const el = document.createElement(tag);
    if (cls) el.className = cls;
    if (text) el.textContent = text;
    return el;
  };
  const same = (a, b) => (a || "").replace(/\s+/g, " ").trim().toLowerCase() === (b || "").replace(/\s+/g, " ").trim().toLowerCase();
  const r = (window[KEY] = {
    host: null,
    scroller: null,
    bar: null,
    url: "",
    shown: false,
    saved: null,
    readTop: 0,
    look: { dark: false, size: 1, font: "serif" },
    styled: false,
    report(extra) {
      return Object.assign({ active: this.shown, look: this.styled ? Object.assign({}, this.look) : undefined }, extra || {});
    },
    check(isProbablyReaderable) {
      let readerable = false;
      try {
        readerable = !!document.body && isProbablyReaderable(document);
      } catch (e) {}
      return this.report({ readerable: readerable || this.shown });
    },
    state() {
      if (this.shown && !this.host.isConnected) this.hide();
      return this.report();
    },
    mark(clone) {
      const live = document.body ? Array.from(document.body.getElementsByTagName("*")) : [];
      const copy = clone.body ? Array.from(clone.body.getElementsByTagName("*")) : [];
      if (live.length !== copy.length || live.length > MAX_MARKED) return;
      let hiddenRoot = null;
      const gone = [];
      for (let i = 0; i < live.length; i++) {
        const el = live[i], twin = copy[i];
        if (hiddenRoot && hiddenRoot.contains(el)) continue;
        if (el.tagName === "IMG") {
          if (isIcon(el)) {
            gone.push(twin);
            continue;
          }
          const src = el.currentSrc;
          if (src && !src.startsWith("data:") && el.naturalWidth > 2) {
            twin.setAttribute("src", src);
            twin.removeAttribute("srcset");
            twin.removeAttribute("sizes");
            twin.removeAttribute("loading");
            const picture = twin.parentElement;
            if (picture && picture.tagName === "PICTURE") for (const source of Array.from(picture.querySelectorAll("source"))) source.remove();
          }
        }
        if (UNMARKED.test(el.tagName) || el.closest("details:not([open])")) continue;
        const cls = el.getAttribute("class") || "";
        const hidden = SCREEN_READER_ONLY.test(cls) || (typeof el.checkVisibility === "function" && !el.checkVisibility() && !el.querySelector("p"));
        if (hidden) {
          hiddenRoot = el;
          gone.push(twin);
        }
      }
      for (const twin of gone) twin.remove();
    },
    extract(Readability) {
      try {
        const clone = document.cloneNode(true);
        this.mark(clone);
        const article = new Readability(clone, { serializer: (el) => el, charThreshold: 400 }).parse();
        return article && article.content && (article.length || 0) >= 200 ? article : null;
      } catch (e) {
        return null;
      }
    },
    tidy(body, title, author) {
      for (const el of Array.from(body.querySelectorAll(CLUTTER))) el.remove();
      for (const form of Array.from(body.querySelectorAll("form"))) if (!form.querySelector("p")) form.remove();
      for (const img of Array.from(body.querySelectorAll("img"))) {
        const src = img.getAttribute("src") || "";
        if (!src || (src.startsWith("data:") && src.length < 200)) img.remove();
        else {
          img.removeAttribute("loading");
          img.setAttribute("decoding", "async");
        }
      }
      for (const video of Array.from(body.querySelectorAll("video"))) {
        video.removeAttribute("autoplay");
        video.setAttribute("controls", "");
        video.setAttribute("preload", "metadata");
      }
      for (const frame of Array.from(body.querySelectorAll("iframe"))) {
        frame.removeAttribute("width");
        frame.removeAttribute("height");
        frame.setAttribute("loading", "lazy");
      }
      const first = body.querySelector("h1, h2");
      if (first && same(first.textContent, title)) first.remove();
      if (author) {
        const leading = Array.from(body.querySelectorAll("p, div, span, address")).slice(0, 8);
        const credit = leading.find((el) => same(el.textContent.replace(/^\s*by\s+/i, ""), author));
        if (credit) credit.remove();
      }
      const boxes = body.querySelectorAll("figure, picture, div, section, p");
      for (let i = boxes.length - 1; i >= 0; i--) {
        const box = boxes[i];
        if (!box.textContent.trim() && !box.querySelector("img, video, audio, iframe, svg, canvas, table, hr, math")) box.remove();
      }
    },
    button(cls, text, title, run) {
      const b = make("button", cls, text);
      b.type = "button";
      b.title = title;
      b.setAttribute("aria-label", title);
      b.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        run();
      });
      return b;
    },
    build(article) {
      const host = document.createElement("yukon-reader");
      const shadow = host.attachShadow({ mode: "closed" });
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(SHEET);
      shadow.adoptedStyleSheets = [sheet];
      const scroller = make("div", "scroller");
      scroller.tabIndex = -1;
      const page = make("article", "column");
      if (article.lang) page.lang = article.lang;
      if (article.dir) page.dir = article.dir;
      const title = (article.title || document.title || "").trim();
      const words = (article.textContent || "").trim().split(/\s+/).length;
      const minutes = Math.max(1, Math.round(words / 230));
      const author = (article.byline || "").replace(/\s+/g, " ").trim();
      const head = make("header", "masthead");
      const credit = make("div", "credit");
      this.minutes = minutes;
      this.duration = make("span");
      credit.append(make("i", "mountains"), make("strong", "", location.hostname || article.siteName || document.title));
      if (author) credit.append(make("span", "", author));
      credit.append(this.duration);
      head.append(credit);
      if (title) head.append(make("h1", "headline", title));
      const body = make("div", "body");
      body.append(document.importNode(article.content, true));
      this.tidy(body, title, author);
      body.querySelector("p")?.classList.add("lead");
      const cover = body.querySelector("figure img");
      if (cover) {
        const fit = () => {
          if (cover.naturalWidth >= 1.6 * cover.naturalHeight) cover.closest("figure")?.classList.add("lead-art");
        };
        if (cover.complete) fit();
        else cover.addEventListener("load", fit, { once: true });
      }
      page.append(head, body);
      this.leading = "1.5";
      this.paper = null;
      this.source = null;
      const bar = this.controls();
      scroller.classList.toggle("folded", matchMedia("(max-width:839px),(max-height:360px)").matches);
      scroller.append(bar, this.reopen, page);
      shadow.append(scroller);
      shadow.addEventListener("click", (e) => {
        const link = e.target && e.target.closest ? e.target.closest("a[href]") : null;
        const href = link ? link.getAttribute("href") || "" : "";
        if (!href.startsWith("#") || href.length < 2) return;
        const id = decodeURIComponent(href.slice(1));
        const target = shadow.getElementById(id) || shadow.querySelector('[name="' + CSS.escape(id) + '"]');
        if (!target) return;
        e.preventDefault();
        target.scrollIntoView({ block: "start" });
      });
      this.host = host;
      this.scroller = scroller;
      this.bar = bar;
      this.readTop = 0;
      this.url = location.href;
    },
    controls() {
      const bar = make("aside", "bar");
      const top = make("div", "top");
      const heading = this.button("collapse", "", "", () => {
        this.scroller.classList.add("folded");
        this.reopen.focus({ preventScroll: true });
      });
      const close = this.button("close", "", "", () => this.hide());
      this.reopen = this.button("reopen", "Aa", "", () => {
        this.scroller.classList.remove("folded");
        close.focus();
      });
      top.append(heading, close);
      const size = make("div", "size");
      const step = (delta) => {
        this.look.size = Math.max(0, Math.min(SIZES.length - 1, this.look.size + delta));
        this.paint();
      };
      const smaller = this.button("smaller", "A", "", () => step(-1));
      const larger = this.button("larger", "A", "", () => step(1));
      const value = make("output");
      size.append(smaller, value, larger);
      const selector = (name, entries, run) => {
        const list = make("select", name);
        for (const [key, text] of entries) {
          const option = make("option", "", text);
          option.value = key;
          list.append(option);
        }
        list.addEventListener("change", () => { run(list.value); this.paint(); });
        return list;
      };
      const face = make("div", "face");
      const font = selector("font", [["serif", "Georgia"], ["sans", "Sans-serif"]], (key) => { this.look.font = key; });
      face.append(font);
      const line = make("label", "line");
      const spacing = make("span");
      const leading = selector("leading", ["1.25", "1.5", "1.75", "2"].map((n) => [n, n]), (value) => { this.leading = value; });
      line.append(spacing, leading);
      const chips = make("div", "chips");
      const colors = ["#fff", "#ffefd2", "#384355", "#10131b"];
      const buttons = colors.map((color, index) => {
        const chip = this.button("chip", "", "", () => {
          this.paper = index === this.paper || index === this.defaultPaper() ? null : index;
          this.paint();
        });
        chip.style.setProperty("--dot", color);
        chips.append(chip);
        return chip;
      });
      bar.append(top, size, face, line, chips);
      this.updateBar = (text) => {
        const label = (el, title) => {
          el.title = title;
          el.setAttribute("aria-label", title);
        };
        heading.textContent = text.heading;
        label(bar, text.heading);
        label(heading, text.collapse);
        label(close, text.exit);
        label(this.reopen, text.heading);
        label(smaller, text.smaller);
        label(larger, text.larger);
        label(font, text.font);
        font.value = this.look.font;
        smaller.disabled = this.look.size === 0;
        larger.disabled = this.look.size === SIZES.length - 1;
        value.textContent = SIZES[this.look.size] + text.points;
        spacing.textContent = text.spacing;
        for (const option of leading.options) option.textContent = this.look.locale === "ru" ? option.value.replace(".", ",") : option.value;
        leading.value = this.leading;
        for (const [i, chip] of buttons.entries()) {
          label(chip, text.papers[i]);
          chip.setAttribute("aria-pressed", String(i === (this.paper ?? this.defaultPaper())));
        }
      };
      return bar;
    },
    defaultPaper() {
      const canoe = this.look.theme === "canoe";
      return this.look.dark ? (canoe ? 2 : 3) : (canoe ? 1 : 0);
    },
    paint() {
      if (!this.scroller) return;
      const scroller = this.scroller;
      const { theme, locale, dark, size, font } = this.look;
      const text = LABELS[locale] || LABELS.en;
      const paper = this.paper;
      const palette = { ...this.palette };
      if (paper !== null) {
        const night = paper >= 2;
        palette.ground = ["#fff", "#ffefd2", "#384355", "#10131b"][paper];
        palette.ink = night ? "#fafafa" : "#192832";
        palette.quiet = night ? "#c4c9d1" : "#5d5b50";
        palette.panel = night ? "#232e3c" : "#fff";
        palette.rule = night ? "#ffffff24" : "#0000001f";
        palette.paint = night ? "#a8d5ff" : "#0060bd";
      }
      scroller.dataset.theme = (paper === null ? dark : paper >= 2) ? "dark" : "light";
      scroller.dataset.layout = theme;
      for (const [key, color] of Object.entries(palette)) scroller.style.setProperty("--" + key, color);
      scroller.style.setProperty("--size", SIZES[size] + "px");
      scroller.style.setProperty("--font", FONTS[font]);
      scroller.style.setProperty("--leading", this.leading);
      this.duration.textContent = text.time(this.minutes);
      this.bar.lang = locale;
      this.updateBar(text);
    },
    setLook(message) {
      const source = message.look;
      const previous = this.source;
      const next = { ...source };
      if (previous?.size === source.size) next.size = this.look.size;
      if (previous?.font === source.font) next.font = this.look.font;
      if (previous?.theme !== source.theme || previous?.dark !== source.dark) this.paper = null;
      this.source = source;
      this.palette = message.palette;
      next.size = Math.max(0, Math.min(SIZES.length - 1, Math.round(Number(next.size) || 0)));
      next.font = next.font === "sans" ? "sans" : "serif";
      this.look = next;
      this.styled = true;
      this.paint();
      return this.report();
    },
    onKey(e) {
      if (!r.shown) return;
      if (e.type === "keydown" && e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        e.stopImmediatePropagation();
        r.hide();
        return;
      }
      if (e.composedPath().includes(r.host)) e.stopImmediatePropagation();
    },
    show() {
      const root = document.documentElement;
      this.saved = {
        overflow: root.style.getPropertyValue("overflow"),
        priority: root.style.getPropertyPriority("overflow"),
        inert: document.body ? document.body.inert : false,
        focus: document.activeElement,
      };
      root.style.setProperty("overflow", "hidden", "important");
      if (document.body) document.body.inert = true;
      root.appendChild(this.host);
      try {
        this.host.popover = "manual";
        this.host.showPopover();
      } catch (e) {}
      this.scroller.scrollTop = this.readTop;
      this.scroller.focus({ preventScroll: true });
      window.addEventListener("keydown", this.onKey, true);
      window.addEventListener("keypress", this.onKey, true);
      this.shown = true;
    },
    hide() {
      if (!this.shown) return this.report();
      this.shown = false;
      window.removeEventListener("keydown", this.onKey, true);
      window.removeEventListener("keypress", this.onKey, true);
      this.readTop = this.scroller.scrollTop;
      try {
        this.host.hidePopover();
      } catch (e) {}
      this.host.remove();
      const root = document.documentElement;
      const saved = this.saved || {};
      if (saved.overflow) root.style.setProperty("overflow", saved.overflow, saved.priority);
      else root.style.removeProperty("overflow");
      if (document.body) document.body.inert = !!saved.inert;
      if (saved.focus && saved.focus.isConnected && saved.focus.focus) saved.focus.focus({ preventScroll: true });
      this.saved = null;
      return this.report();
    },
    open(Readability, look) {
      if (this.shown) return this.setLook(look);
      if (!this.host || this.url !== location.href) {
        const article = this.extract(Readability);
        if (!article) return this.report({ noArticle: true });
        this.build(article);
      }
      this.setLook(look);
      this.show();
      return this.report();
    },
    toggle(Readability, look) {
      return this.shown ? this.hide() : this.open(Readability, look);
    },
  });
}

