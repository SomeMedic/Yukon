url => {
  if (window !== top || location.href !== url || !document.body) return null;
  const selection = window.getSelection();
  const blocked = "form,input,textarea,select,option,button,details:not([open]),iframe,object,embed,canvas,script,style,noscript,template,[contenteditable],[role~=form i],[role~=textbox i],[role~=searchbox i],[role~=combobox i],[role~=spinbutton i],[hidden],[inert],[aria-hidden=true i]";
  if (selection?.rangeCount !== 1 || selection.isCollapsed || document.activeElement?.closest(blocked)) return null;
  const range = selection.getRangeAt(0);
  const root = range.commonAncestorContainer;
  if (!document.body.contains(root)) return null;
  const safe = el => {
    if (el.isContentEditable || el.matches(blocked)) return false;
    const style = getComputedStyle(el);
    return style.display !== "none" && style.visibility === "visible" && style.opacity !== "0" &&
      style.contentVisibility !== "hidden" && (!style.webkitTextSecurity || style.webkitTextSecurity === "none");
  };
  let budget = 8192;
  for (let ancestor = root.nodeType === Node.ELEMENT_NODE ? root : root.parentElement;
    ancestor; ancestor = ancestor.parentElement) {
    if (--budget < 0 || !safe(ancestor)) return null;
  }
  const tree = document.createTreeWalker(root);
  let length = 0;
  let node = tree.firstChild();
  while (node) {
    if (--budget < 0) return null;
    if (range.intersectsNode(node)) {
      if (node.nodeType === Node.ELEMENT_NODE && !safe(node)) return null;
      if (node.nodeType === Node.TEXT_NODE) {
        const start = node === range.startContainer ? range.startOffset : 0;
        const end = node === range.endContainer ? range.endOffset : node.length;
        length += end - start;
        if (length > 8192) return null;
      }
      node = tree.firstChild();
    } else node = null;
    if (!node) {
      do { node = tree.nextSibling(); } while (!node && tree.parentNode());
    }
  }
  if (root.nodeType === Node.TEXT_NODE && range.endOffset - range.startOffset > 8192) return null;
  const text = selection.toString();
  return text.length <= 8192 && text.trim() && text.isWellFormed() && range.getClientRects().length ? text : null;
}
