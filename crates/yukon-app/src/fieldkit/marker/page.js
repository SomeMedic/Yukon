({ url, marks, serial, jump }) => {
  if (window !== top || location.href !== url || !document.body || !CSS.highlights) return null;
  const blocked = "form,input,textarea,select,option,button,iframe,object,embed,canvas,script,style,noscript,template,[contenteditable],[role~=form i],[role~=textbox i],[role~=searchbox i],[role~=combobox i],[role~=spinbutton i],[hidden],[inert],[aria-hidden=true i]";
  const index = selection => {
    const tree = document.createTreeWalker(document.body);
    const spans = [];
    const chunks = [];
    let length = 0;
    let start;
    let end;
    let remaining = 24000;
    let node = tree.currentNode;
    while (node && remaining-- > 0 && length < 350000) {
      let descend = false;
      const closed = node.parentElement?.matches("details:not([open])") && node.localName !== "summary";
      if (!closed && node.nodeType === Node.ELEMENT_NODE) {
        const style = getComputedStyle(node);
        descend = !node.isContentEditable && !node.matches(blocked) &&
          style.display !== "none" && style.visibility === "visible" && style.contentVisibility !== "hidden" &&
          style.opacity !== "0" && (!style.webkitTextSecurity || style.webkitTextSecurity === "none");
      }
      if (closed || (!descend && node.nodeType === Node.ELEMENT_NODE)) {
        if (selection?.intersectsNode(node)) return null;
        chunks.push("\0");
        length++;
      } else if (node.nodeType === Node.TEXT_NODE && node.length) {
        const part = node.substringData(0, 350000 - length);
        if (selection?.intersectsNode(node)) {
          const left = node === selection.startContainer ? selection.startOffset : 0;
          const right = node === selection.endContainer ? selection.endOffset : node.length;
          if (right > part.length) return null;
          if (left < right) {
            start ??= length + left;
            end = length + right;
          }
        }
        spans.push({ node, offset: length });
        chunks.push(part);
        length += part.length;
      }
      node = descend ? tree.firstChild() : null;
      if (!node) {
        do { node = tree.nextSibling(); } while (!node && tree.parentNode());
      }
    }
    if (selection && (start === undefined || end - start > 1024 ||
        (node && selection.comparePoint(node, 0) !== 1))) return null;
    return { text: chunks.join(""), spans, start, end };
  };
  const fingerprint = text => {
    let value = 2166136261;
    for (let i = 0; i < text.length; i++) value = Math.imul(value ^ text.charCodeAt(i), 16777619);
    return value >>> 0;
  };
  const locate = ({ text, spans }, quote, anchor, start) => {
    const matches = [];
    let span = 0;
    for (let at = text.indexOf(quote); at >= 0; at = text.indexOf(quote, at + 1)) {
      if (matches.length >= 2048) return null;
      const end = at + quote.length;
      const left = fingerprint(text.slice(Math.max(0, at - 32), at));
      const right = fingerprint(text.slice(end, end + 32));
      while (span + 1 < spans.length && spans[span + 1].offset <= at) span++;
      const id = spans[span].node.parentElement.closest("[id]")?.id;
      const scope = id && id.length < 128 ? fingerprint(id) : null;
      matches.push({ at, left, right, scope, order: matches.length });
    }
    const count = matches.length;
    if (!anchor) {
      const match = matches.find(item => item.at === start);
      return match && { text: quote, left: match.left, right: match.right, scope: match.scope, order: match.order, count };
    }
    if (!count) return null;
    if (count === 1 && anchor.count === 1) return matches[0];
    const candidates = anchor.scope == null ? matches : matches.filter(item => item.scope === anchor.scope);
    if (!candidates.length) return null;
    if (anchor.scope != null && candidates.length === 1) return candidates[0];
    const score = item => Number(item.left === anchor.left) + Number(item.right === anchor.right);
    const best = Math.max(...candidates.map(score));
    if (!best || (count !== anchor.count && best !== 2)) return null;
    const choices = candidates.filter(item => score(item) === best);
    if (choices.length === 1) return choices[0];
    return count === anchor.count && best === 2 ? choices.find(item => item.order === anchor.order) : null;
  };
  if (!marks) {
    const selection = window.getSelection();
    if (selection?.rangeCount !== 1 || selection.isCollapsed || document.activeElement?.closest(blocked)) return null;
    const range = selection.getRangeAt(0);
    if (!document.body.contains(range.commonAncestorContainer) || !range.getClientRects().length) return null;
    const page = index(range);
    if (!page) return null;
    const text = page.text.slice(page.start, page.end);
    if (!text.trim() || !text.isWellFormed() || text.includes("\0")) return null;
    return locate(page, text, null, page.start) ?? null;
  }
  const key = Symbol.for("yukon.marker");
  if (globalThis[key]?.serial > serial) return null;
  globalThis[key]?.stop();
  globalThis[key] = { serial, stop() {} };
  if (!marks.length) return [];
  const palette = { yellow: "#ffe375", blue: "#9ad5ff", green: "#a1e8a7", pink: "#ffb5d8" };
  const prefix = "yukon-" + crypto.getRandomValues(new Uint32Array(2)).join("") + "-";
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(Object.entries(palette).map(([name, color]) =>
    "::highlight(" + prefix + name + "){background-color:" + color + ";color:#161920}").join(""));
  document.adoptedStyleSheets.push(sheet);
  const groups = new Map();
  const paint = () => {
    const page = index(null);
    const shown = [];
    for (const group of groups.values()) group.clear();
    for (const { id, color, anchor } of marks) {
      const spot = locate(page, anchor.text, anchor);
      if (!spot) continue;
      const end = spot.at + anchor.text.length;
      const from = page.spans.findLast(item => item.offset <= spot.at);
      const to = page.spans.findLast(item => item.offset < end);
      const range = new Range();
      range.setStart(from.node, spot.at - from.offset);
      range.setEnd(to.node, end - to.offset);
      if (!range.getClientRects().length) continue;
      if (!groups.has(color)) {
        const group = new Highlight();
        CSS.highlights.set(prefix + color, group);
        groups.set(color, group);
      }
      groups.get(color).add(range);
      shown.push(id);
      if (id === jump) {
        jump = null;
        for (let box = from.node.parentElement; box && box !== document.scrollingElement; box = box.parentElement) {
          if (box.scrollWidth <= box.clientWidth && box.scrollHeight <= box.clientHeight) continue;
          const frame = box.getBoundingClientRect();
          const hit = range.getClientRects()[0];
          const top = hit.top - frame.top - box.clientHeight / 2;
          const left = hit.left - frame.left - box.clientWidth / 2;
          box.scrollBy({ top, left, behavior: "instant" });
        }
        const hit = range.getClientRects()[0];
        window.scrollBy({ top: hit.top - innerHeight / 2, left: hit.left - innerWidth / 2, behavior: "instant" });
      }
    }
    return shown;
  };
  let timer;
  const observer = new MutationObserver(() => {
    if (location.href !== url) return stop();
    timer ??= setTimeout(() => {
      timer = undefined;
      if (location.href === url) paint();
      else stop();
    }, 250);
  });
  const changed = () => { if (location.href !== url) stop(); };
  const stop = () => {
    observer.disconnect();
    clearTimeout(timer);
    window.removeEventListener("pagehide", stop);
    window.removeEventListener("popstate", changed);
    window.removeEventListener("hashchange", changed);
    window.navigation?.removeEventListener("currententrychange", changed);
    for (const [color, group] of groups) {
      if (CSS.highlights.get(prefix + color) === group) CSS.highlights.delete(prefix + color);
    }
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter(item => item !== sheet);
    globalThis[key] = { serial, stop() {} };
  };
  globalThis[key] = { serial, stop };
  window.addEventListener("pagehide", stop);
  window.addEventListener("popstate", changed);
  window.addEventListener("hashchange", changed);
  window.navigation?.addEventListener("currententrychange", changed);
  observer.observe(document, { subtree: true, childList: true, characterData: true, attributes: true,
    attributeFilter: ["contenteditable", "class", "style", "role", "hidden", "aria-hidden", "inert", "open"] });
  return paint();
}
