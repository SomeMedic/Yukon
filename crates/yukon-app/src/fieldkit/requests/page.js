({ origin, assets, preview }) => {
  if (window !== window.top || location.origin !== origin || !/^https?:$/.test(location.protocol)) return null;
  const rows = [];
  let budget = 120000;
  let truncated = false;
  let picture = null;
  const seen = new Map();
  const bounded = (n, max) => Number.isFinite(n) && n >= 0 && n <= max ? Math.round(n) : null;
  const time = n => bounded(n, 86400000);
  const allow = (n, max) => {
    if (n > max) truncated = true;
    return Math.min(n, max);
  };
  const clean = raw => {
    if (!raw || typeof raw !== "string" || raw.length > 8192) return null;
    try {
      const url = new URL(raw, document.baseURI);
      if (!/^https?:$/.test(url.protocol) || url.username || url.password) return null;
      url.search = "";
      url.hash = "";
      return url.href.length <= 2048 ? url.href : null;
    } catch { return null; }
  };
  const kind = (path, tag) => {
    const file = new URL(path).pathname.toLowerCase();
    if (tag === "navigation") return "document";
    const api = tag === "fetch" ? "fetch" : tag === "xmlhttprequest" ? "xhr" : null;
    if (!assets && api) return api;
    if (tag === "script") return "script";
    if (file.endsWith(".svg") || file.endsWith(".svgz")) return "svg";
    if (tag === "img" || tag === "image" || /\.(webp|jpe?g|png|gif|apng|avif|ico|bmp|heic|jxl)$/.test(file)) return "image";
    if (tag === "font" || /\.(woff2?|otf|ttf|eot)$/.test(file)) return "font";
    if (file.endsWith(".css")) return "css";
    if (/\.[cm]?js$/.test(file)) return "script";
    if (tag === "audio" || tag === "video" || /\.(mp[34]|webm|m4a|ogg|wav)$/.test(file)) return "media";
    return api || "other";
  };
  const draw = image => {
    try {
      const scale = Math.min(1, 320 / Math.max(image.naturalWidth, image.naturalHeight));
      const w = Math.max(1, Math.round(image.naturalWidth * scale));
      const h = Math.max(1, Math.round(image.naturalHeight * scale));
      const ctx = new OffscreenCanvas(w, h).getContext("2d");
      ctx.drawImage(image, 0, 0, w, h);
      const pixels = ctx.getImageData(0, 0, w, h).data;
      let binary = "";
      for (let i = 0; i < pixels.length; i += 8192) {
        binary += String.fromCharCode(...pixels.subarray(i, i + 8192));
      }
      return { w, h, rgba: btoa(binary) };
    } catch { return null; }
  };
  const add = (row, image) => {
    const address = row.path;
    if (assets && address && seen.has(address)) {
      const existing = rows[seen.get(address)];
      if ("start" in row && !("start" in existing)) {
        existing.start = row.start;
        existing.duration = row.duration;
        existing.bytes = row.bytes;
        existing.status = row.status;
      }
      return;
    }
    const size = (address || row.name || "").length + 100;
    if (rows.length === 500 || size > budget) {
      truncated = true;
      return;
    }
    budget -= size;
    if (address) seen.set(address, rows.length);
    if (image && rows.length === preview) picture = draw(image);
    rows.push(row);
  };
  if (assets) {
    const images = document.images;
    const count = allow(images.length, 1000);
    for (let i = 0; i < count; ++i) {
      const image = images[i];
      const path = clean(image.currentSrc || image.src);
      if (!path) continue;
      const w = bounded(image.naturalWidth, 100000);
      const h = bounded(image.naturalHeight, 100000);
      const viewable = !!(image.complete && w && h && new URL(path).origin === origin);
      add({ path, kind: kind(path, "img"), w, h, viewable }, viewable ? image : null);
    }
    const shapes = document.getElementsByTagNameNS("http://www.w3.org/2000/svg", "svg");
    const shapeCount = allow(shapes.length, 500);
    for (let i = 0; i < shapeCount; ++i) {
      const node = shapes[i];
      const box = node.viewBox?.baseVal;
      const rect = node.getBoundingClientRect();
      const w = bounded(rect.width || box?.width, 100000);
      const h = bounded(rect.height || box?.height, 100000);
      add({ kind: "svg", name: "SVG " + (i + 1), w, h });
    }
    let countFaces = 0;
    for (const font of document.fonts) {
      if (++countFaces > 128) { truncated = true; break; }
      const name = font.family.slice(0, 96).replace(/^["']|["']$/g, "");
      if (name) add({ kind: "font", name, style: (font.weight + " · " + font.style).slice(0, 80), loaded: font.status === "loaded" });
    }
    const media = ["audio", "video"];
    for (const type of media) {
      const elements = document.getElementsByTagName(type);
      const count = allow(elements.length, 128);
      for (let i = 0; i < count; ++i) {
        const path = clean(elements[i].currentSrc || elements[i].src);
        if (path) add({ path, kind: "media" });
      }
    }
  }
  const navigation = performance.getEntriesByType("navigation")[0];
  const entries = performance.getEntriesByType("resource");
  const count = allow(entries.length, 1000);
  for (let i = -1; i < count; ++i) {
    const entry = i < 0 ? navigation : entries[entries.length - i - 1];
    if (!entry || (i < 0 && assets)) continue;
    const path = clean(entry.name);
    if (!path) continue;
    add({
      path, kind: kind(path, i < 0 ? "navigation" : entry.initiatorType),
      status: bounded(entry.responseStatus, 599) || null,
      bytes: bounded(entry.transferSize, Number.MAX_SAFE_INTEGER) || null,
      start: time(entry.startTime), duration: time(entry.duration)
    });
  }
  return { rows, truncated, picture, load: time(navigation?.loadEventEnd) || null };
}
