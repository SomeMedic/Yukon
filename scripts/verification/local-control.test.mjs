import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { EventEmitter } from "node:events";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { checkBundle, checkFiles, checkSockets, identify, logHolders, options, observe, requestDenied, stop } from "./local-control.mjs";

const bundle = "/build/Yukon.app";
const data = "/scratch/data";
const binary = join(bundle, "Contents/MacOS/yukon");
const command = binary + " --data-dir=" + data + " --background";
const owner = { pid: 300, ppid: 1, started: 100, command };
const renderer = { pid: 301, ppid: 300, started: 101, command:
  bundle + "/Contents/Frameworks/Yukon Helper --type=renderer --user-data-dir=" + data + "/Chromium" };
const rows = [owner, renderer, { ...renderer, pid: 302, ppid: 301 }, { ...owner, pid: 303 }];
const good = "p300\nf1\ntREG\np301\nf3\ntIPv4\nPTCP\nTST=ESTABLISHED\np302\nf2\ntIPv6\nPUDP\n";
const result = (stdout, extra = {}) => ({ status: 0, stdout, stderr: "", ...extra });

test("только локальная сборка Yukon поддерживает обязательные тестовые параметры", () => {
  for (const executable of ["yukon", "other"]) {
    for (const id of ["dev.yukon.browser", "com.yukon.browser", ""]) {
      const check = () => checkBundle(bundle, (tool, args) => {
        assert.equal(tool, "/usr/bin/plutil");
        assert.equal(args.at(-1), bundle + "/Contents/Info.plist");
        return result(args[1] === "CFBundleExecutable" ? executable : id);
      });
      if (id === "dev.yukon.browser" && executable === "yukon") check();
      else assert.throws(check);
    }
  }
});

test("скрытая сборка и один about:blank без выдачи или принудительного запрета управления", () => {
  const { args, env, files } = options(data);
  assert.equal(env.HOME, data);
  assert.equal(env.CFFIXED_USER_HOME, data);
  assert.equal(env.YUKON_DATA_DIR, data);
  assert.equal(env.YUKON_BACKGROUND, "1");
  assert.match(env.YUKON_TEST, /(^|,)keychain=file(,|$)/);
  assert.match(env.YUKON_TEST, /(^|,)appDialog(,|$)/);
  assert.match(env.YUKON_INSTANCE, /downloadsDir=\/scratch\/data\/Downloads/);
  assert.match(env.YUKON_INSTANCE, /syncFolder=\/scratch\/data\/Sync/);
  for (const option of ["--background", "--data-dir=" + data, "--use-mock-keychain", "--disable-background-networking", "--disable-sync"]) {
    assert.ok(args.includes(option));
  }
  assert.deepEqual(files["session.json"].tabs.map(t => t.url), ["about:blank"]);
  assert.equal(files["telemetry.json"].sharing, false);
  assert.doesNotMatch(JSON.stringify({ args, env, files }), /cliControl|privateWindows|debugging|no-ipc|safe-mode|controlDoorbell|mock.engine/i);
  for (const bad of ["/scratch,x", "/scratch\nx", "/scratch/user name", "relative", "/x" + "y".repeat(100)]) {
    assert.throws(() => options(bad));
  }
});

test("дескрипторы 1 и 2 подтверждают владельца без чтения содержимого журнала", () => {
  assert.deepEqual(logHolders(result("", { status: 1 })), []);
  assert.deepEqual(logHolders(result("p300\nf1\nf2\np302\nf2\n")), [300, 302]);
  for (const text of ["", "p300", "f1", "p1\nf2", "p300\nf3", "p301\nf1\n?"]) {
    assert.throws(() => logHolders(result(text)));
  }
  assert.throws(() => logHolders(result("", { status: 1, stderr: "warning" })));
});

