"use strict";
const el = (id) => document.getElementById(id),
  native = window.Android || window.webkit?.messageHandlers?.freehands;
const android = !!window.Android;
const notify = (t) => (el("message").textContent = t);
const sendNative = (op, data = {}) => {
  const value = JSON.stringify({ op, ...data });
  if (android) Android.send(value);
  else native.postMessage(value);
};
let secret = "",
  link = "",
  view = "",
  busy = false,
  paired = false,
  proposal = "",
  serial = "",
  pc = "",
  seq = 0;
const callbacks = new Map();
function fill(value) {
  el("link").value = value;
  el("verify").textContent = native
    ? "La app comprobará la identidad TLS de la PC."
    : "Usa solo una red de confianza. Verifica la huella del certificado con el panel privado antes de aprobar.";
}
window.nativeResult = (id, status, body) => {
  if (id === -1) {
    fill(body);
    return;
  }
  if (id === -2) {
    if (status === 200) {
      paired = true;
      poll();
    }
    return;
  }
  const f = callbacks.get(id);
  if (f) {
    callbacks.delete(id);
    f([status, body]);
  }
};
function token(n) {
  return Array.from(crypto.getRandomValues(new Uint8Array(n)), (v) =>
    v.toString(16).padStart(2, "0"),
  ).join("");
}
async function api(op, data = {}) {
  const body = JSON.stringify({ op, ...data });
  let status, reply;
  if (native) {
    const id = ++seq;
    [status, reply] = await new Promise((resolve) => {
      callbacks.set(id, resolve);
      sendNative("call", { id, body, link: op === "pair" ? link : "" });
      setTimeout(() => {
        if (callbacks.delete(id)) resolve([0, "La PC no respondió."]);
      }, 30000);
    });
  } else {
    const c = new AbortController(),
      timer = setTimeout(() => c.abort(), 27000);
    try {
      const r = await fetch("/api", {
        method: "POST",
        headers: {
          Authorization: "Bearer " + secret,
          "Content-Type": "application/json",
        },
        body,
        signal: c.signal,
      });
      status = r.status;
      reply = await r.text();
    } finally {
      clearTimeout(timer);
    }
  }
  if (status !== 200) {
    const err = Error(reply || "Sin conexión");
    err.status = status;
    throw err;
  }
  return JSON.parse(reply);
}
function show(id) {
  for (const name of ["setup", "connected", "waiting"])
    el(name).hidden = name !== id;
  el("forget").hidden = id !== "connected";
  el("reset").hidden = id === "setup" && !paired;
  view = id;
}
function clearProposal() {
  proposal = "";
  el("proposal").hidden = true;
}
function render(s) {
  if (s.waiting) {
    show("waiting");
    el("status").textContent = "Por aprobar";
    return;
  }
  const key = JSON.stringify(s);
  if (key === serial && view === "connected") return;
  if (serial) clearProposal();
  serial = key;
  show("connected");
  pc = s.name;
  el("name").textContent = pc;
  el("status").textContent = s.paused ? "Pausado" : "● Conectado";
  el("warning").hidden = !s.demo && !s.paused;
  el("warning").textContent = s.paused
    ? "Activa el agente en tu PC para continuar."
    : "Simulación. La PC no ejecutará las acciones.";
  const volume = !!s.media?.volume,
    playback = !!s.media?.playback;
  const hasMedia = volume || playback;
  el("media").hidden = !hasMedia;
  el("volume").hidden = !volume;
  el("transport").hidden = !playback;
  el("volume").disabled = el("transport").disabled = s.paused;
  el("folders-panel").hidden = !s.folders.length && hasMedia;
  el("question").placeholder = volume
    ? "Pon el volumen al 40 %"
    : playback
      ? "Pausa la música"
      : "Abre Descargas";
  if (s.paused) clearProposal();
  el("choices").replaceChildren(
    ...s.folders.map(([folder, name]) => {
      const b = document.createElement("button");
      b.className = "shortcut";
      b.textContent = name;
      b.disabled = s.paused;
      b.onclick = () => action("open", { folder, request: token(16) });
      return b;
    }),
  );
  if (!s.folders.length)
    el("choices").textContent =
      "Activa una carpeta para este teléfono desde el panel de la PC.";
  el("model").textContent =
    s.model ||
    (hasMedia
      ? "Las órdenes multimedia básicas funcionan sin modelo."
      : "Sin modelo. Puedes usar los accesos directos.");
  el("ask").disabled =
    s.paused || (!hasMedia && (!s.model || !s.folders.length));
}
async function poll() {
  if (!paired || busy) return;
  try {
    const result = await api("status");
    if (!busy && paired) {
      if (view === "setup") notify("");
      render(result);
    }
  } catch (e) {
    if (busy) return;
    serial = "";
    clearProposal();
    show("setup");
    el("status").textContent = "Sin conexión";
    if (e.status === 403) {
      paired = false;
      el("link").value = "";
      notify("Acceso vencido o revocado. Genera un nuevo QR.");
    } else
      notify("No hay respuesta. Se intentará reconectar sin repetir la orden.");
  }
}
function reset() {
  if (native) sendNative("clear");
  else localStorage.removeItem("device");
  paired = false;
  serial = "";
  secret = "";
  link = "";
  el("link").value = "";
  clearProposal();
  show("setup");
  el("status").textContent = "Sin vincular";
  notify("");
}
async function action(op, data = {}) {
  if (busy) return;
  busy = true;
  el("media-notice").hidden = true;
  const feedback = (message) => {
    if (op === "media") {
      el("media-notice").textContent = message;
      el("media-notice").hidden = false;
    } else notify(message);
  };
  notify(op === "ask" ? "Interpretando en tu PC…" : "");
  clearProposal();
  try {
    const r = await api(op, data);
    notify("");
    if (op === "pair") {
      paired = true;
      if (!native) localStorage.setItem("device", secret);
      el("number").textContent = r.code;
      show("waiting");
      el("status").textContent = "Por aprobar";
    }
    if (op === "forget") reset();
    if (r.status === "simulated" || r.status === "dispatched")
      feedback(
        (r.status === "simulated"
          ? "Simulación correcta · "
          : "Solicitud enviada · ") + r.name,
      );
    if (r.status === "confirm") {
      proposal = r.proposal;
      el("proposal").hidden = false;
      el("proposal").scrollIntoView({ block: "nearest" });
      const verb = r.kind === "media" ? r.name : "Abrir " + r.name;
      el("target").textContent = "¿" + verb + " en " + pc + "?";
      el("confirm").textContent =
        r.kind === "media" ? "Confirmar acción" : "Confirmar apertura";
      setTimeout(() => {
        if (proposal === r.proposal) {
          clearProposal();
          notify("Propuesta vencida.");
        }
      }, 30000);
    }
    if (r.status === "unsupported") notify("Esa acción no está disponible.");
    if (r.status === "clarify")
      notify(
        "Elige una acción con los botones o escribe una orden más precisa.",
      );
  } catch (e) {
    feedback(e.message || "Resultado desconocido. Revisa la PC.");
  } finally {
    busy = false;
  }
}
function media(command) {
  action("media", { command, request: token(16) });
}
for (const button of document.querySelectorAll("[data-command]")) {
  button.onclick = () => media({ action: button.dataset.command });
}
el("level").oninput = () =>
  (el("set-volume").textContent = "Fijar al " + el("level").value + " %");
