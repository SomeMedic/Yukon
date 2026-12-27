import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { checkCycles, accelerator, checkIdle, decodeActivity, firstFrame, matrix, movement, readings, stableInterval, measuredWindow } from "./stability.mjs";

test("three rounds rotate six scenes and reverse the order of a pair", () => {
  const runs = matrix(3);
  assert.deepEqual(runs.map((r) => r.moving), [false, true, true, false, false, true]);
  assert.deepEqual(runs.map((r) => r.round), [1, 1, 2, 2, 3, 3]);
  assert.deepEqual(runs.filter((r) => !r.moving).map((r) => r.order[0].name), ["tide", "silk", "paddle"]);
  for (const [i, run] of runs.entries()) {
    assert.equal(new Set(run.order.map((r) => r.browserTheme + r.appearance)).size, 6);
    assert.deepEqual(run.order, runs[i ^ 1].order);
  }
});

test("still controls keep each GIF through its first complete image without re-encoding", () => {
  for (const { name } of matrix(1)[0].order) {
    const gif = readFileSync(join(import.meta.dirname, "../../crates/yukon-ui/assets/themes", name + ".gif"));
    const still = firstFrame(gif);
    assert.ok(still.length > 100 && still.length < gif.length);
    assert.deepEqual(still.subarray(0, -1), gif.subarray(0, still.length - 1));
    assert.equal(still.at(-1), 0x3b);
    assert.deepEqual(firstFrame(still), still);
    assert.throws(() => firstFrame(still.subarray(0, -2)));
  }
  assert.throws(() => firstFrame(Buffer.alloc(20)));
  assert.throws(() => firstFrame(Buffer.from("GIF89a" + "\0".repeat(7) + ";")));
});

test("GPU sampling keeps real zero separate from an absent, ambiguous or invalid device", () => {
  const load = (value) => '"Device Utilization %"=' + value;
  assert.equal(accelerator(load(0)), 0);
  assert.equal(accelerator(load(42)), 42);
  for (const invalid of ["", load(110), load(-1), load(10) + load(15)]) assert.equal(accelerator(invalid), null);
});

test("process counters use MiB, single-core percentage, wakeups per second and mW", () => {
  const proc = (pid, t) => ({ pid, started: 1, at: t * 1000, kind: pid === 1 ? "browser" : "gpu-process",
    cpuNs: t * 1e8, idleWakeups: t * 3, interruptWakeups: t, footprint: 2 ** 20, energyNj: t * 3e6 });
  const before = [proc(1, 1), proc(2, 1)], after = [proc(1, 3), proc(2, 3)];
  assert.deepEqual(readings(before, after, [1, 4, null]), { stable: true, processes: 2, memoryMiB: 2,
    cpuPctByKind: { browser: 10, "gpu-process": 10 }, memoryMiBByKind: { browser: 1, "gpu-process": 1 },
    cpuPct: 20, wakeupsPerSecond: 8, powerMw: 6, gpuProcessCpuPct: 10, deviceGpuMedianPct: 2.5, deviceGpuSamples: 2 });
  for (const end of [after.slice(0, 1), [...after, proc(3, 3)], [after[0], { ...after[1], started: 2 }]]) {
    const stats = readings(before, end, []);
    assert.equal(stats.stable, false);
    assert.equal(stats.cpuPctByKind, null);
    for (const key of ["cpuPct", "powerMw", "gpuProcessCpuPct", "wakeupsPerSecond", "deviceGpuMedianPct"]) {
      assert.equal(stats[key], null);
    }
  }
});

test("a change in process identity requires a full new interval with the failed observation kept", async () => {
  const churn = { stable: false, seconds: 8, powerMw: null };
  const valid = { stable: true, seconds: 8, powerMw: 400 };
  const input = [churn, valid, { stable: true, seconds: 8, powerMw: 1 }];
  const stats = await stableInterval(() => input.shift());
  assert.deepEqual(stats, { ...valid, rejected: [churn] });
  assert.equal(input.length, 1);
  let tries = 0;
  const failed = await stableInterval(() => { tries++; return churn; });
  assert.equal(tries, 3);
  assert.equal(failed.stable, false);
  assert.deepEqual(failed.rejected, [churn, churn]);
  await assert.rejects(stableInterval(() => { throw Error("missing sensor"); }), /missing sensor/);
});

