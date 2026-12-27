import assert from "node:assert/strict";
import test from "node:test";
import { compare } from "./compare-stability.mjs";
import { matrix } from "./stability.mjs";

function example() {
  const build = { commit: "f".repeat(40), executableSha256: "c".repeat(64) };
  const props = { build, complete: true, quick: false };
  const stats = {
    seconds: 12.05, stable: true, processes: 6, memoryMiB: 640, cpuPct: 4, wakeupsPerSecond: 15,
    powerMw: 24, gpuProcessCpuPct: 0.1, deviceGpuMedianPct: 0, deviceGpuSamples: 8,
  };
  const tabs = {
    ...props, mode: "tabs",
    samples: [3, 30, 100].map((count) => ({ ...stats, count, live: count, draft: true }))
      .concat({ ...stats, count: 1, afterClose: true }),
  };
  const backgrounds = {
    ...props, mode: "wallpapers",
    samples: matrix(3).flatMap(({ order, moving, round }) => order.map((scene) => ({
      ...stats, ...scene, moving, round, warmupMs: scene === order[0] ? 12000 : 0, rejected: [],
      changed: moving, differentBytes: moving ? 2000 : 0, readiness: [{ changed: moving, differentBytes: moving ? 2000 : 0 }],
      cpuPct: (moving ? [20, 16, 34] : [1, 15, 33])[round - 1],
    }))),
  };
  return [tabs, backgrounds];
}

test("pairs by scene and round even when the GIF ran first", () => {
  const results = compare(...example());
  assert.equal(Object.keys(results.scenes).length, 6);
  assert.deepEqual(results.all.cpuPct, { pairs: 18, still: 15, gif: 20, difference: 1, range: [1, 19] });
  assert.equal(results.scenes.silk.cpuPct.pairs, 3);
  assert.equal(results.scenes.paddle.deviceGpuMedianPct.still, 0);
});

test("reports missing sensor data without treating it as zero or selecting a subset", () => {
  const [tabs, backgrounds] = example();
  Object.assign(backgrounds.samples[0], { deviceGpuSamples: 0, deviceGpuMedianPct: null, powerMw: null });
  const results = compare(tabs, backgrounds);
  assert.equal(results.all.deviceGpuMedianPct.pairs, 17);
  assert.equal(results.all.deviceGpuMedianPct.difference, null);
  assert.equal(results.scenes.tide.powerMw.still, null);
  assert.equal(results.scenes.silk.powerMw.gif, 24);
});

test("rejects incomplete runs, mismatched builds and invalid control observations", () => {
  for (const alter of [
    (t) => { t.quick = true; },
    (t) => { t.samples[1].draft = false; },
    (t) => { t.samples[0].seconds = 5; },
    (t) => { t.samples.at(-1).afterClose = false; },
    (_, b) => { b.complete = false; },
    (_, b) => { b.build = { ...b.build, commit: "a".repeat(40) }; },
    (_, b) => { b.samples[0].readiness = []; },
    (_, b) => { b.samples[0].readiness[0].differentBytes = 1001; },
    (_, b) => { b.samples[0].warmupMs = 0; },
    (_, b) => { b.samples[0].rejected = [{ stable: true, seconds: 8 }]; },
    (_, b) => { b.samples[1] = b.samples[0]; },
    (_, b) => { b.samples.pop(); },
    (_, b) => { b.samples[0].differentBytes = 1001; },
    (_, b) => { b.samples[6].differentBytes = 0; },
    (_, b) => { b.samples[2].stable = false; },
    (_, b) => { b.samples[2].cpuPct = null; },
  ]) {
    const reports = example();
    alter(...reports);
    assert.throws(() => compare(...reports), assert.AssertionError);
  }
});

test("decoder observations are distinguished from verified changes on screen", () => {
  const [tabs, backgrounds] = example();
  assert.equal(compare(tabs, backgrounds).signal, "pixels");
  backgrounds.signal = "decoder-thread";
  assert.throws(() => compare(tabs, backgrounds));
  for (const row of backgrounds.samples) {
    for (const observation of [row, ...row.readiness]) {
      delete observation.differentBytes;
      observation.worker = observation.changed;
      observation.playbackTicks = observation.worker ? 5 : 0;
    }
  }
  assert.equal(compare(tabs, backgrounds).signal, "decoder-thread");
  for (const changes of [{ worker: false }, { playbackTicks: 0 }, { playbackTicks: -1 }, { differentBytes: 15 }]) {
    const copy = structuredClone(backgrounds);
    Object.assign(copy.samples.find(row => row.moving), changes);
    assert.throws(() => compare(tabs, copy));
  }
  backgrounds.samples[0].readiness[0].worker = true;
  assert.throws(() => compare(tabs, backgrounds));
  backgrounds.signal = "unknown";
  assert.throws(() => compare(tabs, backgrounds));
});
