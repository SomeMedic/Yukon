origin => {
  if (window !== window.top || document.visibilityState !== "visible" || location.origin !== origin ||
      !/^https?:$/.test(location.protocol) || !document.body || document.fullscreenElement ||
      innerWidth < 2 || innerHeight < 2) return null;
  const viewport = window.visualViewport;
  const left = viewport?.offsetLeft ?? 0, top = viewport?.offsetTop ?? 0;
  const width = viewport?.width ?? innerWidth, height = viewport?.height ?? innerHeight;
  if (!(width > 1 && height > 1)) return null;
  const clip = (a, b) => ({
    left: Math.max(a.left, b.left), top: Math.max(a.top, b.top),
    right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom),
  });
  const map = (r, space) => ({
    left: r.left * space.sx + space.x, right: r.right * space.sx + space.x,
    top: r.top * space.sy + space.y, bottom: r.bottom * space.sy + space.y,
  });
  const visible = (el, space) => {
    if (!el.checkVisibility?.({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true })) return;
    let box = clip(map(el.getBoundingClientRect(), space), space.clip);
    let node = el;
    const owner = el.ownerDocument;
    for (let i = 0; node && i < 48; i++) {
      if (node.matches("[hidden],[aria-hidden=true],[data-ad-slot],ins.adsbygoogle")) return;
      const style = owner.defaultView.getComputedStyle(node);
      if (Number(style.opacity) < 0.1) return;
      const viewportOverflow = node === owner.documentElement ||
        (node === owner.body && owner.defaultView.getComputedStyle(owner.documentElement).overflow === "visible");
      if (node !== el && !viewportOverflow && (style.overflowX !== "visible" || style.overflowY !== "visible")) {
        const bounds = map(node.getBoundingClientRect(), space);
        const horizontal = style.overflowX !== "visible", vertical = style.overflowY !== "visible";
        box = clip(box, {
          left: horizontal ? bounds.left : box.left, right: horizontal ? bounds.right : box.right,
          top: vertical ? bounds.top : box.top, bottom: vertical ? bounds.bottom : box.bottom,
        });
      }
      node = node.parentElement ?? node.getRootNode().host;
    }
    const w = box.right - box.left, h = box.bottom - box.top;
    if (node || w < 80 || h < 45 || !(w * h >= width * height * 0.04)) return;
    const root = el.getRootNode();
    const seen = (x, y) => {
      const px = (box.left + w * x - space.x) / space.sx;
      const py = (box.top + h * y - space.y) / space.sy;
      const hit = root.elementFromPoint(px, py);
      if (!hit) return false;
      if (hit === el || hit.contains(el) || el.contains(hit)) return true;
      if (!el.parentElement || el.parentElement === owner.body || !el.parentElement.contains(hit)) return false;
      return owner.defaultView.getComputedStyle(hit).backgroundColor === "rgba(0, 0, 0, 0)";
    };
    if (seen(0.5, 0.5) || seen(0.25, 0.25) || seen(0.75, 0.75)) return box;
  };
  let best = null, score = 0;
  let nodes = 3200, frames = 8, candidates = 32;
  const visited = new WeakSet();
  const consider = (el, space) => {
    if (!candidates || visited.has(el)) return;
    visited.add(el);
    candidates--;
    if (el.ended || el.readyState < 2 || !el.videoWidth || !el.videoHeight ||
        el.ownerDocument.pictureInPictureElement === el || el.getRootNode().pictureInPictureElement === el) return;
    const box = visible(el, space);
    if (!box) return;
    const area = (box.right - box.left) * (box.bottom - box.top);
    const rank = area + (el.paused ? 0 : width * height);
    if (rank > score) {
      best = box;
      score = rank;
    }
  };
  const walk = (root, space, depth) => {
    if (depth > 8 || !nodes || !candidates) return;
    const doc = root.ownerDocument ?? root;
    if (root === doc) {
      const videos = doc.getElementsByTagName("video");
      for (let i = 0; i < 16 && videos[i]; i++) consider(videos[i], space);
    }
    const walker = doc.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
    while (nodes && candidates) {
      const el = walker.nextNode();
      if (!el) break;
      nodes--;
      if (el.localName === "video") consider(el, space);
      if (el.shadowRoot) walk(el.shadowRoot, space, depth + 1);
      if (el.localName !== "iframe" || !frames) continue;
      frames--;
      const child = el.contentDocument;
      if (!child?.body || child.visibilityState !== "visible" || !el.offsetWidth || !el.offsetHeight) continue;
      const bounds = visible(el, space);
      if (!bounds) continue;
      const rect = map(el.getBoundingClientRect(), space);
      const sx = (rect.right - rect.left) / el.offsetWidth, sy = (rect.bottom - rect.top) / el.offsetHeight;
      const x = rect.left + el.clientLeft * sx, y = rect.top + el.clientTop * sy;
      const content = { left: x, right: x + el.clientWidth * sx, top: y, bottom: y + el.clientHeight * sy };
      walk(child, { x, y, sx, sy, clip: clip(bounds, content) }, depth + 1);
    }
  };
  walk(document, { x: 0, y: 0, sx: 1, sy: 1, clip: { left, top, right: left + width, bottom: top + height } }, 0);
  if (!best) return null;
  const percent = (v, size) => Math.round(10000 * v / size);
  const x = percent(best.left - left, width), y = percent(best.top - top, height);
  return [x, y, percent(best.right - left, width) - x, percent(best.bottom - top, height) - y];
}
