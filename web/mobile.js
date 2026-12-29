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
// Android routes by certificate fingerprint. A late response belongs to its
// original generation, even if the user switches back to the same device.
let active = "",
  generation = 0,
  directory = [],
  boardState = null,
  polling = false;
function selected() {
  return directory.find((item) => item.id === active);
}
function node(tag, text, cls) {
  const x = document.createElement(tag);
  x.textContent = text;
  if (cls) x.className = cls;
  return x;
}
function listDevices() {
  const list = el("devices-list");
  list.replaceChildren(new Option("Añadir dispositivo", ""));
  for (const item of directory) {
    list.add(
      new Option(
        (item.kind === "esp32" ? "ESP32" : "PC") +
          " · " +
          (item.name.startsWith("ESP32 · ")
            ? item.name.slice(8)
            : item.id.slice(0, 4) + " · " + item.name),
        item.id,
      ),
    );
  }
  list.value = active;
  el("switcher").hidden = !directory.length;
}
function choose(id) {
  generation++;
  active = id;
  paired = !!id;
  polling = busy = false;
  serial = "";
  boardState = null;
  clearProposal();
  for (const field of [
    "question",
    "link",
    "new-name",
    "password",
    "ssid",
    "ip",
    "invitation",
  ])
    el(field).value = "";
  el("invitation").hidden = true;
  el("manage")
    .querySelectorAll("details")
    .forEach((x) => (x.open = false));
  el("objects-list").replaceChildren();
  el("members").replaceChildren();
  el("lan").textContent = "";
  notify("");
  listDevices();
  if (paired) {
    show("offline");
    el("missing-name").textContent = selected().name;
    el("relocate").hidden = selected().kind !== "esp32";
    el("status").textContent = "Conectando…";
    poll();
  } else {
    show("setup");
    el("status").textContent = "Sin vincular";
  }
}
function renderObjects(s) {
  if (
    selected()?.kind !== "esp32" ||
    s.device_id !== selected().uid ||
    s.protocol !== 1
  )
    throw Error("Identidad inesperada");
  boardState = s;
  show("objects");
  el("status").textContent = "● Conectado";
  el("board-name").textContent = s.name;
  el("board-info").textContent =
    (s.owner ? "Propietario" : "Invitado") +
    " · " +
    selected().ip +
    " · " +
    new Date().toLocaleTimeString();
  el("manage").hidden = !s.owner;
  el("lan").textContent = s.lan
    ? "IP local de la placa · " + s.lan
    : "Aún sin IP de red local";
  el("use-lan").hidden = !s.lan || s.lan === selected().ip;
  if (!el("use-lan").hidden) el("ip").value = s.lan;
  const display = JSON.stringify([s.device_id, s.name, s.objects, s.members]);
  if (serial === display) return;
  serial = display;
  const container = el("objects-list");
  container.replaceChildren();
  if (!s.objects.length)
    container.append(node("p", "El propietario aún no ha concedido permisos."));
  for (const o of s.objects) {
    const section = node("section", "", o.kind === "switch" ? "output" : "");
    section.append(
      node(
        "small",
        o.kind === "switch" ? "SALIDA DIGITAL" : "ENTRADA · LECTURA",
      ),
      node("h2", o.name),
      node(
        "div",
        o.kind === "switch"
          ? o.value
            ? "Encendida"
            : "Apagada"
          : o.value
            ? "Activa"
            : "Inactiva",
        "state",
      ),
    );
    if (o.write && o.kind === "switch") {
      const row = node("div", "", "row");
      for (const on of [true, false]) {
        const b = node("button", on ? "Encender" : "Apagar");
        b.setAttribute("aria-pressed", String(o.value === on));
        b.onclick = () =>
          objectCommand("set_state", {
            object_id: o.id,
            value: on,
            nonce: boardState.nonce,
            request: token(16),
          });
        row.append(b);
      }
      section.append(row);
    }
    container.append(section);
  }
  const members = el("members");
  members.replaceChildren();
  for (const m of s.members || []) {
    const row = node("div", "", "item");
    const permission = node("select", "");
    ["Sin acceso a luz", "Solo lectura de luz", "Control de luz"].forEach(
      (label, i) => permission.add(new Option(label, i)),
    );
    permission.value = m.light;
    const input = node("input", "");
    input.type = "checkbox";
    input.checked = m.sensor;
    const label = node("label", "Leer entrada digital", "check");
    label.prepend(input);
    const save = node("button", "Guardar permisos");
    save.onclick = () =>
      objectCommand("grant", {
        member: m.id,
        light: Number(permission.value),
        sensor: input.checked,
      });
    const revoke = node("button", "Revocar", "red");
    revoke.onclick = () => objectCommand("revoke", { member: m.id });
    row.append(
      node("strong", m.name + " · " + m.id.slice(0, 6)),
      permission,
      label,
      save,
      revoke,
    );
    members.append(row);
  }
}
async function objectCommand(op, args = {}) {
  if (busy || !boardState || view !== "objects") return;
  const turn = generation;
  busy = true;
  notify("");
  try {
    const r = await api(op, { device_id: boardState.device_id, ...args });
    if (generation !== turn) return;
    if (op === "invite") {
      const invitation = el("invitation");
      invitation.value =
        "https://" + selected().ip + ":47371/#esp32." + active + "." + r.key;
      invitation.hidden = false;
      invitation.select();
      const old = invitation.value;
      setTimeout(() => {
        if (invitation.value === old) {
          invitation.hidden = true;
          invitation.value = "";
        }
      }, 60000);
    } else if (op === "set_state") {
      if (
        r.device_id !== boardState.device_id ||
        r.object_id !== args.object_id ||
        r.value !== args.value
      )
        throw Error("Respuesta inesperada");
      notify("");
    } else
      notify(
        op === "wifi"
          ? "Espera la dirección IP de la placa."
          : "Cambios guardados.",
      );
  } catch (e) {
    if (generation === turn) notify(e.message || "Acción sin confirmar.");
  } finally {
    if (generation === turn) {
      busy = false;
      poll();
    }
  }
}
el("devices-list").onchange = (e) => choose(e.target.value);
el("add-device").onclick = () => choose("");
el("retry").onclick = () => poll();
el("rename-form").onsubmit = (e) => {
  e.preventDefault();
  objectCommand("rename", {
    object_id: el("object").value,
    name: el("new-name").value.trim(),
  });
};
el("network").onsubmit = (e) => {
  e.preventDefault();
  objectCommand("wifi", {
    ssid: el("ssid").value,
    password: el("password").value,
  });
  el("password").value = "";
};
el("invite-phone").onclick = () => objectCommand("invite");
el("relocate").onsubmit = (e) => {
  e.preventDefault();
  poll(el("ip").value.trim());
};
el("use-lan").onclick = () => poll(boardState.lan);

