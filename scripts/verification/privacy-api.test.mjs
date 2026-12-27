import assert from "node:assert/strict";
import test from "node:test";
import { checkDenied, checkPasskey, checkPermissionStates } from "./privacy-api.mjs";

const states = { camera: "denied", microphone: "denied", geolocation: "denied", notifications: "denied" };
const refused = {
  camera: "NotAllowedError", microphone: "NotAllowedError",
  geolocation: 1, notifications: "denied", screen: "NotAllowedError",
};

test("отказы API подтверждаются отдельно для каждого ресурса", () => {
  checkDenied({ states, refused, policy: true });
  for (const name of Object.keys(refused)) {
    for (const value of [null, "granted", "NotFoundError", "TimeoutError"]) {
      assert.throws(() => checkDenied({ states, refused: { ...refused, [name]: value }, policy: true }));
    }
  }
  assert.throws(() => checkDenied({ states, refused, policy: false }));
  assert.throws(() => checkDenied({ states, refused, policy: true, extra: true }));
});

test("состояние каждого разрешения сверяется с контрольным до изменения", () => {
  const defaults = Object.fromEntries(Object.keys(states).map(key => [key, "prompt"]));
  checkPermissionStates(defaults);
  for (const name of Object.keys(states)) {
    for (const value of [null, "denied", "granted", "unknown", undefined]) {
      assert.throws(() => checkPermissionStates({ ...defaults, [name]: value }));
    }
    assert.throws(() => checkDenied({ states: { ...states, [name]: "prompt" }, refused, policy: true }));
  }
});

test("виртуальное устройство удаляется даже после ошибки страницы", async () => {
  const methods = [];
  const page = {
    async send(method, params) {
      methods.push(method);
      if (method === "WebAuthn.addVirtualAuthenticator") return { authenticatorId: "virtual" };
      if (method === "WebAuthn.removeVirtualAuthenticator") assert.equal(params.authenticatorId, "virtual");
    },
    async eval() { throw new Error("cancelled"); },
  };
  await assert.rejects(checkPasskey(page), /cancelled/);
  assert.deepEqual(methods.filter(method => method.startsWith("WebAuthn.")), [
    "WebAuthn.enable", "WebAuthn.addVirtualAuthenticator", "WebAuthn.removeVirtualAuthenticator", "WebAuthn.disable",
  ]);
});