test("motion must match the control after the measured interval", async () => {
  const failed = { stable: true, moving: false, changed: true, seconds: 8 };
  const valid = { ...failed, changed: false };
  const attempts = [failed, valid];
  assert.deepEqual(await stableInterval(() => attempts.shift()), { ...valid, rejected: [failed] });
});

test("movement counts differences in the decoded samples with a strict threshold", () => {
  const dark = Buffer.alloc(2200, 20);
  const light = Buffer.alloc(2200, 160);
  const alias = Buffer.concat([Buffer.alloc(1000, 0), dark.subarray(1000)]);
  assert.deepEqual(movement(dark, dark), { differentBytes: 0, changed: false });
  assert.deepEqual(movement(dark, alias), { differentBytes: 1000, changed: false });
  assert.deepEqual(movement(dark, light), { differentBytes: 2200, changed: true });
  assert.throws(() => movement(dark, light.subarray(0, 2000)));
});

test("a temporary gap in the window list is retried without accepting another window", async () => {
  const observations = [[], [17]];
  const browser = { windows: () => observations.shift(), stillOwned: () => true };
  assert.equal(await measuredWindow(browser), 17);
  for (const ids of [[12, 14], [-1], [13.4], [0]]) {
    await assert.rejects(measuredWindow({ ...browser, windows: () => ids }));
  }
  await assert.rejects(measuredWindow({ ...browser, stillOwned: () => false }), /owner/);
});

test("the decoder signal requires a steady active worker or two idle samples", () => {
  const idle = { workers: 0, ticks: 0, thread: "0" };
  const active = { workers: 1, ticks: 355, thread: "2810954912" };
  const next = { ...active, ticks: 488 };
  assert.deepEqual(decodeActivity(idle, idle), { worker: false, playbackTicks: 0, changed: false });
  assert.deepEqual(decodeActivity(active, next), { worker: true, playbackTicks: 133, changed: true });
  for (const invalid of [idle, active, { ...next, thread: "42" }, { ...next, workers: 2 },
    { ...next, ticks: -1 }, { ...next, ticks: null }, { ...next, ticks: 1.5 }, { ...next, thread: "0" }]) {
    assert.throws(() => decodeActivity(active, invalid));
  }
  assert.throws(() => decodeActivity(idle, { ...idle, ticks: 123 }));
});

test("retained memory requires a stable process set and no wallpaper worker", () => {
  const idle = { worker: false, changed: false, playbackTicks: 0 };
  const sample = { before: idle, after: idle, stable: true };
  checkIdle(sample);
  assert.throws(() => checkIdle({ ...sample, stable: false }));
  for (const key of ["before", "after"]) {
    for (const observation of [null, {}, { ...idle, worker: true }, { ...idle, playbackTicks: 1 }]) {
      assert.throws(() => checkIdle({ ...sample, [key]: observation }));
    }
  }
});

test("memory regressions require repeated loads on a single session, a surviving draft and complete accounting", () => {
  const snapshot = (cycle, count) => ({
    cycle, count, draft: true, live: count, stable: true, processes: count + 6,
    before: { worker: false, changed: false, playbackTicks: 0 },
    after: { worker: false, changed: false, playbackTicks: 0 },
    memoryMiB: 18 + count, memoryMiBByKind: { browser: 12, extension: 2, renderer: count, "gpu-process": 4 },
    afterClose: cycle > 0 && count === 1,
  });
  const rows = [snapshot(0, 1), ...[1, 2, 3].flatMap(n => [snapshot(n, 100), snapshot(n, 1)])];
  checkCycles(rows, 100);
  assert.throws(() => checkCycles(rows, 3));
  assert.throws(() => checkCycles(rows.with(4, { ...rows[4], processes: 8 }), 100));
  for (let i = 0; i < rows.length; i++) {
    assert.throws(() => checkCycles(rows.toSpliced(i, 1), 100));
    for (const patch of [{ draft: false }, { cycle: -1 }, { live: 0 }, { processes: 0 }, { memoryMiB: null },
      { afterClose: !rows[i].afterClose }, { memoryMiBByKind: { browser: 1 } }, { stable: false }]) {
      assert.throws(() => checkCycles(rows.with(i, { ...rows[i], ...patch }), 100));
    }
  }
});
