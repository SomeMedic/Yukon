const form = document.querySelector("form");
const nameField = form.elements.namedItem("name");
const video = document.querySelector("video");

function database(value) {
  return new Promise((resolve, reject) => {
    const db = indexedDB.open("notebook", 1);
    db.onupgradeneeded = () => db.result.createObjectStore("drafts");
    db.onerror = () => reject(db.error);
    db.onsuccess = () => {
      const tx = db.result.transaction("drafts", value ? "readwrite" : "readonly");
      const store = tx.objectStore("drafts");
      const request = value ? store.put(value, "route") : store.get("route");
      tx.onabort = () => reject(tx.error);
      tx.oncomplete = () => resolve(request.result);
      db.result.close();
    };
  });
}

async function restore() {
  if (!navigator.serviceWorker.controller) throw new Error("Page has no controller");
  const stored = await fetch("stored");
  if (!stored.ok) throw new Error("Missing cached response");
  return [localStorage.getItem("route"), await database(), await stored.text()];
}

async function submitForm() {
  if (!form.checkValidity()) throw new Error("Test form is incomplete");
  await navigator.serviceWorker.register("worker.js");
  await navigator.serviceWorker.ready;
  if (!navigator.serviceWorker.controller) await new Promise(resolve => {
    navigator.serviceWorker.addEventListener("controllerchange", resolve, { once: true });
  });
  const submitted = new Promise(resolve => form.addEventListener("submit", event => {
    event.preventDefault();
    resolve(new FormData(form));
  }, { once: true }));
  form.requestSubmit();
  const result = await fetch("upload", { method: "POST", body: await submitted });
  if (!result.ok) throw new Error("Upload rejected with " + result.status);
  const key = await result.text();
  localStorage.setItem("route", nameField.value);
  await database(key);
  const cache = await caches.open("yukon");
  await cache.put("stored", new Response(key));
  return restore();
}

function syntheticVideo() {
  const canvas = document.createElement("canvas");
  canvas.width = 320;
  canvas.height = 180;
  const drawing = canvas.getContext("2d");
  const stream = canvas.captureStream(20);
  let i = 0;
  const interval = setInterval(() => {
    drawing.fillStyle = "rgb(" + i++ * 17 % 255 + ", 90, 170)";
    drawing.fillRect(0, 0, canvas.width, canvas.height);
    drawing.fillStyle = "#ffffff";
    drawing.fillText("Yukon " + i, 10, 20);
  }, 50);
  return { stream, stop() {
    clearInterval(interval);
    for (const track of stream.getTracks()) track.stop();
  } };
}

async function streamMovie() {
  const source = syntheticVideo();
  try {
    const chunks = [];
    const recorder = new MediaRecorder(source.stream, { mimeType: "video/webm;codecs=vp8" });
    const done = new Promise((resolve, reject) => {
      recorder.ondataavailable = event => {
        chunks.push(event.data);
        if (chunks.length === 6 && recorder.state !== "inactive") recorder.stop();
      };
      recorder.onstop = resolve;
      recorder.onerror = event => reject(event.error);
    });
    recorder.start(300);
    await done;
    const body = new Blob(chunks, { type: "video/webm" });
    if (!(await fetch("movie", { method: "POST", body })).ok) throw new Error("Recording rejected");
    video.src = "movie";
    await video.play();
    await new Promise(resolve => video.addEventListener("ended", resolve, { once: true }));
    return { size: body.size, width: video.videoWidth, height: video.videoHeight, time: video.currentTime,
      decoded: video.getVideoPlaybackQuality().totalVideoFrames };
  } finally {
    source.stop();
  }
}

async function protectedMedia() {
  video.remove();
  let stage = "configuration";
  try {
    const access = await navigator.requestMediaKeySystemAccess("com.widevine.alpha", [{
      distinctiveIdentifier: "not-allowed", persistentState: "not-allowed", sessionTypes: ["temporary"],
      videoCapabilities: [{ contentType: 'video/webm; codecs="vp9"' }],
    }]);
    stage = "createMediaKeys";
    const keys = await access.createMediaKeys();
    return { stage, ready: keys instanceof MediaKeys };
  } catch (error) {
    if (error.name !== "NotSupportedError") throw error;
    return { stage, ready: false, reason: error.name };
  }
}

async function callPeer(port) {
  const source = syntheticVideo();
  const config = { iceServers: [{ urls: "stun:127.0.0.1:" + port }] };
  const sender = new RTCPeerConnection(config);
  const receiver = new RTCPeerConnection(config);
  const context = new AudioContext();
  const tone = context.createOscillator();
  try {
    const audio = context.createMediaStreamDestination();
    tone.connect(audio);
    tone.start();
    const candidates = [];
    const bounded = (task, stage) => {
      let timer;
      const timeout = new Promise((_, fail) => {
        timer = setTimeout(() => {
          const status = [stage, sender.iceGatheringState, receiver.iceGatheringState, sender.connectionState,
            receiver.connectionState, video.readyState, context.state, ...candidates];
          fail(new Error(status.join(" ")));
        }, 4500);
      });
      return Promise.race([task, timeout]).finally(() => clearTimeout(timer));
    };
    await bounded(context.resume(), "audio");
    const peerMedia = new MediaStream();
    receiver.ontrack = event => peerMedia.addTrack(event.track);
    video.removeAttribute("src");
    video.srcObject = peerMedia;
    source.stream.addTrack(audio.stream.getAudioTracks()[0]);
    for (const track of source.stream.getTracks()) sender.addTrack(track, source.stream);
    const exchange = async (from, to) => {
      const done = new Promise(resolve => {
        from.onicecandidate = event => {
          if (event.candidate === null) resolve();
          else candidates.push(event.candidate.type);
        };
      });
      await from.setLocalDescription();
      await done;
      await to.setRemoteDescription(from.localDescription);
    };
    await bounded(exchange(sender, receiver), "offer");
    await bounded(exchange(receiver, sender), "answer");
    await bounded(video.play(), "play");
    const deadline = performance.now() + 4800;
    while (performance.now() < deadline) {
      const packets = {};
      for (const stat of (await receiver.getStats()).values()) {
        if (stat.type === "inbound-rtp") packets[stat.kind] = stat.packetsReceived;
      }
      if (packets.audio > 1 && packets.video > 1 && video.currentTime > 0.5 && video.videoWidth) {
        return { packets, width: video.videoWidth, connected: receiver.connectionState, playing: !video.paused };
      }
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw new Error("No inbound media after connection");
  } finally {
    sender.close();
    receiver.close();
    source.stop();
    tone.stop();
    video.srcObject = null;
    await context.close();
  }
}
