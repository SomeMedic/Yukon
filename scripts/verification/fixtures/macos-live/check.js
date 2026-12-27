"use strict";
const labels = new Map([
  ["camera", "Камера"], ["microphone", "Микрофон"], ["location", "Геопозиция"],
  ["notifications", "Уведомления"], ["screen", "Выбор экрана"],
]);
const words = {
  granted: "Доступ получен", denied: "Нет доступа или запрос отменён", default: "Без ответа",
  unavailable: "Недоступно", timeout: "Время ожидания истекло", error: "Ошибка",
  stopped: "Поток остановлен", pending: "Ожидание ответа…", idle: "Ещё не проверено",
};
async function record(resource, result) {
  try {
    const res = await fetch("result", {
      method: "POST", credentials: "omit", redirect: "error", keepalive: true,
      headers: { "Content-Type": "application/json" }, body: JSON.stringify({ resource, result }),
    });
    if (!res.ok) throw Error();
  } catch {
    document.querySelector("#saved").textContent = "Не удалось сохранить результат на этом Mac. Сообщите только результат проверки в чате.";
  }
}

const marks = new Set();
for (const button of document.querySelectorAll("[data-auth]")) {
  button.onclick = event => {
    if (!event.isTrusted) return;
    const answer = button.dataset.auth;
    if (marks.has(answer)) return;
    marks.add(answer);
    button.setAttribute("aria-pressed", "true");
    button.disabled = true;
    document.querySelector("#auth-state").textContent = "Отмечено · " + marks.size;
    void record("owner", answer);
  };
}

async function check(key) {
  if (key === "notifications") return "Notification" in window ? Notification.requestPermission() : "unavailable";
  if (key === "location") {
    if (!navigator.geolocation) return "unavailable";
    return new Promise(resolve => navigator.geolocation.getCurrentPosition(
      () => resolve("granted"),
      failure => resolve((["error", "denied", "unavailable", "timeout"])[failure.code] ?? "error"),
      { timeout: 20000, maximumAge: 0, enableHighAccuracy: false },
    ));
  }
  const devices = navigator.mediaDevices;
  if (!devices || !(key === "screen" ? devices.getDisplayMedia : devices.getUserMedia)) return "unavailable";
  const stream = key === "screen" ? await devices.getDisplayMedia({ video: true, audio: false }) :
    await devices.getUserMedia({ video: key === "camera", audio: key === "microphone" });
  const tracks = stream.getTracks();
  for (const track of tracks) track.stop();
  return tracks.length && tracks.every(t => t.readyState === "ended") ? "stopped" : "error";
}

for (const [key, label] of labels) {
  const row = document.createElement("div");
  const button = document.createElement("button");
  const text = document.createElement("output");
  button.textContent = label;
  text.textContent = words.idle;
  text.setAttribute("aria-live", "polite");
  row.append(button, text);
  document.querySelector("#requests").append(row);
  button.onclick = async event => {
    if (!event.isTrusted) return;
    const buttons = document.querySelectorAll("#requests button");
    for (const b of buttons) b.disabled = true;
    text.textContent = words.pending;
    let result;
    try {
      result = await check(key);
    } catch (error) {
      result = ["NotAllowedError", "AbortError", "SecurityError"].includes(error.name) ? "denied" :
        ["NotFoundError", "NotReadableError"].includes(error.name) ? "unavailable" : "error";
    } finally {
      for (const b of buttons) b.disabled = false;
    }
    text.textContent = words[result] ?? words.error;
    await record(key, result);
  };
}
