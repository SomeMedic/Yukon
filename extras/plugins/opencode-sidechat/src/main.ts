import { list, kill } from "yukon/process";
import { fired } from "yukon/shortcuts";

fired.on((event: { command: string }) => {
  if (event.command !== "opencode-sidechat.stop") return;
  for (const running of list()) kill(running.id, "term").catch(() => {});
});
