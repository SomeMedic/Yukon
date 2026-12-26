(() => {
  if (window.__yukonNotificationBridge) return;
  window.__yukonNotificationBridge = true;
  document.addEventListener("yukon:notification", (e) => {
    let detail = null;
    try {
      detail = JSON.parse(e.detail);
    } catch (error) {}
    if (!detail || typeof detail.type !== "string") return;
    try {
      window.webkit.messageHandlers.yukon.postMessage({ kind: "notification", data: detail, frame: "notifications" });
    } catch (error) {}
  }, true);
})();
