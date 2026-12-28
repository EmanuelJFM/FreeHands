"use strict";
const el = (id) => document.getElementById(id);
const secret = location.hash.slice(1) || sessionStorage.getItem("panel");
history.replaceState(null, "", "/");
if (secret) sessionStorage.setItem("panel", secret);
let state = {},
  last = "",
  end = 0,
  busy = false;
const msg = (s) => (el("message").textContent = s);
function node(tag, text, style) {
  const n = document.createElement(tag);
  n.textContent = text;
  if (style) n.className = style;
  return n;
}
function button(text, fn, style = "ghost") {
  const n = node("button", text, style);
  n.onclick = fn;
  return n;
}
async function api(op, data = {}) {
  const r = await fetch("/api", {
    method: "POST",
    headers: {
      Authorization: "Bearer " + secret,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ op, ...data }),
  });
  if (!r.ok) throw Error(await r.text());
  return r.json();
}
async function action(op, data = {}, callback) {
  if (busy) return;
  busy = true;
  msg(
    ["models", "configure"].includes(op) ? "Consultando el modelo local…" : "",
  );
  try {
    const result = await api(op, data);
    msg("");
    if (callback) callback(result);
    await refresh();
  } catch (e) {
    last = "";
    await refresh();
    msg(e.message);
  } finally {
    busy = false;
  }
}
function render(s) {
  state = s;
  el("name").textContent = s.name;
  el("status").textContent =
    (s.demo ? "SIMULACIÓN · " : "") +
    (s.paused
      ? "En pausa"
      : s.active
        ? "● Activo en la red local"
        : "Sesión no verificable. Desbloquea el equipo.");
  el("pause").disabled = false;
  el("pause").textContent = s.paused ? "Activar" : "Pausar";
  el("address").textContent = s.url;
  el("pin").textContent = s.pin;
  el("pending").hidden = !s.pending;
  if (s.pending) {
    end = 0;
    el("qr").hidden = true;
    el("phone").textContent = s.pending.name;
    el("match").textContent = s.pending.code;
  }
  el("current").textContent = s.provider.model
    ? s.provider.engine + " · " + s.provider.model
    : "Sin configurar. Los botones funcionan sin IA.";
  el("devices").replaceChildren(
    ...s.devices.map((d) => {
      const box = node("div", "", "item");
      box.append(
        node("h3", d.name),
        node("p", (d.online ? "Conectado" : "Sin conexión") + " · " + d.id),
      );
      box.append(node("h3", "Multimedia"));
      for (const [permission, title] of [
        ["volume", "Volumen y silencio"],
        ["playback", "Reproducción y pistas"],
      ]) {
        const row = node("label", "", "check");
        const check = node("input", "");
        check.type = "checkbox";
        check.dataset.permission = permission;
        check.checked = d.media[permission];
        check.onchange = () => {
          if (busy) {
            check.checked = !check.checked;
            return;
          }
          check.disabled = true;
          action("media_grant", { id: d.id, permission, value: check.checked });
        };
        row.append(check, document.createTextNode(title));
        box.append(row);
      }
      box.append(node("h3", "Carpetas"));
      if (!s.folders.length)
        box.append(node("p", "Agrega una carpeta para habilitarla aquí."));
      for (const f of s.folders) {
        const l = node("label", "", "check"),
          c = node("input", "");
        c.type = "checkbox";
        c.dataset.permission = "folder";
        c.checked = d.grants.includes(f.id);
        c.onchange = () => {
          if (busy) {
            c.checked = !c.checked;
            return;
          }
          action("grant", { id: d.id, folder: f.id, value: c.checked });
        };
        l.append(c, document.createTextNode(f.name));
        box.append(l);
      }
      box.append(
        button("Revocar", () => action("revoke", { id: d.id }), "red"),
      );
      return box;
    }),
  );
  el("folders").replaceChildren(
    ...s.folders.map((f) => {
      const box = node("div", "", "item");
      box.append(
        node("h3", f.name),
        node("p", f.path),
        button("Probar", () =>
          action("open", { folder: f.id }, () =>
            msg(s.demo ? "Apertura simulada" : "Solicitud enviada al sistema"),
          ),
        ),
        button("Quitar", () => action("remove", { id: f.id }), "red"),
      );
      return box;
    }),
  );
  el("history").replaceChildren(
    ...s.history.map((v) =>
      node(
        "p",
        new Date(v.at * 1000).toLocaleTimeString() +
          " · " +
          v.device +
          " · " +
          (v.action === "media"
            ? (v.status === "simulated" ? "Simulación · " : "") + v.detail
            : v.status === "simulated"
              ? "Apertura simulada"
              : "Apertura solicitada"),
      ),
    ),
  );
  if (!s.history.length) el("history").textContent = "Todavía no hay acciones.";
}
async function refresh() {
  try {
    const s = await api("status");
    const serial = JSON.stringify(s);
    if (serial !== last) {
      render(s);
      last = serial;
    }
  } catch {
    msg("No se pudo acceder al agente. Usa el enlace privado de la terminal.");
  }
}
el("pause").onclick = () => action("pause", { value: !state.paused });
el("rename").onclick = () => {
  const name = prompt("Nombre del equipo", state.name);
  if (name) action("rename", { name });
};
el("invite").onclick = () =>
  action("invite", {}, (r) => {
    end = Date.now() + 60000;
    el("code").src =
      "data:image/svg+xml;charset=utf-8," + encodeURIComponent(r.svg);
    el("link").value = r.link;
    el("qr").hidden = false;
  });
el("approve").onclick = () => action("approve", { id: state.pending.id });
el("reject").onclick = () => action("reject");
el("suggest").onclick = () => {
  el("alias").value = "Descargas";
  el("path").value = state.suggested || "";
};
el("add").onsubmit = (e) => {
  e.preventDefault();
  action("add", { name: el("alias").value, path: el("path").value }, () =>
    el("add").reset(),
  );
};
el("engine").onchange = () => (el("options").hidden = true);
el("models").onclick = () =>
  action("models", { engine: el("engine").value }, (r) => {
    el("model").replaceChildren(...r.models.map((m) => new Option(m, m)));
    el("options").hidden = !r.models.length;
    if (!r.models.length) msg("No se encontraron modelos instalados.");
  });
el("save").onclick = () =>
  action(
    "configure",
    { engine: el("engine").value, model: el("model").value },
    () => msg("Modelo verificado y guardado."),
  );
el("clear").onclick = () => action("clear");
setInterval(() => {
  if (end) {
    const left = Math.ceil((end - Date.now()) / 1000);
    el("expiry").textContent = "Caduca en " + left + " s";
    if (left <= 0) el("qr").hidden = true;
  }
}, 500);
refresh();
setInterval(() => {
  if (!busy) refresh();
}, 2000);