test("владелец подтверждается новым PID, отдельным выводом, бинарником и точной папкой", () => {
  const choose = (candidates, before = [], holders = [300]) => identify(binary, data, new Set(before), holders, candidates);
  assert.deepEqual(choose(rows), owner);
  assert.equal(choose(rows, [300]), undefined);
  assert.equal(choose(rows, [], [301]), undefined);
  assert.throws(() => choose(rows, [], [300, 303]));
  for (const change of [
    { pid: 1 }, { started: NaN }, { command: binary }, { command: command.replace(binary, binary + "2") },
    { command: command.replace(data, data + "-other") }, { command: command.replace("--background", "--no-ipc") },
  ]) assert.equal(choose([{ ...owner, ...change }]), undefined);
});

test("файлы управления запрещены и во вложенном профиле, даже при битой ссылке", t => {
  const dir = mkdtempSync(join(tmpdir(), "yukon-endpoints-"));
  t.after(() => rmSync(dir, { recursive: true }));
  mkdirSync(join(dir, "Chromium", "Default"), { recursive: true });
  checkFiles(dir);
  for (const name of ["YukonControl.sock", "YukonControl.json", "YukonControlApprovals.json", "DevToolsActivePort", "Chromium/YukonControl.json", "Chromium/DevToolsActivePort", "Chromium/Default/DevToolsActivePort"]) {
    const path = join(dir, name);
    for (const create of [() => writeFileSync(path, ""), () => symlinkSync("absent", path)]) {
      create();
      assert.throws(() => checkFiles(dir));
      rmSync(path);
    }
  }
});

test("обе команды требуют адресного отказа control-off, без ложного успеха на разрыве или таймауте", async () => {
  const id = 11;
  const error = { code: "failed", message: "Control is off." };
  for (const method of ["tabs.list", "control.devtoolsEndpoint"]) {
    const request = response => {
      const client = new EventEmitter();
      client.destroy = () => {};
      client.write = text => {
        assert.deepEqual(JSON.parse(text), { id, method, params: {} });
        if (response === "timeout") return;
        if (response === "close" || response === "error") return client.emit(response, new Error());
        const line = JSON.stringify(response) + "\n";
        client.emit("data", line.slice(0, 5));
        client.emit("data", line.slice(5));
      };
      queueMicrotask(() => client.emit("connect"));
      return requestDenied(() => client, id, method, 25);
    };
    await request({ id, error });
    for (const bad of ["close", "error", "timeout", { id, result: {} }, { id, error, result: {} }, { id: null, error },
      { id: 12, error }, { id, error: { ...error, code: "refused" } }, { id, error: { ...error, message: "Failed" } }]) {
      await assert.rejects(request(bad));
    }
  }
});

test("положительное подтверждение обхода дескрипторов требуется для каждого процесса", () => {
  const check = response => checkSockets([300, 301, 302], (file, args) => {
    assert.equal(file, "/usr/sbin/lsof");
    assert.ok(args.includes("300,301,302"));
    assert.ok(!args.includes("-i"));
    return response;
  });
  check(result(good));
  for (const response of [
    result(""), result(good, { status: 1 }), result(good, { stderr: "warning" }), result(good, { error: new Error() }),
    result(good.replace("p301", "p305")), result(good.replace("TST=ESTABLISHED\n", "")), result(good.replace("PTCP\n", "")),
    result(good.split("p302")[0]), result(good + "unsupported\n"), result(good.replace("f1\ntREG\n", "")),
  ]) assert.throws(() => check(response));
  for (const family of ["IPv4", "IPv6"]) {
    for (const pid of [300, 301, 302]) {
      assert.throws(() => check(result(good.replace("p" + pid + "\n", "p" + pid + "\nf7\nt" + family + "\nPTCP\nTST=LISTEN\n"))));
    }
  }
});

function clock() {
  let time = 0;
  return { now: () => time, pause: async ms => { time += ms; } };
}

