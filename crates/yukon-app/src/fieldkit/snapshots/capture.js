(() => {
  if (!/^https?:$/.test(location.protocol) || window !== window.top || location.href.length > 8192 || !document.body || document.designMode === "on") return null
  const excluded = [
    "script", "style", "noscript", "template", "iframe", "frame", "object", "embed",
    "canvas", "svg", "audio", "video", "form", "input", "select", "option", "textarea",
    "button", "output", "datalist", "dialog", "[contenteditable]", "[autocomplete]",
    "[hidden]", "[inert]", '[aria-hidden="true" i]', '[role="textbox" i]',
    '[role="searchbox" i]', '[role="combobox" i]', '[role="spinbutton" i]'
  ].join(",")
  if (document.documentElement.matches(excluded) ||
      !document.body.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return null
  const lines = []
  let line = ""
  let remaining = 96000
  let budget = 40000
  let truncated = false
  function flush() {
    const text = line.trim()
    if (text) lines.push(text)
    line = ""
  }
  function visit(node, depth) {
    if (--budget < 0 || depth > 100 || remaining <= 0) {
      truncated = true
      return
    }
    if (node.parentElement?.matches("details:not([open])") && node.tagName !== "SUMMARY") return
    if (node.nodeType === Node.TEXT_NODE) {
      const part = node.substringData(0, remaining).replace(/[\uD800-\uDBFF]$/, "")
      if (part.length < node.length) truncated = true
      remaining -= part.length
      line += part.replace(/\s+/g, " ")
      return
    }
    if (node.nodeType !== Node.ELEMENT_NODE || node.matches(excluded) || node.isContentEditable) return
    const style = getComputedStyle(node)
    if (style.display === "none" || style.visibility !== "visible" || style.opacity === "0" ||
        style.contentVisibility === "hidden" || style.webkitTextSecurity && style.webkitTextSecurity !== "none") return
    const block = node.tagName === "BR" || !["inline", "inline-block", "contents"].includes(style.display)
    if (block) flush()
    for (let child = node.firstChild; child && !truncated; child = child.nextSibling) {
      visit(child, depth + 1)
    }
    if (block) flush()
  }
  visit(document.body, 0)
  flush()
  return { url: location.href, text: lines.join("\n"), truncated }
})()
