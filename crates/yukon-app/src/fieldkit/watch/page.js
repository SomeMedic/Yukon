(request) => {
  const { url, parts } = request;
  if (location.href !== url || window !== window.top || !document.body) return null;
  const blocked = "input,textarea,select,option,button,iframe,object,embed,script,style,noscript,template,[contenteditable],[role=textbox],[role=searchbox],[role=combobox],[hidden],[inert],[aria-hidden=true]";
  const safe = (element) =>
    element && document.body.contains(element) &&
    !element.isContentEditable && !element.closest(blocked) &&
    element.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
    getComputedStyle(element).webkitTextSecurity === "none";
  const locate = (node, start, end) => {
    const image = node instanceof HTMLImageElement;
    const element = image ? node : node.parentElement;
    if (!safe(element) || element.localName.length > 64) return null;
    const path = [];
    let cursor = node;
    while (cursor !== document.body) {
      if (cursor.id && cursor.id.length <= 96 && document.getElementById(cursor.id) === cursor) break;
      const parent = cursor.parentNode;
      if (!parent || parent.childNodes.length > 4096 || path.length === 48) return null;
      path.push(Array.prototype.indexOf.call(parent.childNodes, cursor));
      cursor = parent;
    }
    return {
      root: cursor === document.body ? "" : cursor.id,
      path: path.reverse(), tag: element.localName, image,
      start, tail: image ? 0 : node.length - end,
    };
  };
  const capture = () => {
    const selection = window.getSelection();
    if (!selection || selection.rangeCount !== 1 || selection.isCollapsed ||
        document.activeElement?.closest(blocked)) return null;
    const range = selection.getRangeAt(0);
    const root = range.commonAncestorContainer;
    if (root.getRootNode() !== document || !document.body.contains(root)) return null;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ALL);
    let node = range.startContainer;
    if (node.nodeType === Node.ELEMENT_NODE) node = node.childNodes[range.startOffset] ?? node;
    walker.currentNode = node;
    const result = [];
    for (let visited = 0; node && range.intersectsNode(node); visited++, node = walker.nextNode()) {
      if (visited === 128 || (node.nodeType === Node.ELEMENT_NODE && node.matches(blocked))) return null;
      const image = node instanceof HTMLImageElement;
      if (!image && node.nodeType !== Node.TEXT_NODE) continue;
      const start = node === range.startContainer ? range.startOffset : 0;
      const end = node === range.endContainer ? range.endOffset : node.length;
      if (!image && end <= start) continue;
      const part = locate(node, start, end);
      if (!part || result.length === 16) return null;
      result.push(part);
    }
    return result;
  };
  const targets = parts ?? capture();
  if (!targets?.length) return null;
  const values = [];
  for (const part of targets) {
    let node = part.root ? document.getElementById(part.root) : document.body;
    for (const index of part.path) node = node?.childNodes[index];
    const element = part.image ? node : node?.parentElement;
    if (element?.localName !== part.tag || !safe(element)) return null;
    if (part.image) {
      if (!(node instanceof HTMLImageElement) || !node.alt || node.alt.length > 512) return null;
      values.push(node.alt);
    } else {
      if (node.nodeType !== Node.TEXT_NODE || node.length > 65536) return null;
      const end = node.length - part.tail;
      if (part.start >= end || end - part.start > 512) return null;
      values.push(node.substringData(part.start, end - part.start));
    }
  }
  const text = values.join(" ").replace(/\s+/gu, " ").trim();
  if (!text || text.length > 512 || location.href !== url) return null;
  return JSON.stringify({ text, parts: targets });
}
