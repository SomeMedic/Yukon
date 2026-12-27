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

test("command bar timing and the eventual return of page focus are recorded separately", async () => {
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
  const result = await commandBar(app, page);
  assert.ok(Number.isFinite(result.readyMs));
  assert.equal(result.focusAfterEscape, true);
  assert.deepEqual(keys, ["ctrl-l", "escape"]);
  assert.equal(polls, 3);
});

test("a hidden window can open the command bar without restoring document focus on Escape", async () => {
  const keys = [];
  const app = { control: async () => ({ must: async (_, { actions }) => keys.push(actions[0].key) }) };
  const page = { evaluate: async expr => {
    if (expr.includes("addEventListener")) return true;
    if (expr === "window.barAt") return Date.now();
    return false;
  } };
  const result = await commandBar(app, page, 0);
  assert.ok(Number.isFinite(result.readyMs));
  assert.equal(result.focusAfterEscape, false);
  assert.deepEqual(keys, ["ctrl-l", "escape"]);
});

test("command bar diagnostics retain a failed open and never send keys to a page without initial focus", async () => {
  const keys = [];
  const app = { control: async () => ({ must: async (_, { actions }) => keys.push(actions[0].key) }) };
  await assert.rejects(commandBar(app, { evaluate: async () => false }), /lacks focus/);
  assert.deepEqual(keys, []);
  const page = { evaluate: async expr => {
    if (expr.includes("addEventListener")) return true;
    throw Error("failed to sample bar");
  } };
  await assert.rejects(commandBar(app, page), /failed to sample bar/);
  assert.deepEqual(keys, ["ctrl-l", "escape"]);
});
