({ url, token }) => {
  const root = document.scrollingElement;
  if (!root || location.href !== url || window !== top) return null;
  const key = Symbol.for("yukon.split-sync");
  const valid = () => location.href === url && document.scrollingElement === root && root.isConnected;
  const extent = () => Math.max(0, root.scrollHeight - root.clientHeight);
  const position = () => Math.max(0, Math.min(root.scrollTop, extent()));
  let last = position();
  let version = 0;
  let pending = null;
  const sample = () => {
    if (!valid()) return null;
    const top = position();
    if (Math.abs(top - last) > 0.25) {
      last = top;
      version++;
    }
    const height = extent();
    return { version, ratio: height > 0 ? top / height : null };
  };
  const wait = expected => {
    const current = sample();
    if (current?.version !== expected || pending) return current;
    return new Promise(resolve => {
      const finish = value => {
        window.removeEventListener("scroll", moved);
        window.removeEventListener("pagehide", hidden);
        clearTimeout(timer);
        pending = null;
        resolve(value);
      };
      const moved = () => {
        const next = sample();
        if (next?.version !== expected) finish(next);
      };
      const hidden = () => finish(null);
      const timer = setTimeout(() => finish(sample()), 700);
      pending = finish;
      window.addEventListener("scroll", moved, { passive: true });
      window.addEventListener("pagehide", hidden);
    });
  };
  globalThis[key] = (session, op, expected, ratio) => {
    if (session !== token) return null;
    if (op === "stop") {
      pending?.(null);
      delete globalThis[key];
      return true;
    }
    if (op === "wait") return wait(expected);
    const current = sample();
    if (!current || op !== "set" || !Number.isFinite(ratio) || ratio < 0 || ratio > 1) return null;
    if (current.version !== expected || !extent()) return false;
    const target = ratio * extent();
    if (Math.abs(target - last) > 0.25) {
      window.scrollTo({ top: target, behavior: "instant" });
      last = position();
    }
    return true;
  };
  return sample();
}
