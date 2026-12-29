//! Same command handler for the board and the host simulator.
#![cfg_attr(target_arch = "xtensa", no_std)]
extern crate alloc;
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
#[cfg(target_arch = "xtensa")]
mod port;

pub const MAX_BODY: usize = 896;
pub type Reply = Result<Value, u16>;
pub fn hash(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
fn valid(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn flat(raw: &[u8]) -> bool {
    // Brackets in names, passwords and SSIDs are data, not nesting.
    let (mut quoted, mut escape, mut opened) = (false, false, false);
    for &b in raw {
        if escape {
            escape = false;
            continue;
        }
        match b {
            b'\\' if quoted => escape = true,
            b'"' => quoted = !quoted,
            b'{' if !quoted && !opened => opened = true,
            b'{' | b'[' if !quoted => return false,
            _ => {}
        }
    }
    opened
}
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 48 && !s.chars().any(char::is_control)
}

#[derive(Serialize, Deserialize, Clone)]
struct Member {
    id: String,
    digest: String,
    name: String,
    light: u8,
    sensor: bool,
}
#[derive(Serialize, Deserialize, Clone)]
struct Config {
    name: String,
    light: String,
    sensor: String,
    users: Vec<Member>,
}
struct Ticket {
    key: String,
    expires: u64,
}
struct Lease {
    user: String,
    nonce: String,
    expires: u64,
}
pub struct Board {
    id: String,
    cfg: Config,
    invite: Option<Ticket>,
    leases: Vec<Lease>,
    on: bool,
    writer: String,
    last: u64,
    seen: Vec<String>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Pair {
        key: String,
        name: String,
    },
    Status {},
    ListObjects {},
    GetState {
        device_id: String,
        object_id: String,
    },
    SetState {
        device_id: String,
        object_id: String,
        value: bool,
        request: String,
        nonce: String,
    },
    Invite {
        device_id: String,
    },
    Grant {
        device_id: String,
        member: String,
        light: u8,
        sensor: bool,
    },
    Revoke {
        device_id: String,
        member: String,
    },
    Rename {
        device_id: String,
        object_id: String,
        name: String,
    },
    Wifi {
        device_id: String,
        ssid: String,
        password: String,
    },
    Forget {},
}
pub trait Hardware {
    fn random(&mut self) -> String;
    fn input(&self) -> bool;
    fn output(&mut self, value: bool) -> bool;
    fn save(&mut self, data: &[u8]) -> bool;
    fn wifi(&mut self, ssid: &str, password: &str) -> bool;
    fn address(&self) -> String;
}
impl Board {
    pub fn new(id: String, stored: &[u8]) -> Option<Self> {
        let cfg = if stored.is_empty() {
            Config {
                name: format!("ESP32 · {}", id.get(..6)?),
                light: "Luz de mesa".into(),
                sensor: "Entrada digital".into(),
                users: Vec::new(),
            }
        } else {
            serde_json::from_slice(stored).ok()?
        };
        Some(Self {
            id,
            cfg,
            invite: None,
            leases: Vec::new(),
            on: false,
            writer: String::new(),
            last: 0,
            seen: Vec::new(),
        })
    }
    pub fn unowned(&self) -> bool {
        self.cfg.users.is_empty()
    }
    // Physical provisioning input. Never accessible through the network.
    pub fn claim(&mut self, digest: String, now: u64) {
        if self.unowned() {
            self.invite = Some(Ticket {
                key: digest,
                expires: now + 120,
            });
        }
    }
    fn commit(&mut self, io: &mut impl Hardware, cfg: Config) -> Result<(), u16> {
        let data = serde_json::to_vec(&cfg).map_err(|_| 500u16)?;
        if !io.save(&data) {
            return Err(503);
        }
        self.cfg = cfg;
        self.leases.clear();
        Ok(())
    }
    fn off(&mut self, io: &mut impl Hardware) {
        if io.output(false) {
            self.on = false;
            self.writer.clear();
        }
    }
    pub fn tick(&mut self, io: &mut impl Hardware, now: u64) {
        self.leases.retain(|t| t.expires > now);
        if self.on && now.saturating_sub(self.last) >= 30 {
            self.off(io)
        }
    }
    fn object(&self, user: &Member, object: &str, io: &impl Hardware) -> Reply {
        match object {
            "light" if user.light > 0 => Ok(
                json!({"id":"light","name":self.cfg.light,"kind":"switch","value":self.on,"write":user.light==2}),
            ),
            "sensor" if user.sensor => Ok(
                json!({"id":"sensor","name":self.cfg.sensor,"kind":"input","value":io.input(),"write":false}),
            ),
            _ => Err(403),
        }
    }
    pub fn handle(&mut self, io: &mut impl Hardware, now: u64, token: &str, raw: &[u8]) -> Reply {
        use Command::*;
        self.tick(io, now);
        if !valid(token, 64) {
            return Err(403);
        }
        // Protocol requests are flat. Bound input before the deserializer touches the MCU stack.
        if raw.len() > MAX_BODY || !flat(raw) {
            return Err(400);
        }
        let cmd: Command = serde_json::from_slice(raw).map_err(|_| 400u16)?;
        let digest = hash(token);
        let index = self.cfg.users.iter().position(|u| u.digest == digest);
        if let Pair { key, name } = cmd {
            if !valid(&key, 64)
                || !label(&name)
                || index.is_some()
                || self.cfg.users.len() >= 5
                || !self
                    .invite
                    .as_ref()
                    .is_some_and(|t| now < t.expires && t.key == hash(&key))
            {
                return Err(403);
            }
            let first = self.unowned();
            let mut cfg = self.cfg.clone();
            cfg.users.push(Member {
                id: io.random()[..16].to_string(),
                digest,
                name,
                light: if first { 2 } else { 0 },
                sensor: first,
            });
            self.commit(io, cfg)?;
            self.invite = None;
            return Ok(
                json!({"device_type":"esp32","device_id":self.id,"name":self.cfg.name,"status":"paired"}),
            );
        }
        let index = index.ok_or(403u16)?;
        let owner = index == 0;
        let user = self.cfg.users[index].clone();
        let target = match &cmd {
            SetState { device_id, .. }
            | GetState { device_id, .. }
            | Grant { device_id, .. }
            | Revoke { device_id, .. }
            | Invite { device_id }
            | Rename { device_id, .. }
            | Wifi { device_id, .. } => device_id,
            _ => &self.id,
        };
        if *target != self.id {
            return Err(403);
        }
        match cmd {
            Status {} | ListObjects {} => {
                if self.writer == user.id {
                    self.last = now;
                }
                let items: Vec<_> = ["light", "sensor"]
                    .iter()
                    .filter_map(|s| self.object(&user, s, io).ok())
                    .collect();
                let mut result = json!({"device_type":"esp32","protocol":1,"device_id":self.id,"name":self.cfg.name,"owner":owner,"objects":items});
                if user.light == 2 {
                    // Polling must not invalidate a write already in flight.
                    let nonce = if let Some(ticket) = self
                        .leases
                        .iter()
                        .find(|v| v.user == user.id && v.expires > now + 3)
                    {
                        ticket.nonce.clone()
                    } else {
                        self.leases.retain(|v| v.user != user.id);
                        let nonce = io.random()[..32].to_string();
                        self.leases.push(Lease {
                            user: user.id,
                            nonce: nonce.clone(),
                            expires: now + 15,
                        });
                        nonce
                    };
                    result["nonce"] = json!(nonce);
                }
                if owner {
                    result["lan"] = json!(io.address());
                    result["members"]=Value::Array(self.cfg.users.iter().skip(1).map(|u|json!({"id":u.id,"name":u.name,"light":u.light,"sensor":u.sensor})).collect());
                }
                return Ok(result);
            }
            GetState { object_id, .. } => return self.object(&user, &object_id, io),
            SetState {
                object_id,
                value,
                request,
                nonce,
                ..
            } => {
                if user.light != 2 || object_id != "light" {
                    return Err(403);
                }
                if !valid(&request, 32) {
                    return Err(400);
                }
                let key = format!("{}:{}", user.id, request);
                if self.seen.contains(&key) {
                    return Err(409);
                }
                let i = self
                    .leases
                    .iter()
                    .position(|v| v.user == user.id && v.nonce == nonce)
                    .ok_or(409u16)?;
                self.leases.swap_remove(i);
                if !io.output(value) {
                    return Err(503);
                }
                self.on = value;
                self.last = now;
                self.writer = user.id;
                if self.seen.len() >= 32 {
                    self.seen.remove(0);
                }
                self.seen.push(key);
                return Ok(
                    json!({"status":"applied","device_id":self.id,"object_id":"light","value":value}),
                );
            }
            Invite { .. } if owner => {
                if self.cfg.users.len() >= 5 {
                    return Err(409);
                }
                let key = io.random();
                self.invite = Some(Ticket {
                    key: hash(&key),
                    expires: now + 60,
                });
                return Ok(json!({"key":key,"seconds":60}));
            }
            Grant {
                member,
                light,
                sensor,
                ..
            } if owner && light <= 2 => {
                let mut cfg = self.cfg.clone();
                let u = cfg
                    .users
                    .iter_mut()
                    .skip(1)
                    .find(|u| u.id == member)
                    .ok_or(403u16)?;
                u.light = light;
                u.sensor = sensor;
                self.commit(io, cfg)?;
                if self.writer == member && light < 2 {
                    self.off(io)
                }
            }
            Revoke { member, .. } if owner => self.remove(io, &member)?,
            Forget {} if !owner => self.remove(io, &user.id)?,
            Rename {
                object_id, name, ..
            } if owner && label(&name) => {
                let mut cfg = self.cfg.clone();
                match object_id.as_str() {
                    "light" => cfg.light = name,
                    "sensor" => cfg.sensor = name,
                    "board" => cfg.name = name,
                    _ => return Err(400),
                }
                self.commit(io, cfg)?;
            }
            Wifi { ssid, password, .. } if owner => {
                if ssid.is_empty()
                    || ssid.len() > 32
                    || !(8..=63).contains(&password.len())
                    || ssid.contains('\0')
                    || password.contains('\0')
                {
                    return Err(400);
                }
                if !io.wifi(&ssid, &password) {
                    return Err(503);
                }
            }
            _ => return Err(403),
        }
        Ok(json!({"ok":true}))
    }
    fn remove(&mut self, io: &mut impl Hardware, id: &str) -> Result<(), u16> {
        let mut cfg = self.cfg.clone();
        let pos = cfg
            .users
            .iter()
            .position(|u| u.id == id)
            .filter(|i| *i != 0)
            .ok_or(403u16)?;
        cfg.users.remove(pos);
        self.commit(io, cfg)?;
        self.invite = None;
        if self.writer == id {
            self.off(io)
        }
        Ok(())
    }
}
