({ query, url, first, limit, expected, jump }) => {
  if (!query.trim() || !document.body || location.href !== new URL(url).href) return null;
  const revision = String(performance.timeOrigin);
  if (expected && revision !== expected.revision) return null;
  const spans = [];
  const blocks = new Set();
  const chunks = [];
  let length = 0;
  const boundary = () => {
    if (length && chunks.at(-1) !== "\n") {
      chunks.push("\n");
      length++;
    }
  };
  const tree = document.createTreeWalker(document.body);
  let node = tree.currentNode;
  let remaining = 16000;
  const maxText = 350000;
  while (node && remaining-- > 0 && length < maxText) {
    let visit = false;
    const collapsed = node.parentElement?.localName === "details" && !node.parentElement.open && node.localName !== "summary";
    if (!collapsed && node.nodeType === Node.ELEMENT_NODE) {
      const omit = /^(script|style|noscript|template|input|select|textarea|iframe|canvas|object)$/.test(node.localName) ||
        node.isContentEditable || node.matches("[role=textbox],[role=searchbox],[role=combobox]") ||
        node.hidden || node.inert || node.getAttribute("aria-hidden") === "true";
      if (!omit) {
        const style = getComputedStyle(node);
        visit = style.display !== "none" && style.visibility === "visible" &&
          style.contentVisibility !== "hidden" && style.opacity !== "0" &&
          (!style.webkitTextSecurity || style.webkitTextSecurity === "none");
        if (visit && (node.localName === "br" || !/^(inline|contents)/.test(style.display))) {
          blocks.add(node);
          boundary();
        }
      }
    } else if (!collapsed && node.nodeType === Node.TEXT_NODE && node.length) {
      const piece = node.substringData(0, maxText - length);
      spans.push({ node, start: length });
      chunks.push(piece);
      length += piece.length;
    }
    node = visit ? tree.firstChild() : null;
    if (!node) {
      do {
        if (blocks.has(tree.currentNode)) boundary();
        node = tree.nextSibling();
      } while (!node && tree.parentNode());
    }
  }
  const text = chunks.join("");
  const literal = query.trim().replace(/[.*+?^$()|[\]{}\\]/g, "\\$&").replace(/\s+/gu, "\\s+");
  const pattern = new RegExp(literal, "giu");
  const samples = [];
  let count = 0;
  let target;
  for (let match; (match = pattern.exec(text)); ) {
    if (count >= first && count < first + limit) {
      const start = match.index;
      const end = pattern.lastIndex;
      const excerpt = text.slice(Math.max(0, start - 48), end + 64)
        .replace(/\s+/gu, " ").trim().toWellFormed();
      samples.push({ start, excerpt });
      if (jump && jump.start === start && jump.excerpt === excerpt) target = { start, end };
    }
    count++;
  }
  if (expected && count !== expected.count) return null;
  if (jump) {
    if (!target) return null;
    const from = spans.findLast(part => part.start <= target.start);
    const to = spans.findLast(part => part.start < target.end);
    if (!from || !to) return null;
    const range = document.createRange();
    range.setStart(from.node, target.start - from.start);
    range.setEnd(to.node, target.end - to.start);
    const selection = window.getSelection();
    if (!selection || !range.getClientRects().length) return null;
    selection.removeAllRanges();
    selection.addRange(range);
    tree.currentNode = from.node;
    for (let el; (el = tree.parentNode()); ) {
      if (el === document.scrollingElement || (el.scrollHeight <= el.clientHeight && el.scrollWidth <= el.clientWidth)) continue;
      const box = el.getBoundingClientRect();
      const hit = range.getClientRects()[0];
      if (hit && (hit.top < box.top || hit.bottom > box.bottom || hit.left < box.left || hit.right > box.right)) {
        el.scrollBy({ top: hit.top - box.top - el.clientHeight / 2, left: hit.left - box.left - el.clientWidth / 2, behavior: "instant" });
      }
    }
    const hit = range.getClientRects()[0];
    if (hit) window.scrollBy({ top: hit.top - innerHeight / 2, left: hit.left - innerWidth / 2, behavior: "instant" });
  }
  return { revision, count, samples, clipped: Boolean(node) || text.length >= maxText };
}
