document.querySelector("button").addEventListener("click", async event => {
  if (!event.isTrusted || !await chrome.runtime.sendMessage("press")) return;
  const { id: windowId } = await chrome.windows.getCurrent();
  if (location.pathname === "/popup.html") {
    await chrome.sidePanel.open({ windowId });
    window.close();
  } else {
    await chrome.sidePanel.close({ windowId });
  }
});
