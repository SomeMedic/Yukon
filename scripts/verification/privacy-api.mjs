import assert from "node:assert/strict";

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

async function passkey() {
  if (!isSecureContext || location.hostname !== "localhost" || window !== top) throw new Error("expected local page");
  const bytes = n => crypto.getRandomValues(new Uint8Array(n));
  const rpId = "localhost";
  const create = await navigator.credentials.create({ publicKey: {
    challenge: bytes(32), rp: { id: rpId, name: "Yukon" },
    user: { id: bytes(16), name: "river", displayName: "River" },
    pubKeyCredParams: [{ type: "public-key", alg: -7 }],
    authenticatorSelection: { authenticatorAttachment: "platform", residentKey: "required", userVerification: "required" },
    timeout: 8000,
  } });
  const get = await navigator.credentials.get({ publicKey: {
    challenge: bytes(32), rpId, userVerification: "required", timeout: 8000,
    allowCredentials: [{ type: "public-key", id: create.rawId, transports: ["internal"] }],
  } });
  const data = credential => JSON.parse(new TextDecoder().decode(credential.response.clientDataJSON));
  const registration = data(create), login = data(get);
  return {
    same: !!create.id && create.id === get.id,
    site: registration.origin === location.origin && login.origin === location.origin,
    operations: [registration.type, login.type], distinct: registration.challenge !== login.challenge,
    signed: get.response.signature.byteLength > 0,
  };
}

export async function checkPasskey(page) {
  await page.send("WebAuthn.enable", { enableUI: false });
  try {
    const { authenticatorId } = await page.send("WebAuthn.addVirtualAuthenticator", { options: {
      protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true,
      isUserVerified: true, automaticPresenceSimulation: true,
    } });
    assert.ok(authenticatorId);
    try {
      await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      const result = await page.eval("(" + passkey + ")()", { userGesture: true, timeout: 20000 });
      assert.deepEqual(result, {
        same: true, site: true, operations: ["webauthn.create", "webauthn.get"], distinct: true, signed: true,
      });
    } finally {
      try { await page.send("Emulation.setFocusEmulationEnabled", { enabled: false }); }
      finally { await page.send("WebAuthn.removeVirtualAuthenticator", { authenticatorId }); }
    }
  } finally { await page.send("WebAuthn.disable"); }
}