el("set-volume").onclick = () =>
  media({ action: "set_volume", percent: Number(el("level").value) });
el("pair").onclick = () => {
  link = el("link").value.trim();
  const m =
    /^https:\/\/(\d{1,3}(?:\.\d{1,3}){3}):47371\/#([a-f0-9]{64})\.([a-f0-9]{64})$/.exec(
      link,
    );
  if (!m || (!native && new URL(link).origin !== location.origin)) {
    notify("Usa el enlace completo del QR de esta PC.");
    return;
  }
  if (!native) secret = token(32);
  action("pair", { key: m[3], name: el("alias").value.trim() });
};
el("chat").onsubmit = (e) => {
  e.preventDefault();
  action("ask", { text: el("question").value });
};
el("cancel").onclick = () => action("cancel");
el("confirm").onclick = () =>
  action("confirm", { proposal, request: token(16) });
el("forget").onclick = () => action("forget");
el("reset").onclick = () => {
  if (!busy) reset();
};
if (native) {
  el("scan").hidden = false;
  el("scan").onclick = () => sendNative("scan");
  sendNative("init");
} else {
  if (location.hash) {
    fill(location.href);
    history.replaceState(null, "", "/");
  } else {
    secret = localStorage.getItem("device");
    paired = !!secret;
    poll();
  }
}
setInterval(poll, 3000);
