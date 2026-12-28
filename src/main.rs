mod ai;
mod media;
mod platform;
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse},
    routing::{get, post},
};
use axum_server::tls_rustls::RustlsConfig;
use same_file::Handle;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::Write,
    net::{Ipv4Addr, UdpSocket},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Semaphore};

type Api = Result<Json<Value>, (StatusCode, &'static str)>;
type Shared = Arc<Mutex<Agent>>;
const DENIED: (StatusCode, &str) = (StatusCode::FORBIDDEN, "Acceso no autorizado");
const INVALID: (StatusCode, &str) = (StatusCode::BAD_REQUEST, "Solicitud inválida o vencida");
const PAUSED: (StatusCode, &str) = (StatusCode::LOCKED, "Agente en pausa o sesión bloqueada");
const IOERR: (StatusCode, &str) = (
    StatusCode::INTERNAL_SERVER_ERROR,
    "No se pudo guardar la configuración",
);
const AIERR: (StatusCode, &str) = (
    StatusCode::SERVICE_UNAVAILABLE,
    "IA local no disponible o incompatible. Usa los accesos directos.",
);
fn token() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}
fn digest(data: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(data))
}
fn auth(h: &HeaderMap) -> &str {
    h.get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("")
}
fn ok() -> Api {
    Ok(Json(json!({"ok":true})))
}
fn label(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 42 && !name.chars().any(char::is_control)
}
fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    f.write_all(&serde_json::to_vec(value)?)?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
#[derive(Clone, Serialize, Deserialize)]
struct Device {
    id: String,
    name: String,
    hash: String,
    grants: HashSet<String>,
    #[serde(default)]
    media: media::Permissions,
}
#[derive(Clone, Serialize, Deserialize)]
struct Folder {
    id: String,
    name: String,
    path: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Config {
    devices: Vec<Device>,
    folders: Vec<Folder>,
    provider: ai::Provider,
    name: String,
}
struct Pending {
    device: Device,
    code: String,
    expires: Instant,
}
#[derive(Clone, PartialEq, Eq)]
enum Action {
    Folder(String),
    Media(media::Command),
}
struct Proposal {
    id: String,
    action: Action,
    expires: Instant,
}
struct Agent {
    admin: String,
    file: PathBuf,
    cfg: Config,
    cert: String,
    url: String,
    paused: bool,
    demo: bool,
    invite: Option<(String, Instant)>,
    pending: Option<Pending>,
    handles: HashMap<String, Handle>,
    proposals: HashMap<String, Proposal>,
    seen: VecDeque<(String, String, Action, Value)>,
    history: VecDeque<Value>,
    gate: Arc<Semaphore>,
    epoch: u64,
    online: HashMap<String, Instant>,
    last_open: HashMap<String, Instant>,
    media_gate: Arc<Semaphore>,
    last_media: Option<Instant>,
}
impl Agent {
    fn commit(&mut self, cfg: Config) -> Api {
        save(&self.file, &cfg).map_err(|_| IOERR)?;
        self.cfg = cfg;
        self.invalidate();
        ok()
    }
    fn invalidate(&mut self) {
        self.epoch += 1;
        self.proposals.clear();
    }
    fn expire(&mut self) {
        let now = Instant::now();
        if self.invite.as_ref().is_some_and(|(_, t)| *t <= now) {
            self.invite = None
        }
        if self.pending.as_ref().is_some_and(|p| p.expires <= now) {
            self.pending = None
        }
        self.proposals.retain(|_, p| p.expires > now);
    }
    fn active(&self) -> bool {
        !self.paused && (self.demo || platform::unlocked())
    }
    fn device(&self, hash: &str) -> Option<Device> {
        self.cfg.devices.iter().find(|d| d.hash == hash).cloned()
    }
    fn choices(&self, d: &Device) -> Vec<(String, String)> {
        self.cfg
            .folders
            .iter()
            .filter(|f| d.grants.contains(&f.id))
            .map(|f| (f.id.clone(), f.name.clone()))
            .collect()
    }
    fn replay(
        &self,
        d: &Device,
        action: &Action,
        request: &str,
    ) -> Result<Option<Value>, (StatusCode, &'static str)> {
        if request.len() != 32 || !request.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(INVALID);
        }
        if let Some((_, _, original, r)) = self
            .seen
            .iter()
            .find(|(owner, id, _, _)| owner == &d.id && id == request)
        {
            if original != action {
                return Err(INVALID);
            }
            return Ok(Some(r.clone()));
        }
        Ok(None)
    }
    fn record(&mut self, d: &Device, request: &str, action: Action, name: &str) -> Api {
        let kind = match &action {
            Action::Folder(_) => "open_folder",
            Action::Media(_) => "media",
        };
        let result =
            json!({"status":if self.demo{"simulated"}else{"dispatched"},"name":name,"kind":kind});
        self.seen
            .push_back((d.id.clone(), request.into(), action, result.clone()));
        if self.seen.len() > 512 {
            self.seen.pop_front();
        }
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.history.push_front(json!({"at":at,"device":d.id,"action":kind,"detail":if kind=="media"{name}else{""},"status":result["status"]}));
        self.history.truncate(50);
        Ok(Json(result))
    }
    fn propose_media(&mut self, d: &Device, cmd: media::Command) -> Api {
        if !d.media.allowed(cmd) {
            return Err(DENIED);
        }
        if !cmd.valid() {
            return Err(INVALID);
        }
        let id = token();
        self.proposals.insert(
            d.id.clone(),
            Proposal {
                id: id.clone(),
                action: Action::Media(cmd),
                expires: Instant::now() + Duration::from_secs(30),
            },
        );
        Ok(Json(
            json!({"status":"confirm","kind":"media","name":cmd.label(),"proposal":id}),
        ))
    }
    fn execute(&mut self, d: &Device, folder: &str, request: &str) -> Api {
        let f = self
            .cfg
            .folders
            .iter()
            .find(|f| f.id == folder && d.grants.contains(folder))
            .ok_or(DENIED)?;
        if !self.active() {
            return Err(PAUSED);
        }
        let action = Action::Folder(folder.into());
        if let Some(result) = self.replay(d, &action, request)? {
            return Ok(Json(result));
        }
        let handle = Handle::from_path(&f.path).map_err(|_| DENIED)?;
        if self.handles.get(folder) != Some(&handle)
            || platform::directory(&f.path).ok().as_ref() != Some(&f.path)
        {
            return Err(DENIED);
        }
        if !self.demo
            && self
                .last_open
                .get(&d.id)
                .is_some_and(|t| t.elapsed() < Duration::from_millis(650))
        {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                "Espera un momento antes de abrir otra carpeta",
            ));
        }
        if !self.demo {
            self.last_open.insert(d.id.clone(), Instant::now());
            platform::launch(&f.path).map_err(|_| {
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "No se pudo iniciar el explorador",
                )
            })?;
        }
        let name = f.name.clone();
        self.record(d, request, action, &name)
    }
}

