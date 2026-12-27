import test from "node:test";
import assert from "node:assert/strict";
import { commandBar, frameSummary } from "./session.mjs";

test("scroll stats count skipped callbacks and time only browser main tasks", () => {
  const task = { name: "ThreadControllerImpl::RunTask", pid: 11, tid: 4, ph: "X", dur: 9900 };
  const events = [{ name: "thread_name", pid: 11, tid: 4, args: { name: "CrBrowserMain" } }, task,
    { ...task, pid: 12, dur: 50000 }, { ...task, tid: 6, dur: 50000 }];
  const s = frameSummary({ events, ticks: [0, 50, 58.33], refreshMs: 1000 / 120 });
  assert.equal(s.mainP99Ms, 9.9);
  assert.equal(s.worstGapMs, 50);
  assert.equal(s.droppedFrames, 5);
  assert.equal(frameSummary({ events: [], ticks: [0, 16], refreshMs: 16 }).mainP99Ms, null);
  assert.throws(() => frameSummary({ events, ticks: [], refreshMs: 10 }));
});

test("the next navigation waits for the command bar to return focus to the page", async () => {
  const keys = [];
  let polls = 0;
  const app = { control: async () => ({ must: async (command, { actions }) => {
    assert.equal(command, "input");
    keys.push(actions[0].key);
  } }) };
  const page = { evaluate: async (expr) => {
    if (expr.includes("addEventListener")) return true;
    if (expr === "window.barAt") return Date.now();
    assert.match(expr, /document\.hasFocus\(\).*document\.hidden/);
    assert.equal(keys.at(-1), "escape");
    return ++polls === 3;
  } };
  await commandBar(app, page);
  assert.deepEqual(keys, ["ctrl-l", "escape"]);
  assert.equal(polls, 3);
});
