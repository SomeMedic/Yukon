(url, limit) => {
  if (window !== top || location.href !== url || !document.body) return null;
  const mime = document.contentType.toLowerCase();
  const native = mime === "application/json" || mime === "text/json" || mime.endsWith("+json");
  if (!native && mime !== "text/plain" && mime !== "text/html") return null;
  const body = document.body;
  if (body.childNodes.length > 12) return null;
  let pre;
  for (const n of body.childNodes) {
    if (n.nodeType === Node.TEXT_NODE && n.length < 512 && !n.data.trim()) continue;
    if (native && n.localName === "div" && n.classList.contains("json-formatter-container")) continue;
    if (n.localName !== "pre" || pre) return null;
    pre = n;
  }
  if (!pre || pre.isContentEditable || pre.closest("[contenteditable],[hidden],[inert],[aria-hidden=true i]") ||
      pre.closest("[role~=textbox i],[role~=searchbox i],[role~=combobox i]") ||
      !pre.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ||
      getComputedStyle(pre).webkitTextSecurity !== "none") return null;
  let length = 0;
  if (pre.childNodes.length > 1024) return false;
  for (const n of pre.childNodes) {
    if (n.nodeType !== Node.TEXT_NODE) return null;
    length += n.length;
    if (length > limit) return false;
  }
  const text = pre.textContent;
  if (!text.isWellFormed() || !text.trim()) return null;
  return new TextEncoder().encode(text).length <= limit ? text : false;
}