function fill(value) {
  el("link").value = value;
  el("verify").textContent = native
    ? "La app comprobará la identidad TLS del dispositivo."
    : "Usa solo una red de confianza. Verifica la huella del certificado con el panel privado antes de aprobar.";
}
window.nativeResult = (id, status, body) => {
  if (id === -1) {
    if (view === "setup" || !view) fill(body);
    return;
  }
  if (id === -2) {
    if (android && status === 200) {
      const db = JSON.parse(body);
      directory = db.items;
      choose(directory.some((x) => x.id === db.active) ? db.active : "");
      return;
    }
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
async function api(op, data = {}, ip = "") {
  const body = JSON.stringify({ op, ...data });
  let status, reply;
  if (native) {
    const id = ++seq;
    [status, reply] = await new Promise((resolve) => {
      callbacks.set(id, resolve);
      sendNative("call", {
        id,
        body,
        device: active,
        ip,
        link: op === "pair" ? link : "",
      });
      setTimeout(() => {
        if (callbacks.delete(id)) resolve([0, "El dispositivo no respondió."]);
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
  for (const name of ["setup", "connected", "waiting", "objects", "offline"])
    el(name).hidden = name !== id;
  el("forget").hidden =
    id !== "connected" && !(id === "objects" && !boardState?.owner);
  el("reset").hidden =
    (id === "setup" && !paired) || (id === "objects" && boardState?.owner);
  if (id !== "offline") el("reset").textContent = "Olvidar en este teléfono";
  view = id;
}
function clearProposal() {
  proposal = "";
  el("proposal").hidden = true;
}
function render(s) {
  if (android && selected() && s.name && selected().name !== s.name) {
    selected().name = s.name;
    listDevices();
  }
  if (s.device_type === "esp32") {
    renderObjects(s);
    return;
  }
  if (selected()?.kind === "esp32" || (s.device_type && s.device_type !== "pc"))
    throw Error("Tipo inesperado");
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
async function poll(ip = "") {
  if (!paired || busy || polling) return;
  const turn = generation;
  polling = true;
  try {
    const result = await api("status", {}, ip);
    if (turn === generation && !busy && paired) {
      if (ip && selected()) selected().ip = ip;
      if (view === "setup" || view === "offline") notify("");
      render(result);
    }
  } catch (e) {
    if (busy || generation !== turn) return;
    serial = "";
    clearProposal();
    show(android ? "offline" : "setup");
    if (android) {
      el("relocate").hidden = selected()?.kind !== "esp32";
      el("missing-name").textContent = selected()?.name || "Dispositivo";
    }
    el("status").textContent = "Sin conexión";
    if (e.status === 403) {
      paired = false;
      el("link").value = "";
      notify("Acceso vencido o revocado. Genera un nuevo QR.");
    } else
      notify("No hay respuesta. Se intentará reconectar sin repetir la orden.");
  } finally {
    if (turn === generation) polling = false;
  }
}
function reset() {
  if (android) {
    if (active) sendNative("clear", { device: active });
    choose("");
    return;
  }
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
  const turn = generation;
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
    if (turn !== generation) return;
    notify("");
    if (op === "pair") {
      paired = true;
      if (android) {
        active = link
          .split("#")[1]
          .replace(/^esp32[.]/, "")
          .slice(0, 64);
        directory.push({
          id: active,
          name: r.name || "PC",
          uid: r.device_id,
          kind: r.device_type || "pc",
          ip: new URL(link).hostname,
        });
        listDevices();
        el("link").value = link = "";
        if (r.device_type === "esp32") {
          busy = false;
          poll();
          return;
        }
      }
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
    if (turn === generation)
      feedback(e.message || "Resultado desconocido. Revisa el dispositivo.");
  } finally {
    if (turn === generation) busy = false;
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
    /^https:\/\/(\d{1,3}(?:\.\d{1,3}){3}):47371\/#(?:esp32[.])?([a-f0-9]{64})\.([a-f0-9]{64})$/.exec(
      link,
    );
  if (
    !m ||
    (!android && link.includes("#esp32.")) ||
    (!native && new URL(link).origin !== location.origin)
  ) {
    notify("Usa el enlace completo de tu dispositivo.");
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
  if (busy) return;
  if (
    android &&
    selected()?.kind === "esp32" &&
    el("reset").textContent !== "Confirmar olvido"
  ) {
    el("reset").textContent = "Confirmar olvido";
    notify(
      "Si eres el propietario, perderás el acceso y tendrás que restablecer la placa físicamente.",
    );
    return;
  }
  reset();
};
if (android) {
  el("welcome").textContent = "Vincula un dispositivo";
  el("instructions").textContent =
    "Escanea el QR de tu PC o de tu ESP32. Para el primer vínculo de la placa, conéctate a su red FreeHands y pulsa configuración durante dos segundos.";
}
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
