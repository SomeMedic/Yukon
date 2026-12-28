globalThis.calls = [];
chrome.runtime.onInstalled.addListener(() => {});
chrome.commands.onCommand.addListener((name, tab) => calls.push([name, tab?.id]));
globalThis.pressed = [];
chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (sender.id !== chrome.runtime.id || message !== "press") return;
  pressed.push(new URL(sender.url).pathname);
  reply(true);
});
