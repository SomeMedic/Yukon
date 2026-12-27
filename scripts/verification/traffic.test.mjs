import assert from "node:assert/strict";
import { test } from "node:test";
import { testCopyArgs } from "../lib/launchEnv.mjs";
import { idleDuration, measure, options, snapshot } from "./traffic.mjs";

const app = {
  app: "/build/Yukon.app", binary: "/build/Yukon.app/Contents/MacOS/yukon",
  pid: 300, port: 4444, stillOwned: () => true,
};
const rows = [
  { pid: 300, ppid: 1, started: 1, command: app.binary },
  { pid: 301, ppid: 300, started: 2, command: app.app + "/Contents/Network" },
  { pid: 302, ppid: 301, started: 3, command: app.app + "/Contents/Helper" },
  { pid: 303, ppid: 1, started: 1, command: app.binary },
  { pid: 304, ppid: 300, started: 1, command: "/other/program " + app.binary },
];
const listener = "p300\nf12\nPTCP\nn127.0.0.1:4444\nTST=LISTEN\n";
const response = (stdout, extra) => ({ stdout, stderr: "", status: 0, ...extra });
const sample = (output = listener, extra) => snapshot(app, () => rows, () => response(output, extra));

test("новый профиль скрытой копии не включает телеметрию и не блокирует фоновые запросы", () => {
  const config = options("/scratch", "http://127.0.0.1:5555/page");
  assert.deepEqual(testCopyArgs(config.args, config), ["--use-mock-keychain"]);
  assert.deepEqual(config.test, { keychain: "file" });
  assert.equal(config.instance.syncFolder, "/scratch/Sync");
  assert.equal(config.files["telemetry.json"].sharing, false);
  assert.deepEqual(config.session.tabs.map(tab => tab.url), ["http://127.0.0.1:5555/page"]);
});

test("сокеты читаются только у проверенного процесса и его помощников из той же сборки", () => {
  const result = snapshot(app, () => rows, (file, args) => {
    assert.equal(file, "/usr/sbin/lsof");
    assert.deepEqual(args, ["-nP", "-a", "-p", "300,301,302", "-i", "-FpfPnT"]);
    return response(listener);
  });
  assert.equal(result.children, 2);
  assert.equal(result.listen.loopback, 1);
  assert.equal(result.tcp.loopback, 0);
  let calls = 0;
  for (const unknown of [{ ...app, stillOwned: () => false }, { ...app, pid: 0 }, { ...app, pid: 301 }]) {
    assert.equal(snapshot(unknown, () => rows, () => calls++).error, "ownership");
  }
  assert.equal(calls, 0);
});

test("смена идентичности процесса или посторонний PID делает снимок непригодным", () => {
  let reads = 0;
  const after = rows.map(row => row.pid === 301 ? { ...row, started: 6 } : row);
  const changed = snapshot(app, () => reads++ ? after : rows, () => response(listener + "p301\nf4\nPUDP\nn*:1313\n"));
  assert.equal(changed.error, "ownership");
  assert.equal(sample(listener + "p303\nf4\nPUDP\nn*:1234\n").error, "ownership");
});

test("TCP, UDP, слушатели и неизвестные адреса учитываются отдельно и без адресов в отчёте", () => {
  const result = sample(listener + [
    "f8", "PTCP", "n*:8989", "TST=LISTEN", "p301",
    "f1", "PTCP", "n[::1]:100->[::1]:200", "TST=ESTABLISHED",
    "f2", "PTCP", "n127.0.0.1:1224->127.7.8.9:99",
    "f3", "PTCP", "n[::1]:12->[::ffff:127.0.0.1]:4900",
    "f4", "PTCP", "n[::1]:12->[2001:db8::3]:443", "TST=SYN_SENT",
    "f5", "PTCP", "n*:44->example.invalid:44",
    "f6", "PUDP", "n*:4321", "f7", "PUDP", "n*:321->203.0.113.4:443",
    "f8", "PUDP", "n*:345->10.0.0.1:433",
    "f9", "PUDP", "n[::1]:423->[fe80::5%en0]:53",
    "f10", "PUDP", "n*:432->*:0", "f11", "PICMP", "nunknown",
  ].join("\n"));
  assert.equal(result.listen.wildcard, 1);
  assert.deepEqual(result.tcp, { loopback: 3, localNetwork: 0, external: 1, unknown: 1 });
  assert.deepEqual(result.udp, { loopback: 0, localNetwork: 2, external: 1, unknown: 1 });
  assert.equal(result.udpNoPeer, 1);
  assert.equal(result.other, 1);
  assert.doesNotMatch(JSON.stringify(result), /127\.|203\.|example|2001:|fe80|4321|301/);
});

