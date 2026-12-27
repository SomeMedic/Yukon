import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { accelerator, firstFrame, matrix, readings } from "./stability.mjs";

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
    cpuPct: 20, wakeupsPerSecond: 8, powerMw: 6, gpuProcessCpuPct: 10, deviceGpuMedianPct: 2.5, deviceGpuSamples: 2 });
  for (const end of [after.slice(0, 1), [...after, proc(3, 3)], [after[0], { ...after[1], started: 2 }]]) {
    const stats = readings(before, end, []);
    assert.equal(stats.stable, false);
    for (const key of ["cpuPct", "powerMw", "gpuProcessCpuPct", "wakeupsPerSecond", "deviceGpuMedianPct"]) {
      assert.equal(stats[key], null);
    }
  }
});