// Serialize media commands without keeping the administrative lock while the OS responds.
// Nothing is queued for later playback. A concurrent request is rejected immediately.
async fn execute_media(
    state: &Shared,
    mut a: tokio::sync::MutexGuard<'_, Agent>,
    d: &Device,
    cmd: media::Command,
    request: &str,
) -> Api {
    if !d.media.allowed(cmd) {
        return Err(DENIED);
    }
    if !cmd.valid() {
        return Err(INVALID);
    }
    if !a.active() {
        return Err(PAUSED);
    }
    let action = Action::Media(cmd);
    if let Some(result) = a.replay(d, &action, request)? {
        return Ok(Json(result));
    }
    let label = cmd.label();
    if a.demo {
        return a.record(d, request, action, &label);
    }
    let busy = (
        StatusCode::TOO_MANY_REQUESTS,
        "Espera a que termine la acción multimedia",
    );
    if a.last_media
        .is_some_and(|last| last.elapsed() < Duration::from_millis(180))
    {
        return Err(busy);
    }
    let _guard = a.media_gate.clone().try_acquire_owned().map_err(|_| busy)?;
    a.last_media = Some(Instant::now());
    drop(a);
    media::apply(cmd)
        .await
        .map_err(|msg| (StatusCode::SERVICE_UNAVAILABLE, msg))?;
    state.lock().await.record(d, request, action, &label)
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Admin {
    Status,
    Invite,
    Approve {
        id: String,
    },
    Reject,
    Revoke {
        id: String,
    },
    MediaGrant {
        id: String,
        permission: media::Permission,
        value: bool,
    },
    Grant {
        id: String,
        folder: String,
        value: bool,
    },
    Add {
        name: String,
        path: String,
    },
    Remove {
        id: String,
    },
    Pause {
        value: bool,
    },
    Rename {
        name: String,
    },
    Models {
        engine: String,
    },
    Configure {
        engine: String,
        model: String,
    },
    Clear,
    Open {
        folder: String,
    },
}
async fn admin(State(state): State<Shared>, h: HeaderMap, Json(op): Json<Admin>) -> Api {
    let mut a = state.lock().await;
    if auth(&h) != a.admin {
        return Err(DENIED);
    }
    a.expire();
    let mut cfg = a.cfg.clone();
    match op {
        Admin::Status => {
            let devices:Vec<_>=cfg.devices.iter().map(|d|json!({"id":d.id,"name":d.name,"grants":d.grants,"media":d.media,"online":a.online.get(&d.id).is_some_and(|t|t.elapsed().as_secs()<14)})).collect();
            let pending = a
                .pending
                .as_ref()
                .map(|p| json!({"id":p.device.id,"name":p.device.name,"code":p.code}));
            return Ok(Json(
                json!({"name":cfg.name,"devices":devices,"pending":pending,"paused":a.paused,"demo":a.demo,"active":a.active(),"folders":cfg.folders,"provider":cfg.provider,"history":a.history,"url":a.url,"pin":a.cert,"suggested":dirs::download_dir()}),
            ));
        }
        Admin::Invite => {
            if cfg.devices.len() >= 12 {
                return Err(INVALID);
            }
            let key = token();
            let link = format!("{}/#{}.{}", a.url, a.cert, key);
            let svg = qrcode::QrCode::new(&link)
                .map_err(|_| INVALID)?
                .render::<qrcode::render::svg::Color>()
                .build();
            a.pending = None;
            a.invite = Some((key, Instant::now() + Duration::from_secs(60)));
            return Ok(Json(json!({"link":link,"svg":svg})));
        }
        Admin::Approve { id } => {
            if !a.pending.as_ref().is_some_and(|p| p.device.id == id) {
                return Err(INVALID);
            }
            cfg.devices.push(a.pending.take().unwrap().device);
        }
        Admin::Reject => {
            a.pending = None;
            a.invite = None;
            return ok();
        }
        Admin::Revoke { id } => {
            cfg.devices.retain(|d| d.id != id);
            a.online.remove(&id);
            a.last_open.remove(&id);
        }
        Admin::MediaGrant {
            id,
            permission,
            value,
        } => {
            let device = cfg.devices.iter_mut().find(|d| d.id == id).ok_or(INVALID)?;
            match permission {
                media::Permission::Volume => device.media.volume = value,
                media::Permission::Playback => device.media.playback = value,
            }
        }
        Admin::Grant { id, folder, value } => {
            if !cfg.folders.iter().any(|f| f.id == folder) {
                return Err(INVALID);
            }
            let d = cfg.devices.iter_mut().find(|d| d.id == id).ok_or(INVALID)?;
            if value {
                d.grants.insert(folder);
            } else {
                d.grants.remove(&folder);
            }
        }
        Admin::Add { name, path } => {
            if cfg.folders.len() >= 32
                || !label(&name)
                || cfg
                    .folders
                    .iter()
                    .any(|f| f.name.to_lowercase() == name.trim().to_lowercase())
            {
                return Err(INVALID);
            }
            let path = platform::directory(path.trim()).map_err(|_| {
                (
                    StatusCode::BAD_REQUEST,
                    "Escribe la ruta absoluta de una carpeta local existente",
                )
            })?;
            let id = token()[..12].to_owned();
            let handle = Handle::from_path(&path).map_err(|_| INVALID)?;
            a.handles.insert(id.clone(), handle);
            cfg.folders.push(Folder {
                id,
                name: name.trim().into(),
                path,
            });
        }
        Admin::Remove { id } => {
            cfg.folders.retain(|f| f.id != id);
            for d in &mut cfg.devices {
                d.grants.remove(&id);
            }
            a.handles.remove(&id);
        }
        Admin::Pause { value } => {
            a.paused = value;
            a.invalidate();
            return ok();
        }
        Admin::Clear => {
            a.history.clear();
            return ok();
        }
        Admin::Rename { name } => {
            if !label(&name) {
                return Err(INVALID);
            }
            cfg.name = name
        }
        Admin::Open { folder } => {
            let d = Device {
                id: "local".into(),
                name: String::new(),
                hash: String::new(),
                media: media::Permissions::default(),
                grants: HashSet::from([folder.clone()]),
            };
            return a.execute(&d, &folder, &token()[..32]);
        }
        Admin::Models { engine } => {
            drop(a);
            let models = ai::Provider {
                engine,
                model: String::new(),
            }
            .models()
            .await
            .ok_or(AIERR)?;
            return Ok(Json(json!({"models":models})));
        }
        Admin::Configure { engine, model } => {
            let v = a.epoch;
            drop(a);
            let p = ai::Provider { engine, model };
            if !p.models().await.ok_or(AIERR)?.contains(&p.model) {
                return Err(AIERR);
            }
            if !matches!(p.infer("Abre Descargas",&[("a1".into(),"Descargas".into())],media::Permissions::default()).await,Some(ai::Intent::OpenFolder{folder_id}) if folder_id=="a1")
            {
                return Err(AIERR);
            }
            a = state.lock().await;
            if a.epoch != v {
                return Err(INVALID);
            }
            cfg.provider = p
        }
    }
    a.commit(cfg)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Mobile {
    Pair {
        key: String,
        name: String,
    },
    Media {
        command: media::Command,
        request: String,
    },
    Status,
    Forget,
    Ask {
        text: String,
    },
    Cancel,
    Confirm {
        proposal: String,
        request: String,
    },
    Open {
        folder: String,
        request: String,
    },
}
async fn mobile(State(state): State<Shared>, h: HeaderMap, Json(op): Json<Mobile>) -> Api {
    let raw = auth(&h);
    if raw.len() != 64 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DENIED);
    }
    let hash = digest(raw);
    let mut a = state.lock().await;
    a.expire();
    if let Mobile::Pair { key, name } = op {
        if !a.invite.as_ref().is_some_and(|(k, _)| k == &key)
            || !label(&name)
            || a.device(&hash).is_some()
        {
            return Err(DENIED);
        }
        a.invite = None;
        let code = format!("{:06}", rand::random_range(0..1_000_000));
        a.pending = Some(Pending {
            device: Device {
                name,
                id: token()[..12].to_owned(),
                hash,
                media: media::Permissions::default(),
                grants: HashSet::new(),
            },
            expires: Instant::now() + Duration::from_secs(60),
            code: code.clone(),
        });
        return Ok(Json(json!({"code":code})));
    }
    if a.pending.as_ref().is_some_and(|p| p.device.hash == hash) {
        return Ok(Json(json!({"waiting":true})));
    }
    let d = a.device(&hash).ok_or(DENIED)?;
    a.online.insert(d.id.clone(), Instant::now());
    let choices = a.choices(&d);
    match op {
        Mobile::Pair { .. } => Err(INVALID),
        Mobile::Status => Ok(Json(
            json!({"name":a.cfg.name,"folders":choices,"media":d.media,"paused":!a.active(),"demo":a.demo,"model":a.cfg.provider.model.rsplit(['/','\\']).next().unwrap_or_default()}),
        )),
        Mobile::Forget => {
            let mut cfg = a.cfg.clone();
            cfg.devices.retain(|x| x.id != d.id);
            a.online.remove(&d.id);
            a.last_open.remove(&d.id);
            a.commit(cfg)
        }
        Mobile::Cancel => {
            a.proposals.remove(&d.id);
            a.epoch += 1;
            ok()
        }
        Mobile::Media { command, request } => {
            a.proposals.remove(&d.id);
            execute_media(&state, a, &d, command, &request).await
        }
        Mobile::Open { folder, request } => a.execute(&d, &folder, &request),
        Mobile::Confirm { proposal, request } => {
            let Some(p) = a.proposals.remove(&d.id) else {
                return Err(INVALID);
            };
            if p.id != proposal {
                return Err(INVALID);
            }
            match p.action {
                Action::Folder(folder) => a.execute(&d, &folder, &request),
                Action::Media(cmd) => execute_media(&state, a, &d, cmd, &request).await,
            }
        }
        Mobile::Ask { text } => {
            if text.trim().is_empty() || text.len() > 700 {
                return Err(INVALID);
            }
            if !a.active() {
                return Err(PAUSED);
            }
            if ai::out_of_scope(&text) {
                a.proposals.remove(&d.id);
                return Ok(Json(json!({"status":"unsupported"})));
            }
            a.proposals.remove(&d.id);
            if let Some(cmd) = media::phrase(&text) {
                return a.propose_media(&d, cmd);
            }
            let _permit = a
                .gate
                .clone()
                .try_acquire_owned()
                .map_err(|_| (StatusCode::TOO_MANY_REQUESTS, "IA ocupada"))?;
            let v = a.epoch;
            let p = a.cfg.provider.clone();
            drop(a);
            // Avoid sending folder aliases to the model for audio requests.
            let choices = if ai::audio_request(&text) {
                Vec::new()
            } else {
                choices
            };
            let intent = p.infer(&text, &choices, d.media).await.ok_or(AIERR)?;
            let mut a = state.lock().await;
            if a.epoch != v || a.device(&hash).is_none() || !a.active() {
                return Err(INVALID);
            }
            match intent {
                ai::Intent::Media { .. } if ai::wants_to_open(&text) => Err(INVALID),
                ai::Intent::Media { command } => a.propose_media(&d, command),
                ai::Intent::Unsupported {} => Ok(Json(json!({"status":"unsupported"}))),
                ai::Intent::Clarify {} => Ok(Json(json!({"status":"clarify"}))),
                ai::Intent::OpenFolder { folder_id } => {
                    let (_, name) = choices
                        .iter()
                        .find(|(id, _)| id == &folder_id)
                        .ok_or(DENIED)?;
                    let id = token();
                    a.proposals.insert(
                        d.id,
                        Proposal {
                            id: id.clone(),
                            action: Action::Folder(folder_id),
                            expires: Instant::now() + Duration::from_secs(30),
                        },
                    );
                    Ok(Json(json!({"status":"confirm","proposal":id,"name":name})))
                }
            }
        }
    }
}
fn router(state: Shared, local: bool, host: String) -> Router {
    let content = if local {
        include_str!("../web/desktop.html")
    } else {
        include_str!("../web/mobile.html")
    };
    let js = if local {
        include_str!("../web/desktop.js")
    } else {
        include_str!("../web/mobile.js")
    };
    let api = if local { post(admin) } else { post(mobile) };
    let guard = move |r: Request, next: Next| {
        let host = host.clone();
        async move {
            let authority = r
                .uri()
                .authority()
                .map(|v| v.as_str())
                .or_else(|| r.headers().get("host").and_then(|v| v.to_str().ok()));
            if authority != Some(host.as_str()) {
                return StatusCode::FORBIDDEN.into_response();
            }
            let mut response = next.run(r).await;
            for (name, value) in [
                ("x-freehands-protocol", "1"),
                ("cache-control", "no-store"),
                ("referrer-policy", "no-referrer"),
                ("x-content-type-options", "nosniff"),
                (
                    "content-security-policy",
                    "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; img-src 'self' data:; form-action 'none'",
                ),
            ] {
                response.headers_mut().insert(name, value.parse().unwrap());
            }
            response
        }
    };
    Router::new()
        .route("/", get(move || async move { Html(content) }))
        .route(
            "/app.js",
            get(move || async move { ([("content-type", "text/javascript")], js) }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [("content-type", "text/css")],
                    include_str!("../web/style.css"),
                )
            }),
        )
        .route("/api", api)
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn(guard))
        .with_state(state)
}
#[derive(Serialize, Deserialize)]
struct Identity {
    ip: String,
    cert: Vec<u8>,
    key: Vec<u8>,
}
fn local_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    // Route lookup only. No datagram is sent.
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    }
}
#[tokio::main]
async fn main() -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    let flag = |s: &str| args.iter().any(|a| a == s);
    if flag("--version") {
        println!("FreeHands {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if flag("--help") {
        println!("freehands [--ip 192.168.1.5] [--demo] [--no-browser] [--version]");
        return Ok(());
    }
    let demo = flag("--demo");
    let ip = if let Some(i) = args.iter().position(|a| a == "--ip") {
        args.get(i + 1).context("Falta la IP")?.parse()?
    } else if demo {
        Ipv4Addr::LOCALHOST
    } else {
        local_ip().unwrap_or(Ipv4Addr::LOCALHOST)
    };
    ensure!(
        ip.is_private() || ip == Ipv4Addr::LOCALHOST,
        "Usa una IPv4 privada de esta PC"
    );
    let dir = dirs::config_dir()
        .context("Sin directorio de configuración")?
        .join(if demo { "FreeHands-demo" } else { "FreeHands" });
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 47370))
        .await
        .context("Panel ocupado. Cierra la otra instancia de FreeHands")?;
    let remote = std::net::TcpListener::bind((ip, 47371))?;
    remote.set_nonblocking(true)?;
    let file = dir.join("config.json");
    let cfg: Config = if file.exists() {
        serde_json::from_slice(&std::fs::read(&file)?)?
    } else {
        Config {
            name: "Mi computadora".into(),
            ..Default::default()
        }
    };
    let handles = cfg
        .folders
        .iter()
        .filter_map(|f| {
            Handle::from_path(&f.path)
                .ok()
                .map(|handle| (f.id.clone(), handle))
        })
        .collect();
    let identity = dir.join("tls.json");
    let stored: Option<Identity> = if identity.exists() {
        Some(serde_json::from_slice(&std::fs::read(&identity)?)?)
    } else {
        None
    };
    let keys = match stored {
        Some(x) if x.ip == ip.to_string() => x,
        _ => {
            let pair = rcgen::generate_simple_self_signed(vec![ip.to_string()])?;
            let x = Identity {
                ip: ip.to_string(),
                cert: pair.cert.der().to_vec(),
                key: pair.signing_key.serialize_der(),
            };
            save(&identity, &x)?;
            x
        }
    };
    let cert = digest(&keys.cert);
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let tls = RustlsConfig::from_der(vec![keys.cert], keys.key).await?;
    let admin = token();
    let url = format!("https://{ip}:47371");
    let panel = format!("http://127.0.0.1:47370/#{admin}");
    let shared = Arc::new(Mutex::new(Agent {
        admin,
        file,
        cfg,
        cert,
        url,
        paused: true,
        demo,
        invite: None,
        pending: None,
        handles,
        proposals: HashMap::new(),
        seen: VecDeque::new(),
        history: VecDeque::new(),
        gate: Arc::new(Semaphore::new(1)),
        epoch: 0,
        online: HashMap::new(),
        last_open: HashMap::new(),
        media_gate: Arc::new(Semaphore::new(1)),
        last_media: None,
    }));
    let local = router(shared.clone(), true, "127.0.0.1:47370".to_owned());
    let online = router(shared.clone(), false, format!("{ip}:47371"));
    println!(
        "FreeHands {} · {}\nPanel privado (no compartir) {panel}\nCelular {ip}:47371 · Ctrl+C para salir",
        env!("CARGO_PKG_VERSION"),
        if demo { "SIMULACIÓN" } else { "en pausa" }
    );
    if ip.is_loopback() {
        println!(
            "Solo disponible en esta PC. Usa --ip con tu IPv4 privada para vincular tu celular."
        )
    }
    if !flag("--no-browser") && platform::launch(&panel).is_err() {
        eprintln!("Abre manualmente el enlace privado de la terminal.");
    }
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut a = shared.lock().await;
            a.expire();
            if !a.paused && !a.active() {
                a.paused = true;
                a.invalidate();
            }
        }
    });
    tokio::select! {
    r=axum::serve(listener,local)=>r?,
    r=axum_server::from_tcp_rustls(remote,tls)?.serve(online.into_make_service())=>r?,
    _=tokio::signal::ctrl_c()=>{}
    }
    Ok(())
}