test("нет ложного нуля при ошибке lsof, пустом результате или отсутствии контрольного слушателя", () => {
  for (const args of [{ error: new Error("/Users/profile") }, { status: 1 }, { stderr: "private name" }]) {
    assert.deepEqual(sample(listener, args), { error: "lsof" });
  }
  for (const stdout of ["", "p300\nf32\nPTCP\nn127.0.0.1:3229\n"]) {
    assert.deepEqual(sample(stdout), { error: "listener" });
  }
  assert.deepEqual(sample("f12\nPTCP\n"), { error: "format" });
});

test("интервал 30 секунд включает обе границы, повторные наблюдения и пропуски различимы", async () => {
  let time = 0;
  const stats = await measure(30000, () => time === 2000 ? { error: "lsof" } : sample(), {
    now: () => time, pause: ms => { time += ms; },
  });
  assert.equal(stats.elapsedMs, 30000);
  assert.equal(stats.samples, 30);
  assert.equal(stats.listen.loopback, 30);
  assert.deepEqual(stats.errors, { lsof: 1 });
  assert.equal(stats.maxChildren, 2);
});

test("проверка слушателя требует именно порт и процесс запущенной копии", () => {
  for (const candidate of [listener.replace("4444", "8888"), listener.replace("300", "301"), listener.replace("127.0.0.1", "*")]) {
    assert.deepEqual(sample(candidate), { error: "listener" });
  }
});

test("фаза запуска ждёт выдачи страницы и не переходит к простою при таймауте", async () => {
  let time = 0;
  const clock = { now: () => time, pause: ms => { time += ms; } };
  const startup = await measure(5000, () => sample(), { ...clock, ready: () => time >= 8000 });
  assert.equal(startup.elapsedMs, 8000);
  assert.equal(startup.samples, 9);
  await assert.rejects(measure(5000, () => sample(), { ...clock, ready: () => false }), /fixture/);
  assert.equal(time, 38000);
});

test("при отмене новый снимок не запрашивается", async () => {
  const controller = new AbortController();
  controller.abort();
  let reads = 0;
  await assert.rejects(measure(30000, () => reads++, { signal: controller.signal }), { name: "AbortError" });
  assert.equal(reads, 0);
});

test("a longer idle audit is explicit and still bounded", () => {
  assert.equal(idleDuration(["--run"]), 30000);
  assert.equal(idleDuration(["--run", "--long"]), 300000);
  for (const invalid of [[], ["--long"], ["--run", "0"], ["--run", "--long", "extra"]]) {
    assert.equal(idleDuration(invalid), null);
  }
});

test("only a confirmed helper exit permits a fresh sample, never partial socket data or PID reuse", () => {
  const after = rows.filter(row => row.pid !== 302);
  const failed = response(listener, { status: 1 });
  const run = (next, first = failed, last = response(listener)) => {
    let calls = 0;
    const result = snapshot(app, () => calls ? next : rows, () => calls++ ? last : first);
    return { calls, result };
  };
  const ok = run(after);
  assert.equal(ok.calls, 2);
  assert.equal(ok.result.reobserved, true);
  assert.equal(ok.result.children, 1);
  assert.equal(ok.result.listen.loopback, 1);
  for (const invalid of [
    run(rows), run(rows.map(row => row.pid === 302 ? { ...row, started: 9 } : row)),
    run(rows.slice(1)), run(after, failed, failed), run(after, response("", { status: 1 })),
    run(after, { ...failed, stderr: "warning" }), run(after, { ...failed, error: new Error() }),
    run(after, response(listener + "p399\nf1\nPUDP\nn*:3131\n", { status: 1 })),
  ]) assert.ok(invalid.result.error && !invalid.result.listen);
});
