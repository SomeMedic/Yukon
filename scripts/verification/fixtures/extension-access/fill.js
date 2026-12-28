if (origins.includes(location.origin) && location.pathname.startsWith(prefix)) {
  const root = document.documentElement;
  root.dataset.probe = "running";
  chrome.runtime.sendMessage("test-fill", reply => {
    if (chrome.runtime.lastError || !reply?.result) {
      root.dataset.probe = "failed";
      return;
    }
    document.getElementById("user").value = reply.result.user;
    document.getElementById("password").value = reply.result.password;
    root.dataset.probe = reply.denied ? "done" : "denial-failed";
    root.dataset.privateWindow = String(reply.privateWindow);
  });
}
