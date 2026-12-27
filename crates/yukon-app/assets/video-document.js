(locale) => {
  if (window !== window.top || !document.contentType.startsWith("video/")) return false;
  const video = document.body?.firstElementChild;
  if (!(video instanceof HTMLVideoElement) || !video.controls || video.error) return false;
  const doc = new URL(location.href);
  if (!["file:", "https:", "http:"].includes(doc.protocol) || !/\.(?:mp4|m4v|mov|webm|ogg|ogv|mkv)$/i.test(doc.pathname)) return false;
  if (document.querySelector("yukon-video") || document.querySelectorAll("video").length !== 1) return false;
  const russian = locale === "ru";
  const chinese = locale === "zh-Hans";
  const t = (en, ru, zh) => russian ? ru : chinese ? zh : en;
  const host = document.createElement("yukon-video");
  const shadow = host.attachShadow({ mode: "closed" });
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`
:host{all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none;display:block;color:#fff;font:500 15px/1.25 -apple-system,BlinkMacSystemFont,system-ui,sans-serif;color-scheme:dark}
.hud{--inset:clamp(12px,3vw,31px);position:absolute;inset:0;display:flex;flex-direction:column;justify-content:space-between;gap:11px;padding:var(--inset);background:linear-gradient(rgb(0 0 0/.68),transparent 25%,transparent 75%,rgb(0 0 0/.82));text-shadow:0 1px 5px #0009;transition:opacity 150ms}
.hud.idle:not(:focus-within){opacity:0}
.hud.idle:not(:focus-within) *{pointer-events:none}
.top,.bottom,.timeline,.transport{display:flex;align-items:center;min-width:0;gap:16px}
.top,.bottom{pointer-events:auto}
.top{height:26px}
.top strong,.top span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.top strong{font-size:22px;letter-spacing:-.4px}
.top span{font-size:17px;line-height:18px;border-left:1px solid #ffffff85;padding-left:16px}
.grow{flex:1}
.bottom{flex-direction:column;gap:18.5px}
.timeline,.transport{width:100%}
.timeline{font:500 13px/16px ui-monospace,Menlo,monospace;letter-spacing:.25px;gap:14px}
.transport{gap:clamp(15px,3vw,27px);min-height:27px}
button,select,input{font:inherit;color:inherit;border:0;padding:0;cursor:pointer}
button,select,.settings{appearance:none;background:none;min-width:32px;height:32px;font-size:16px;font-weight:600;display:flex;align-items:center;justify-content:center;margin:-5px;border-radius:7px;text-align:center;outline-offset:3px;text-shadow:inherit}
button:disabled,input:disabled{cursor:default;opacity:.55}
button:enabled:hover,select:hover,button[aria-pressed=true],.settings:hover{background:#ffffff36}
svg{filter:drop-shadow(0 1px 3px #0006);width:24px;height:24px;stroke:currentColor;fill:none;stroke-width:1.75;stroke-linecap:round;stroke-linejoin:round}
.back{margin-inline:-10px}
.back svg{stroke-width:2.3}
.cast,.pip{margin-inline:-1px}
.cast svg,.pip svg{width:26px;height:26px}
.play{margin-inline:-6px}
.play svg{width:22px;height:22px}
.skip,.captions,.settings{margin-inline:-3.5px}
.sound,.expand{margin-inline:-3px}
.settings{position:relative}
.settings select{position:absolute;inset:0;width:100%;opacity:0;margin:0}
button:focus-visible,select:focus-visible,input:focus-visible,.settings:has(:focus-visible){outline:2px solid #fff}
input{appearance:none;margin:0;height:20px;min-width:0;flex:1;background:transparent}
input::-webkit-slider-runnable-track{height:4px;background:linear-gradient(to right,white var(--played),#ffffffb8 var(--played),#ffffffb8 var(--loaded),#ffffff59 var(--loaded));border-radius:9px}
input::-webkit-slider-thumb{appearance:none;background:white;width:12px;height:12px;border-radius:50%;margin-top:-4px}
.seek::-webkit-slider-runnable-track{height:12px}
.seek::-webkit-slider-thumb{margin-top:0}
.volume{display:flex;align-items:center;gap:12px}
.volume input{flex:none;width:84px;--loaded:var(--played)}
.volume:not(:hover):not(:focus-within) input{position:absolute;width:1px;height:1px;opacity:0}
[hidden]{display:none}
.status{align-self:center;font-size:14px;background:#000a;border-radius:12px;padding:8px 14px}
.status:empty{display:none}
@media(max-width:680px){.top span,.cast,.volume input{display:none}.transport{gap:11px}.timeline{font-size:11px}.top strong{font-size:18px}.bottom{gap:10px}}
@media(max-width:420px){.skip,.pip,.captions,.top span{display:none}.hud{padding:12px}.transport{gap:9px}.grow{min-width:1px}.top{gap:10px}}
@media(prefers-reduced-motion:reduce){.hud{transition:none}}
@media(prefers-contrast:more){.hud{background:linear-gradient(#000,transparent 40%,transparent 50%,#000)}}
`);
  shadow.adoptedStyleSheets = [sheet];
  const element = (tag, name, text) => {
    const node = document.createElement(tag);
    if (name) node.className = name;
    if (text) node.textContent = text;
    return node;
  };
  const hud = element("div", "hud");
  const top = element("div", "top");
  const bottom = element("div", "bottom");
  const transport = element("div", "transport");
  const timeline = element("div", "timeline");
  const status = element("div", "status");
  status.setAttribute("role", "status");
  const scope = new AbortController();
  const listen = (target, event, callback) => target.addEventListener(event, callback, { signal: scope.signal });
  let fade;
  let notify;
  const announce = (message) => {
    status.textContent = message;
    clearTimeout(notify);
    notify = setTimeout(() => { status.textContent = ""; }, 2400);
  };
  const run = async (callback) => {
    try {
      await callback();
    } catch {
      announce(t("This action is unavailable", "Действие недоступно", "此操作不可用"));
    }
  };
  const paths = {
    back: "M15 4l-8 8 8 8",
    play: "M5 3L21 12 5 21Z",
    pause: "M5 3h5v18H5ZM14 3h5v18h-5Z",
    skip: "M13 4A9.5 9.5 0 1 0 20.2 8.5",
    sound: "M16 9q2.5 3 0 6M19.5 6q4 6 0 12",
    silent: "M16 10l5 5m0-5-5 5",
    expand: "M4 10V4h6M4 4l6 6m4 4 6 6m0-6v6h-6",
    collapse: "M4 4l6 6m-6 0h6V4m4 10 6 6m-6 0v-6h6",
    pip: "M19 10V5Q19 3 17 3H3Q1 3 1 5V14Q1 16 3 16H10M4 6l3 3M5 9h2V7",
    cast: "M7 16H4Q2 16 2 14V5Q2 3 4 3H20Q22 3 22 5V14Q22 16 20 16H17",
    captions: "M5 3h14q3 0 3 3v9q0 3-3 3h-8l-4 4v-4H5q-3 0-3-3V6q0-3 3-3ZM6 11h2m3 0h7M6 14h7m3 0h2",
    settings: "M10 2h4l.7 2.9 1.6.7 2.5-1.5 2.1 2.5-1.3 2.5.7 1.5L23 11v3l-3 .7-.7 1.5 1.4 2.5-2.5 2.3-2.5-1.5-1.5.6-.5 2.4h-3.4l-.6-2.6-1.5-.6-2.6 1.3-2.3-2.5 1.6-2.4-.7-1.6L1 13.5V10l3-.6.7-1.5-1.4-2.5L6 3.1l2.3 1.6 1.3-.5ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z"
  };
  const speaker = "M2 10Q2 8.5 3.5 8.5H7L11 4Q13 2.5 13 5V19Q13 21.5 11 20L7 15.5H3.5Q2 15.5 2 14Z";
  const fills = {
    sound: speaker, silent: speaker,
    skip: "M10 1Q10 0 11 0.5L16 3.5Q17 4 16 4.5L11 7.5Q10 8 10 7Z",
    pip: "M12 10h10q2 0 2 2v8q0 2-2 2H12q-2 0-2-2v-8q0-2 2-2Z",
    cast: "M12 13l6 7H6Z",
  };
  const label = (node, text) => {
    node.setAttribute("aria-label", text);
    node.title = text;
  };
  const icon = (button, name, title) => {
    if (button.dataset.icon === name) return;
    button.dataset.icon = name;
    label(button, title);
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const path = document.createElementNS(svg.namespaceURI, "path");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    path.setAttribute("d", paths[name]);
    if (name === "play" || name === "pause") path.setAttribute("fill", "currentColor");
    svg.append(path);
    if (fills[name]) {
      const fill = document.createElementNS(svg.namespaceURI, "path");
      fill.setAttribute("d", fills[name]);
      fill.setAttribute("fill", "currentColor");
      fill.setAttribute("stroke", "none");
      svg.append(fill);
    }
    button.replaceChildren(svg);
  };
  const makeButton = (name, title, action) => {
    const button = element("button", name);
    button.type = "button";
    icon(button, name, title);
    listen(button, "click", (event) => {
      if (!event.isTrusted) return;
      if (!event.detail) button.focus();
      else button.blur();
      run(action);
    });
    return button;
  };
  const originalFrame = { width: video.style.width, height: video.style.height, objectFit: video.style.objectFit };
  const restore = () => {
    clearTimeout(fade);
    clearTimeout(notify);
    scope.abort();
    host.remove();
    Object.assign(video.style, originalFrame);
    video.controls = true;
  };
  const show = () => {
    hud.classList.remove("idle");
    clearTimeout(fade);
    if (!video.paused && !video.ended) fade = setTimeout(() => hud.classList.add("idle"), 2400);
  };
  const attempt = (fn) => () => { show(); return fn(); };
  const toggle = attempt(() => video.paused ? video.play() : video.pause());
  const fullscreen = attempt(() => document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen());
  let audibleVolume = video.volume || 1;
  const mute = () => {
    if (!video.volume || video.muted) {
      if (!video.volume) video.volume = audibleVolume;
      video.muted = false;
    } else {
      video.muted = true;
    }
  };
  const seek = (next) => {
    if (Number.isFinite(video.duration)) video.currentTime = Math.max(0, Math.min(next, video.duration));
  };
  const jump = (seconds) => {
    const button = makeButton("skip", seconds < 0 ? t("Back 10 seconds", "Назад на 10 секунд", "后退 10 秒") : t("Forward 10 seconds", "Вперёд на 10 секунд", "前进 10 秒"), () => seek(video.currentTime + seconds));
    const svg = button.firstChild;
    if (seconds < 0) for (const path of svg.children) path.setAttribute("transform", "translate(24 0) scale(-1 1)");
    const ten = document.createElementNS(svg.namespaceURI, "text");
    ten.setAttribute("x", "12");
    ten.setAttribute("y", "16");
    ten.setAttribute("font-size", "10");
    ten.setAttribute("text-anchor", "middle");
    ten.setAttribute("fill", "currentColor");
    ten.setAttribute("stroke", "none");
    ten.textContent = "10";
    svg.append(ten);
    return button;
  };
  const slider = (name, title, step, set) => {
    const bar = element("input", name);
    bar.type = "range";
    bar.min = "0";
    bar.max = "1";
    bar.step = step;
    label(bar, title);
    listen(bar, "input", () => set(bar.valueAsNumber));
    return bar;
  };
  const clock = (s) => {
    if (!Number.isFinite(s)) return "–:––";
    const seconds = Math.max(0, Math.floor(s));
    const pad = (n) => String(n).padStart(2, "0");
    const hours = Math.floor(seconds / 3600);
    return (hours ? hours + ":" : "") + pad(Math.floor(seconds / 60) % 60) + ":" + pad(seconds % 60);
  };
  const elapsed = element("time");
  const duration = element("time");
  const progress = slider("seek", t("Seek", "Перемотка", "进度"), "0.1", seek);
  const back = jump(-10);
  const forward = jump(10);
  const play = makeButton("play", t("Play", "Воспроизвести", "播放"), toggle);
  const sound = makeButton("sound", t("Mute", "Выключить звук", "静音"), mute);
  const volume = slider("level", t("Volume", "Громкость", "音量"), "0.01", (level) => {
    video.volume = level;
    video.muted = level === 0;
  });
  const soundControls = element("div", "volume");
  soundControls.append(sound, volume);
  const rate = element("select");
  label(rate, t("Playback speed", "Скорость воспроизведения", "播放速度"));
  for (const speed of [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2]) rate.add(new Option(speed + "×", String(speed)));
  listen(rate, "change", () => { video.playbackRate = Number(rate.value); });
  const settings = element("div", "settings");
  const framing = element("select");
  const settingsLabel = t("Video settings", "Настройки видео", "视频设置");
  icon(settings, "settings", settingsLabel);
  label(framing, settingsLabel);
  framing.add(new Option(t("Show full frame", "Показать кадр целиком", "显示完整画面"), "fit"));
  framing.add(new Option(t("Fill window", "Заполнить окно", "填满窗口"), "fill"));
  framing.add(new Option(t("Restore system controls", "Вернуть системное управление", "恢复系统控件"), "native"));
  settings.append(framing);
  listen(framing, "change", () => {
    if (framing.value === "native") restore();
    else video.style.objectFit = framing.value === "fill" ? "cover" : "contain";
  });
  const captions = makeButton("captions", t("Captions", "Субтитры", "字幕"), () => {
    const tracks = [...video.textTracks].filter((track) => ["subtitles", "captions"].includes(track.kind));
    const next = tracks.findIndex((track) => track.mode === "showing") + 1;
    tracks.forEach((track, index) => { track.mode = index === next ? "showing" : "disabled"; });
    if (tracks[next]) announce(tracks[next].label || tracks[next].language);
  });
  const tracksChanged = () => {
    const tracks = [...video.textTracks].filter((track) => ["subtitles", "captions"].includes(track.kind));
    captions.disabled = !tracks.length;
    label(captions, tracks.length ? t("Captions", "Субтитры", "字幕") : t("No captions available", "Субтитры недоступны", "无字幕"));
    captions.setAttribute("aria-pressed", String(tracks.some((track) => track.mode === "showing")));
  };
  for (const name of ["addtrack", "removetrack", "change"]) listen(video.textTracks, name, tracksChanged);
  const expand = makeButton("expand", t("Full screen", "На весь экран", "全屏"), fullscreen);
  expand.hidden = !document.fullscreenEnabled;
  const previous = makeButton("back", t("Back", "Назад", "返回"), () => history.back());
  previous.disabled = history.length <= 1;
  top.append(previous);
  let file = doc.pathname.split("/").pop();
  try { file = decodeURIComponent(file); } catch {}
  const metadata = navigator.mediaSession?.metadata;
  top.append(element("strong", "", metadata?.title || file || document.title));
  if (metadata?.artist || doc.hostname) top.append(element("span", "", metadata?.artist || doc.hostname));
  top.append(element("div", "grow"));
  if (video.remote && !video.disableRemotePlayback) top.append(makeButton("cast", t("Cast", "Трансляция", "投放"), () => video.remote.prompt()));
  if (document.pictureInPictureEnabled && !video.disablePictureInPicture) top.append(makeButton("pip", t("Picture in Picture", "Картинка в картинке", "画中画"), () => document.pictureInPictureElement ? document.exitPictureInPicture() : video.requestPictureInPicture()));
  timeline.append(elapsed, progress, duration);
  transport.append(play, back, forward, soundControls, element("div", "grow"), rate, captions, settings, expand);
  bottom.append(timeline, transport);
  hud.append(top, status, bottom);
  shadow.append(hud);
  const updateTimeline = () => {
    const length = video.duration;
    const current = video.currentTime;
    const seekable = Number.isFinite(length) && length > 0;
    elapsed.textContent = clock(current);
    duration.textContent = clock(Math.ceil(length));
    progress.disabled = back.disabled = forward.disabled = !seekable;
    progress.max = String(seekable ? length : 1);
    progress.value = String(seekable ? current : 0);
    progress.setAttribute("aria-valuetext", elapsed.textContent);
    let buffered = 0;
    const ranges = video.buffered;
    for (let i = 0; i < ranges.length; i++) {
      if (ranges.start(i) <= current && ranges.end(i) >= current) buffered = ranges.end(i);
    }
    progress.style.setProperty("--played", (seekable ? current / length : 0) * 100 + "%");
    progress.style.setProperty("--loaded", (seekable ? Math.max(current, buffered) / length : 0) * 100 + "%");
  };
  const updateControls = () => {
    if (video.paused) icon(play, "play", t("Play", "Воспроизвести", "播放"));
    else icon(play, "pause", t("Pause", "Пауза", "暂停"));
    if (video.muted || !video.volume) icon(sound, "silent", t("Unmute", "Включить звук", "取消静音"));
    else icon(sound, "sound", t("Mute", "Выключить звук", "静音"));
    if (document.fullscreenElement) icon(expand, "collapse", t("Exit full screen", "Выйти из полного экрана", "退出全屏"));
    else icon(expand, "expand", t("Full screen", "На весь экран", "全屏"));
    rate.value = String(video.playbackRate);
    if (video.volume > 0) audibleVolume = video.volume;
    volume.value = String(video.muted ? 0 : video.volume);
    volume.style.setProperty("--played", volume.valueAsNumber * 100 + "%");
    show();
  };
  for (const name of ["timeupdate", "durationchange", "progress", "seeking", "loadedmetadata"]) listen(video, name, updateTimeline);
  for (const name of ["play", "pause", "volumechange", "ratechange", "ended"]) listen(video, name, updateControls);
  listen(document, "fullscreenchange", updateControls);
  listen(video, "error", restore);
  listen(document, "pointermove", show);
  listen(document, "touchstart", show);
  listen(video, "click", (e) => { if (e.isTrusted) run(toggle); });
  listen(video, "dblclick", (e) => { if (e.isTrusted && document.fullscreenEnabled) run(fullscreen); });
  listen(document, "keydown", (e) => {
    if (!e.isTrusted || e.isComposing || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || e.defaultPrevented || e.target === host) return;
    if (e.key === " ") run(toggle);
    else if (e.key === "ArrowLeft" || e.key === "ArrowRight") seek(video.currentTime + (e.key === "ArrowLeft" ? -5 : 5));
    else return;
    e.preventDefault();
    show();
  });
  tracksChanged();
  updateTimeline();
  updateControls();
  document.body.append(host);
  Object.assign(video.style, { width: "100%", height: "100%", objectFit: "contain" });
  video.controls = false;
  return true;
}
