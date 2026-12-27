import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { median } from "../benchmarks/desktop/median.mjs";
import { matrix } from "./stability.mjs";

const metrics = ["memoryMiB", "cpuPct", "wakeupsPerSecond", "powerMw", "gpuProcessCpuPct", "deviceGpuMedianPct"];

function interval(sample, minimum) {
  assert.equal(sample.stable, true, "Process set changed during measurement");
  assert.ok(Number.isFinite(sample.seconds) && sample.seconds >= minimum, "Short interval");
  assert.ok(Number.isInteger(sample.processes) && sample.processes > 0);
  for (const key of metrics) {
    const value = sample[key];
    if (value === null && ["gpuProcessCpuPct", "deviceGpuMedianPct", "powerMw"].includes(key)) continue;
    assert.ok(Number.isFinite(value) && value >= 0, "Invalid " + key);
  }
  assert.ok(sample.memoryMiB > 0);
  assert.ok(Number.isInteger(sample.deviceGpuSamples) && sample.deviceGpuSamples >= 0);
  assert.equal(sample.deviceGpuSamples === 0, sample.deviceGpuMedianPct === null);
  assert.ok(sample.deviceGpuMedianPct === null || sample.deviceGpuMedianPct <= 100);
}

function summarize(pairs) {
  const stats = {};
  for (const key of metrics) {
    const valid = pairs.filter(([still, gif]) => Number.isFinite(still[key]) && Number.isFinite(gif[key]));
    const delta = valid.map(([still, gif]) => gif[key] - still[key]);
    stats[key] = valid.length === pairs.length ? {
      pairs: valid.length,
      still: median(valid.map(([row]) => row[key])),
      gif: median(valid.map(([, row]) => row[key])),
      difference: median(delta),
      range: [Math.min(...delta), Math.max(...delta)],
    } : { pairs: valid.length, still: null, gif: null, difference: null, range: null };
  }
  return stats;
}

function observation(row, signal) {
  if (signal === "decoder-thread") {
    assert.ok(!Object.hasOwn(row, "differentBytes"));
    assert.ok(Number.isSafeInteger(row.playbackTicks) && row.playbackTicks >= 0);
    assert.equal(row.worker, row.playbackTicks > 0);
    assert.equal(row.changed, row.worker);
  } else {
    assert.ok(!Object.hasOwn(row, "worker") && !Object.hasOwn(row, "playbackTicks"));
    assert.ok(Number.isSafeInteger(row.differentBytes) && row.differentBytes >= 0);
    assert.equal(row.changed, row.differentBytes > 1000);
  }
}

export function compare(tabs, backgrounds) {
  assert.equal(tabs.mode, "tabs");
  assert.equal(backgrounds.mode, "wallpapers");
  const signal = backgrounds.signal ?? "pixels";
  assert.ok(["pixels", "decoder-thread"].includes(signal));
  for (const report of [tabs, backgrounds]) {
    assert.equal(report.quick, false);
    assert.equal(report.complete, true);
    assert.match(report.build.commit, /^[0-9a-f]{40}$/);
    assert.match(report.build.executableSha256, /^[0-9a-f]{64}$/);
  }
  assert.deepEqual(tabs.build, backgrounds.build, "Different builds");
  assert.deepEqual(tabs.samples.map((row) => row.count), [3, 30, 100, 1]);
  for (const row of tabs.samples) {
    interval(row, row.count === 1 ? 8 : 12);
    if (row.count === 1) assert.equal(row.afterClose, true);
    else {
      assert.equal(row.draft, true);
      assert.ok(Number.isInteger(row.live) && row.live > 0 && row.live <= row.count);
    }
  }
  const expected = matrix(3).flatMap(({ round, moving, order }) => order.map((s) => ({ ...s, round, moving })));
  assert.equal(backgrounds.samples.length, expected.length);
  const byName = new Map();
  for (const [i, row] of backgrounds.samples.entries()) {
    const { name, browserTheme, appearance, round, moving } = row;
    assert.deepEqual({ name, browserTheme, appearance, round, moving }, expected[i]);
    interval(row, 8);
    assert.equal(row.warmupMs, i % 6 === 0 ? 12000 : 0);
    assert.ok(Array.isArray(row.rejected) && row.rejected.length <= 2);
    for (const prior of row.rejected) {
      assert.equal(prior.moving, moving);
      assert.ok(prior.seconds >= 8 && (prior.stable === false || prior.changed !== moving));
      observation(prior, signal);
    }
    assert.ok(Array.isArray(row.readiness) && row.readiness.length >= 1 && row.readiness.length <= 3);
    for (const check of row.readiness) observation(check, signal);
    assert.equal(row.readiness.at(-1).changed, moving);
    observation(row, signal);
    assert.equal(row.changed, moving);
    if (!byName.has(name)) byName.set(name, [[], [], []]);
    byName.get(name)[round - 1][Number(moving)] = row;
  }
  return {
    signal, build: tabs.build, tabs: tabs.samples,
    all: summarize([...byName.values()].flat()),
    scenes: Object.fromEntries([...byName].map(([name, pairs]) => [name, summarize(pairs)])),
  };
}

if (process.argv[1] === import.meta.filename) {
  assert.equal(process.argv.length, 4, "Expected tabs.json and wallpapers.json");
  const reports = process.argv.slice(2).map((file) => JSON.parse(readFileSync(file, "utf8")));
  console.log(JSON.stringify(compare(...reports), null, 2));
}
