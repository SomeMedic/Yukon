origin => {
  if (window !== window.top || document.visibilityState !== "visible" || location.origin !== origin ||
      !/^https?:$/.test(location.protocol) || !document.body || innerWidth < 2 || innerHeight < 2) return null;
  if (typeof OffscreenCanvas === "undefined") return null;
  const pack = (r, g, b) => (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b);
  const videos = document.getElementsByTagName("video");
  let active;
  let largest = innerWidth * innerHeight * 0.02;
  for (let i = 0; i < Math.min(videos.length, 16); i++) {
    const v = videos[i];
    if (v.paused || v.ended || v.readyState < 2 || !v.videoWidth || !v.videoHeight ||
        v.mediaKeys || v.srcObject || !v.currentSrc || v === document.pictureInPictureElement) continue;
    const rect = v.getBoundingClientRect();
    const w = Math.min(innerWidth, rect.right) - Math.max(0, rect.left);
    const h = Math.min(innerHeight, rect.bottom) - Math.max(0, rect.top);
    if (w <= 0 || h <= 0 || w * h <= largest) continue;
    if (!v.checkVisibility?.({ opacityProperty: true, visibilityProperty: true })) continue;
    active = v;
    largest = w * h;
  }
  if (active) {
    try {
      const ctx = new OffscreenCanvas(12, 8).getContext("2d", { willReadFrequently: true });
      ctx.drawImage(active, 0, 0, 12, 8);
      const data = ctx.getImageData(0, 0, 12, 8).data;
      const bands = Array.from({ length: 3 }, () => [0, 0, 0, 0]);
      for (let y = 0; y < 8; y++) {
        for (let x = 0; x < 12; x++) {
          const index = (y * 12 + x) * 4;
          const r = data[index], g = data[index + 1], b = data[index + 2];
          const max = Math.max(r, g, b);
          const weight = max < 20 ? 0.08 : 1 + (max - Math.min(r, g, b)) / 96;
          const bucket = bands[y >= 5 ? 2 : x < 6 ? 0 : 1];
          bucket[0] += r * weight;
          bucket[1] += g * weight;
          bucket[2] += b * weight;
          bucket[3] += weight;
        }
      }
      return [bands.map(([r, g, b, weight]) => pack(r / weight, g / weight, b / weight)), true];
    } catch {}
  }
  const context = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
  const ink = css => {
    if (!css || css.length > 128 || !CSS.supports("color", css) || /var\(|currentcolor/i.test(css)) return null;
    context.clearRect(0, 0, 1, 1);
    context.fillStyle = "transparent";
    context.fillStyle = css;
    context.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
    return a < 168 ? null : pack(r, g, b);
  };
  if (!context) return null;
  const themed = document.head?.getElementsByTagName("meta") ?? [];
  let brand = null;
  for (let i = 0; i < Math.min(themed.length, 64); i++) {
    const tag = themed[i];
    if (tag.name.toLowerCase() !== "theme-color") continue;
    if (tag.media && (tag.media.length > 256 || !matchMedia(tag.media).matches)) continue;
    brand = ink(tag.content);
    if (brand !== null) break;
  }
  const base = brand ?? ink(getComputedStyle(document.body).backgroundColor)
    ?? ink(getComputedStyle(document.documentElement).backgroundColor);
  const sample = (x, y) => {
    let node = document.elementFromPoint(innerWidth * x, innerHeight * y);
    for (let i = 0; node && i < 8; i++, node = node.parentElement) {
      if (node === document.body || node === document.documentElement) break;
      const color = ink(getComputedStyle(node).backgroundColor);
      if (color !== null) return color;
    }
    return base;
  };
  const colors = [sample(0.13, 0.12), sample(0.87, 0.12), sample(0.5, 0.88)];
  const available = colors.find(c => c !== null);
  return available === undefined ? null : [colors.map(c => c ?? available), false];
}
