importScripts("rules.js");

function request(name) {
  return new Promise(resolve => {
    chrome.runtime.sendNativeMessage(name, { kind: "test-fill" }, result => {
      const error = chrome.runtime.lastError;
      resolve(error ? { error: error.message } : { result });
    });
  });
}

function session() {
  return new Promise(resolve => {
    const port = chrome.runtime.connectNative(hostName);
    let ready = false;
    port.onDisconnect.addListener(() => resolve({ error: chrome.runtime.lastError?.message }));
    port.onMessage.addListener(result => {
      if (!ready && result.ready === true) {
        ready = true;
        port.postMessage({ kind: "test-fill" });
      } else {
        resolve(ready ? { result } : {});
        port.disconnect();
      }
    });
    port.postMessage({ kind: "test-ping" });
  });
}

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (message !== "test-fill" || sender.id !== chrome.runtime.id || sender.frameId !== 0 || !sender.tab) return;
  const url = new URL(sender.url);
  if (!origins.includes(url.origin) || !url.pathname.startsWith(prefix)) return;
  const allowed = sender.tab.incognito ? session() : request(hostName);
  Promise.all([allowed, request(hostName + "_denied")]).then(([response, denied]) => {
    reply({
      result: response.result,
      denied: denied.error === "Access to the specified native messaging host is forbidden." && !denied.result,
      privateWindow: sender.tab.incognito,
    });
  });
  return true;
});
