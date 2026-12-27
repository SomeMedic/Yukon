import assert from "node:assert/strict";
import { withCleanup } from "../lib/instance.mjs";

const blocked = { camera: "denied", microphone: "denied", geolocation: "denied", notifications: "denied" };

export function checkPermissionStates(states) {
  assert.deepEqual(states, { camera: "prompt", microphone: "prompt", geolocation: "prompt", notifications: "prompt" });
}

export function checkDenied(report) {
  assert.deepEqual(report, {
    states: blocked, policy: true,
    refused: {
      camera: "NotAllowedError", microphone: "NotAllowedError",
      geolocation: 1, notifications: "denied", screen: "NotAllowedError",
    },
  });
}

export async function visitPermissions(request) {
  const send = report => fetch(location.pathname, { method: "POST", body: JSON.stringify(report) });
  try {
    const states = {};
    for (const name of ["camera", "microphone", "geolocation", "notifications"]) {
      states[name] = (await navigator.permissions.query({ name })).state;
    }
    if (!request) return send({ states });
    const features = document.featurePolicy;
    const policy = features.features().includes("display-capture") && !features.allowsFeature("display-capture");
    if (!policy || !Object.values(states).every(value => value === "denied")) return send({ states, policy });
    const attempt = async start => {
      try {
        const stream = await start();
        stream.getTracks().forEach(track => track.stop());
        return "unexpected stream";
      } catch (error) { return error.name; }
    };
    const media = navigator.mediaDevices;
    const refused = {
      camera: await attempt(() => media.getUserMedia({ video: true })),
      microphone: await attempt(() => media.getUserMedia({ audio: true })),
      geolocation: await new Promise(resolve => navigator.geolocation.getCurrentPosition(
        () => resolve("unexpected position"), error => resolve(error.code), { timeout: 4000 },
      )),
      notifications: await Notification.requestPermission(),
      screen: await attempt(() => media.getDisplayMedia({ video: true })),
    };
    await send({ states, refused, policy });
  } catch (error) { await send({ error: error.name }); }
}

async function passkey(transport) {
  if (!isSecureContext || location.hostname !== "localhost" || window !== top) throw new Error("expected local page");
  const bytes = n => crypto.getRandomValues(new Uint8Array(n));
  const rpId = "localhost";
  const create = await navigator.credentials.create({ publicKey: {
    challenge: bytes(32), rp: { id: rpId, name: "Yukon" },
    user: { id: bytes(16), name: "river", displayName: "River" },
    pubKeyCredParams: [{ type: "public-key", alg: -7 }],
    authenticatorSelection: {
      authenticatorAttachment: transport === "usb" ? "cross-platform" : "platform",
      residentKey: transport === "usb" ? "discouraged" : "required", userVerification: "required",
    },
    timeout: 8000,
  } });
  const get = await navigator.credentials.get({ publicKey: {
    challenge: bytes(32), rpId, userVerification: "required", timeout: 8000,
    allowCredentials: [{ type: "public-key", id: create.rawId, transports: [transport] }],
  } });
  const data = credential => JSON.parse(new TextDecoder().decode(credential.response.clientDataJSON));
  const registration = data(create), login = data(get);
  return {
    attached: create.authenticatorAttachment === (transport === "usb" ? "cross-platform" : "platform"),
    same: !!create.id && create.id === get.id,
    site: registration.origin === location.origin && login.origin === location.origin,
    operations: [registration.type, login.type], distinct: registration.challenge !== login.challenge,
    signed: get.response.signature.byteLength > 0,
  };
}

export function checkPasskey(page, transport = "internal") {
  return withAuthenticator(page, transport, true, async authenticatorId => {
    const result = await page.eval("(" + passkey + ")(" + JSON.stringify(transport) + ")", { userGesture: true, timeout: 20000 });
    assert.deepEqual(result, {
      attached: true, same: true, site: true, operations: ["webauthn.create", "webauthn.get"], distinct: true, signed: true,
    });
    await page.send("WebAuthn.clearCredentials", { authenticatorId });
  });
}

export async function withAuthenticator(page, transport, present, exercise) {
  assert.ok(transport === "internal" || transport === "usb");
  await page.send("WebAuthn.enable", { enableUI: false });
  await withCleanup(async () => {
    const { authenticatorId } = await page.send("WebAuthn.addVirtualAuthenticator", { options: {
      protocol: "ctap2", transport, hasResidentKey: transport === "internal", hasUserVerification: true,
      isUserVerified: true, automaticPresenceSimulation: present,
    } });
    assert.ok(authenticatorId);
    await withCleanup(async () => {
      await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await exercise(authenticatorId);
      const { credentials } = await page.send("WebAuthn.getCredentials", { authenticatorId });
      assert.equal(credentials.length, 0);
    }, () => withCleanup(
      () => page.send("Emulation.setFocusEmulationEnabled", { enabled: false }),
      () => page.send("WebAuthn.removeVirtualAuthenticator", { authenticatorId }),
    ));
  }, () => page.send("WebAuthn.disable"));
}
