document.documentElement.dataset.kitchenSinkInjected = "true";

globalThis.yukonPluginBridge?.send("script-loaded", { host: location.host, at: Date.now() });
