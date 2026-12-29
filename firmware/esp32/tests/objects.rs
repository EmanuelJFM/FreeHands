use freehands_objects::{hash, Board, Hardware, Reply};
use serde_json::{json, Value};

#[derive(Default)]
struct Mock {
    saved: Vec<u8>,
    serial: usize,
    light: bool,
    changes: usize,
    fail: bool,
}
impl Hardware for Mock {
    fn random(&mut self) -> String {
        self.serial += 1;
        hash(&self.serial.to_string())
    }
    fn input(&self) -> bool {
        true
    }
    fn output(&mut self, on: bool) -> bool {
        self.light = on;
        self.changes += 1;
        true
    }
    fn save(&mut self, v: &[u8]) -> bool {
        if self.fail {
            return false;
        }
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
struct Lab {
    board: Board,
    io: Mock,
    now: u64,
}
impl Lab {
    fn api(&mut self, who: &str, body: Value) -> Reply {
        self.board.handle(
            &mut self.io,
            self.now,
            &hash(who),
            &serde_json::to_vec(&body).unwrap(),
        )
    }
    fn new() -> Self {
        let mut lab = Lab {
            board: Board::new("a".repeat(16), &[]).unwrap(),
            io: Mock::default(),
            now: 0,
        };
        lab.board.claim(hash(&hash("claim")), 0);
        lab.api(
            "owner",
            json!({"op":"pair","key":hash("claim"),"name":"Ana"}),
        )
        .unwrap();
        lab
    }
    fn status(&mut self, user: &str) -> Value {
        self.api(user, json!({"op":"status"})).unwrap()
    }
    fn write(&mut self, user: &str) -> Value {
        let state = self.status(user);
        json!({"op":"set_state","nonce":state["nonce"],"request":"1".repeat(32),"device_id":state["device_id"],"object_id":"light","value":true})
    }
    fn guest(&mut self) -> String {
        let invite = self
            .api("owner", json!({"op":"invite","device_id":"a".repeat(16)}))
            .unwrap();
        let pair = json!({"op":"pair","key":invite["key"],"name":"Luis"});
        self.api("guest", pair.clone()).unwrap();
        assert_eq!(self.api("other", pair), Err(403));
        self.status("owner")["members"][0]["id"]
            .as_str()
            .unwrap()
            .into()
    }
}
#[test]
fn access_and_revocation() {
    let mut l = Lab::new();
    let id = l.guest();
    assert_eq!(l.status("guest")["objects"], json!([]));
    let grant =
        json!({"op":"grant","device_id":"a".repeat(16),"member":id,"light":1,"sensor":true});
    assert_eq!(l.api("guest", grant.clone()), Err(403));
    l.api("owner", grant.clone()).unwrap();
    let s = l.status("guest");
    assert_eq!(s["objects"][1]["value"], true);
    assert_eq!(s["objects"][0]["write"], false);
    assert!(s.get("members").is_none());
    let w = l.write("owner");
    assert_eq!(l.api("guest", w), Err(403));
    let mut update = grant;
    update["light"] = json!(2);
    l.api("owner", update).unwrap();
    let w = l.write("guest");
    l.api("guest", w).unwrap();
    assert!(l.io.light);
    l.api(
        "owner",
        json!({"op":"revoke","device_id":"a".repeat(16),"member":id}),
    )
    .unwrap();
    assert!(!l.io.light);
    assert_eq!(l.api("guest", json!({"op":"status"})), Err(403));
    assert_eq!(l.status("owner")["owner"], true);
}
#[test]
fn invalid_targets_and_replay() {
    let mut l = Lab::new();
    let w = l.write("owner");
    for (key, value) in [
        ("object_id", "sensor"),
        ("device_id", "b"),
        ("object_id", "gpio25"),
    ] {
        let mut bad = w.clone();
        bad[key] = json!(value);
        assert_eq!(l.api("owner", bad), Err(403));
    }
    assert_eq!(l.io.changes, 0);
    l.api("owner", w.clone()).unwrap();
    let mut replay = w.clone();
    replay["nonce"] = l.status("owner")["nonce"].clone();
    assert_eq!(l.api("owner", replay), Err(409));
    assert_eq!(l.io.changes, 1);
    assert_eq!(l.api("owner", json!({"op":"media"})), Err(400));
    assert_eq!(l.api("owner", json!({"op":"open"})), Err(400));
    assert_eq!(l.api("owner", json!({"op":"status","pin":5})), Err(400));
}
#[test]
fn expiration_and_ten_disconnects() {
    let mut l = Lab::new();
    let ticket = l
        .api("owner", json!({"op":"invite","device_id":"a".repeat(16)}))
        .unwrap();
    l.now = 60;
    assert_eq!(
        l.api("guest", json!({"op":"pair","key":ticket["key"],"name":"B"})),
        Err(403)
    );
    for i in 0..10 {
        let mut w = l.write("owner");
        w["request"] = json!(format!("{i:032x}"));
        l.api("owner", w.clone()).unwrap();
        let stale = l.write("owner");
        l.now += 30;
        l.board.tick(&mut l.io, l.now);
        assert!(!l.io.light);
        assert_eq!(l.api("owner", stale), Err(409));
        assert_eq!(l.api("owner", w), Err(409));
    }
}
#[test]
fn restart_and_storage_failure() {
    let mut l = Lab::new();
    l.api(
        "owner",
        json!({"op":"rename","device_id":"a".repeat(16),"object_id":"board","name":"Taller"}),
    )
    .unwrap();
    let w = l.write("owner");
    l.api("owner", w).unwrap();
    let stale = l.write("owner");
    l.board = Board::new("a".repeat(16), &l.io.saved).unwrap();
    assert_eq!(l.api("owner", stale), Err(409));
    assert_eq!(l.status("owner")["name"], "Taller");
    assert_eq!(l.status("owner")["objects"][0]["value"], false);
    assert!(!std::str::from_utf8(&l.io.saved)
        .unwrap()
        .contains(&hash("owner")));
    l.io.fail = true;
    assert_eq!(
        l.api(
            "owner",
            json!({"op":"rename","device_id":"a".repeat(16),"object_id":"board","name":"X"})
        ),
        Err(503)
    );
    assert_eq!(l.status("owner")["name"], "Taller");
}
