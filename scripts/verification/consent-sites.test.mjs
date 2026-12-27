import assert from "node:assert/strict";
import test from "node:test";
import { checkAbort, checkRules, checkTransitions, kinds } from "./consent-sites.mjs";
import { checkPasskey } from "./privacy-api.mjs";

test("выдача разрешения действует только на выбранном сайте и в выбранном профиле", () => {
  const active = Object.fromEntries(kinds.map(k => [k, { value: "allow", isDefault: false }]));
  const others = Object.fromEntries(kinds.map(k => [k, { value: "ask", isDefault: true }]));
  checkRules([active, others, others], "allow");
  checkRules([others, others, others], "default");
  for (const key of kinds) {
    const missing = { ...active, [key]: undefined };
    const leaked = { ...others, [key]: active[key] };
    for (const pair of [[missing, others, others], [active, leaked, others], [active, others, leaked], [active]]) {
      assert.throws(() => checkRules(pair, "allow"));
    }
  }
});

test("страница видит все изменения в порядке применения правил", () => {
  const states = ["prompt", "granted", "denied", "prompt"];
  const all = kinds.map(() => states);
  checkTransitions(all, states);
  const location = ["prompt", "denied", "prompt"];
  const changed = all.with(kinds.indexOf("location"), location);
  checkTransitions(changed, states, location);
  assert.throws(() => checkTransitions(all, states, location));
  assert.throws(() => checkTransitions(changed, states));
  assert.throws(() => checkTransitions(all, states.slice(1)));
  assert.throws(() => checkTransitions(all.slice(1), states));
  for (let i = 0; i < all.length; i++) assert.throws(() => checkTransitions(all.with(i, states.toReversed()), states));
});

test("после отмены регистрации не остаётся ключа, даже при ошибке виртуальное устройство отключается", async () => {
  for (const outcome of ["cancelled", "created", "leftover", "whilePending", "failure"]) {
    let requested = false, cancelled = false;
    const checks = [];
    const cleanup = [];
    const page = {
      async send(method, params) {
        switch (method) {
          case "WebAuthn.enable": return assert.equal(params.enableUI, false);
          case "WebAuthn.addVirtualAuthenticator":
            assert.equal(params.options.automaticPresenceSimulation, false);
            return { authenticatorId: "test" };
          case "WebAuthn.getCredentials":
            assert.equal(params.authenticatorId, "test");
            checks.push(cancelled ? "after" : requested ? "pending" : "before");
            const unexpected = cancelled ? outcome === "leftover" : requested && outcome === "whilePending";
            return { credentials: unexpected ? [{}] : [] };
          case "Emulation.setFocusEmulationEnabled": return cleanup.push(params.enabled);
          case "WebAuthn.removeVirtualAuthenticator": return cleanup.push(params.authenticatorId);
          case "WebAuthn.disable": return cleanup.push("disabled");
          default: assert.fail(method);
        }
      },
      async eval(source) {
        if (!requested) {
          requested = true;
          if (outcome === "failure") throw new Error("test failure");
          return true;
        }
        assert.equal(source, "window.cancelRegistration()");
        cancelled = true;
        return outcome === "created" ? "created" : "AbortError";
      },
    };
    if (outcome === "cancelled") await checkAbort(page);
    else await assert.rejects(checkAbort(page));
    assert.ok(requested);
    if (outcome !== "failure") assert.ok(cancelled);
    if (outcome === "cancelled") assert.deepEqual(checks, ["before", "pending", "after"]);
    assert.deepEqual(cleanup, [true, false, "test", "disabled"]);
  }
});

test("виртуальный USB-ключ требует успешного создания и входа, очищается после каждого исхода", async () => {
  for (const outcome of ["success", "invalid", "failure", "leftover"]) {
    const events = [];
    const page = {
      async send(method, args) {
        events.push(method === "Emulation.setFocusEmulationEnabled" ? args.enabled : method);
        if (method === "WebAuthn.enable") assert.equal(args.enableUI, false);
        if (method === "WebAuthn.addVirtualAuthenticator") {
          assert.equal(args.options.transport, "usb");
          assert.equal(args.options.protocol, "ctap2");
          assert.equal(args.options.automaticPresenceSimulation, true);
          return { authenticatorId: "key" };
        }
        if (args?.authenticatorId) assert.equal(args.authenticatorId, "key");
        if (method === "WebAuthn.getCredentials") {
          assert.ok(events.includes("WebAuthn.clearCredentials"));
          return { credentials: outcome === "leftover" ? [{}] : [] };
        }
      },
      async eval() {
        events.push("exercise");
        if (outcome === "failure") throw Error("device failed");
        return {
          attached: true, same: outcome !== "invalid", site: true, operations: ["webauthn.create", "webauthn.get"],
          distinct: true, signed: true,
        };
      },
    };
    if (outcome === "success") await checkPasskey(page, "usb");
    else await assert.rejects(checkPasskey(page, "usb"));
    assert.deepEqual(events.slice(0, 4), ["WebAuthn.enable", "WebAuthn.addVirtualAuthenticator", true, "exercise"]);
    assert.deepEqual(events.slice(-3), [false, "WebAuthn.removeVirtualAuthenticator", "WebAuthn.disable"]);
  }
});

test("ошибка удаления виртуального ключа не скрывает исходную ошибку сценария", async () => {
  const cleanup = [];
  const page = {
    async send(method, args) {
      if (method === "WebAuthn.addVirtualAuthenticator") return { authenticatorId: "temporary" };
      if (method === "WebAuthn.getCredentials") return { credentials: [] };
      if (method === "Emulation.setFocusEmulationEnabled" && !args.enabled) cleanup.push("blur");
      if (method === "WebAuthn.removeVirtualAuthenticator") throw Error("device cleanup");
      if (method === "WebAuthn.disable") cleanup.push("disabled");
    },
    async eval() { throw Error("operation failed"); },
  };
  await assert.rejects(checkAbort(page), error => {
    assert.ok(error instanceof AggregateError);
    assert.deepEqual(error.errors.map(item => item.message), ["operation failed", "device cleanup"]);
    return true;
  });
  assert.deepEqual(cleanup, ["blur", "disabled"]);
});
