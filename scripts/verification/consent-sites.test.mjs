import assert from "node:assert/strict";
import test from "node:test";
import { checkAbort, checkRules, checkTransitions, kinds } from "./consent-sites.mjs";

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
  for (const outcome of ["cancelled", "created", "leftover", "failure"]) {
    let requested = false;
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
            return { credentials: requested && outcome === "leftover" ? [{}] : [] };
          case "Emulation.setFocusEmulationEnabled": return cleanup.push(params.enabled);
          case "WebAuthn.removeVirtualAuthenticator": return cleanup.push(params.authenticatorId);
          case "WebAuthn.disable": return cleanup.push("disabled");
          default: assert.fail(method);
        }
      },
      async eval() {
        requested = true;
        if (outcome === "failure") throw new Error("test failure");
        return outcome === "created" ? "created" : "AbortError";
      },
    };
    if (outcome === "cancelled") await checkAbort(page);
    else await assert.rejects(checkAbort(page));
    assert.ok(requested);
    assert.deepEqual(cleanup, [true, false, "test", "disabled"]);
  }
});