test("проверка ждёт рендерер своего профиля, опрашивает потомков и отбрасывает смену процесса", async () => {
  const fixture = { ...clock(), table: () => rows, inspect: () => rows, files: () => {}, sockets: pids => assert.deepEqual(pids, [300, 301, 302]) };
  const report = await observe(owner, bundle, data, fixture);
  assert.ok(report.samples > 1 && report.elapsedMs >= 10000);
  for (const changed of [[], [owner], [{ ...owner, started: 222 }, renderer], [owner, { ...renderer, command: "other" }]]) {
    await assert.rejects(observe(owner, bundle, data, { ...fixture, ...clock(), sockets: () => {}, table: () => changed, inspect: () => changed }));
  }
  let call = 0;
  const replaced = rows.map(row => row.pid === 301 ? { ...row, started: 999 } : row);
  await assert.rejects(observe(owner, bundle, data, {
    ...fixture, ...clock(), table: () => call++ % 2 === 0 ? rows : replaced,
  }), /renderer-timeout/);
  await assert.rejects(observe(owner, bundle, data, { ...fixture, ...clock(), sockets: () => { throw new Error("listen"); } }), /listen/);
});

test("оставшийся потомок мешает принять завершение, сигналы получает только владелец", async () => {
  let current = [owner, renderer];
  const signals = [];
  await assert.rejects(stop(owner, [], {
    ...clock(), table: () => current, inspect: () => current,
    signal: pid => { signals.push(pid); current = [renderer]; },
  }), /process-remains/);
  assert.deepEqual(signals, [owner.pid]);
});

test("остановка проверяет владельца перед каждым сигналом и не принимает ошибку наблюдения за выход", async () => {
  for (const mode of ["normal", "stuck", "reused", "unknown", "changed"]) {
    let current = [owner];
    const killed = [];
    const run = stop(owner, [], {
      ...clock(), table: () => current, inspect: () => {
        if (mode === "unknown") throw new Error("unreadable");
        return mode === "changed" ? [{ ...owner, command: binary }] : current;
      },
      signal: (pid, name) => {
        assert.equal(pid, owner.pid);
        killed.push(name);
        if (mode === "reused") current = [{ ...owner, started: 500 }];
        if (mode === "normal" || name === "SIGKILL") current = [];
      },
    });
    if (["unknown", "changed"].includes(mode)) await assert.rejects(run);
    else await run;
    assert.deepEqual(killed, mode === "stuck" ? ["SIGTERM", "SIGKILL"] : ["unknown", "changed"].includes(mode) ? [] : ["SIGTERM"]);
  }
});

test("исчезновение запускаемого помощника сбрасывает отсчёт только при подтверждённом выходе", async () => {
  const transient = { ...renderer, pid: 305 };
  const run = (response, stillPresent = false) => {
    let first = true;
    return observe(owner, bundle, data, {
      ...clock(), files: () => {}, inspect: pids => rows.filter(row => pids.includes(row.pid)),
      table: () => first || stillPresent ? [...rows, transient] : rows,
      sockets: pids => {
        const sample = first ? response : result(good);
        first = false;
        checkSockets(pids, () => sample);
      },
    });
  };
  const partial = result(good, { status: 1 });
  const report = await run(partial);
  assert.equal(report.samples, 21);
  assert.equal(report.elapsedMs, 10000);
  await assert.rejects(run(partial, true));
  for (const response of [
    result(good), { ...partial, status: 2 }, { ...partial, stderr: "warning" },
    { ...partial, error: new Error("unavailable") }, { ...partial, stdout: good.split("p302")[0] },
    { ...partial, stdout: good + "p305\n" }, { ...partial, stdout: good + "p305\nf12\ntunknown\n" },
    { ...partial, stdout: good + "f5\ntunknown\n" }, { ...partial, stdout: good.replace("ESTABLISHED", "LISTEN") },
  ]) await assert.rejects(run(response));
});

test("после начала измерений частичная выборка останавливает проверку даже при выходе помощника", async () => {
  let samples = 0;
  await assert.rejects(observe(owner, bundle, data, {
    ...clock(), files: () => {}, inspect: () => rows,
    table: () => samples < 2 ? rows : rows.filter(row => row.pid !== 302),
    sockets: pids => {
      const sample = samples++ ? result(good.split("p302")[0], { status: 1 }) : result(good);
      checkSockets(pids, () => sample);
    },
  }), /lsof-incomplete/);
  assert.equal(samples, 2);
});
