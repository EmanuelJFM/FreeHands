//! Host-only JSON lines harness. Deterministic test credentials, no network listener.
use freehands_objects::{hash, Board, Hardware};
use serde_json::{json, Value};
use std::io::{self, BufRead};
#[derive(Default)]
struct Pins {
    saved: Vec<u8>,
    serial: u64,
    light: bool,
    input: bool,
}
impl Hardware for Pins {
    fn random(&mut self) -> String {
        self.serial += 1;
        hash(&self.serial.to_string())
    }
    fn input(&self) -> bool {
        self.input
    }
    fn output(&mut self, on: bool) -> bool {
        self.light = on;
        true
    }
    fn save(&mut self, v: &[u8]) -> bool {
        self.saved = v.to_vec();
        true
    }
    fn wifi(&mut self, _: &str, _: &str) -> bool {
        true
    }
    fn address(&self) -> String {
        "192.168.1.15".into()
    }
}
fn main() {
    let id = std::env::args().nth(1).unwrap_or("a".repeat(16));
    let mut io = Pins::default();
    let mut b = Board::new(id.clone(), &[]).unwrap();
    b.claim(hash(&"1".repeat(64)), 0);
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&line).unwrap();
        let now = q["now"].as_u64().unwrap_or(1);
        io.input = q["input"].as_bool().unwrap_or(false);
        if q["reboot"] == true {
            io.light = false;
            b = Board::new(id.clone(), &io.saved).unwrap();
        }
        let body = serde_json::to_vec(&q["body"]).unwrap();
        let result = b.handle(&mut io, now, q["token"].as_str().unwrap_or_default(), &body);
        let (status, reply) = match result {
            Ok(v) => (200, v),
            Err(e) => (e, Value::Null),
        };
        println!("{}", json!({"status":status,"body":reply,"light":io.light}))
    }
}
