"""Exercise packaged UI against two real Rust command handlers and a desktop stub.
Run cargo build --manifest-path firmware/esp32/Cargo.toml and scripts/android.sh first.
The simulated Android bridge contains no physical devices or network credentials.
"""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile
from playwright.sync_api import sync_playwright, expect

pc = "f" * 64
pins = ["a" * 64, "b" * 64]
items = [{"name": "Mi PC", "kind": "pc", "id": pc, "ip": "192.168.1.20"}]
boards = {}
lights = {}
for pin in pins:
    boards[pin] = subprocess.Popen(
        ["firmware/esp32/target/debug/simulator", pin[:16]],
        text=True,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
    )
    lights[pin] = False


def dispatch(raw):
    msg = json.loads(raw)
    if msg["op"] == "init":
        return [-2, 200, json.dumps({"active": pc, "items": items})]
    request = json.loads(msg["body"])
    if msg["device"] == pc:
        assert request["op"] == "status"
        return [
            msg["id"],
            200,
            json.dumps(
                {
                    "name": "Mi PC",
                    "folders": [["fake", "Descargas"]],
                    "media": {},
                    "paused": False,
                }
            ),
        ]
    pin = msg["device"] or msg["link"].split(".")[-2]
    proc = boards[pin]
    proc.stdin.write(json.dumps({"body": request, "token": "d" * 64}) + "\n")
    proc.stdin.flush()
    result = json.loads(proc.stdout.readline())
    lights[pin] = result["light"]
    return [msg["id"], result["status"], json.dumps(result["body"])]


def run(folder):
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            executable_path=os.getenv("CHROMIUM") or None, args=["--no-sandbox"]
        )
        page = browser.new_page(viewport={"width": 390, "height": 844})
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.set_default_timeout(6000)
        page.expose_function("transport", dispatch)
        page.add_init_script("""window.Android={send:async raw=>{
            const reply=await transport(raw);
            const msg=JSON.parse(raw);
            if(msg.body && JSON.parse(msg.body).op==="set_state" && window.hold){
              window.late=()=>window.nativeResult(...reply);return;
            }
            window.nativeResult(...reply);
        }}""")
        page.goto((folder / "mobile.html").as_uri())
        expect(page.locator(".shortcut")).to_have_text("Descargas")
        for pin in pins:
            page.click("#add-device")
            page.fill("#link", f"https://192.168.4.1:47371/#esp32.{pin}." + "1" * 64)
            page.click("#pair")
            expect(page.locator("#board-name")).to_contain_text(pin[:6])
            expect(page.locator("#objects-list .output .state")).to_have_text("Apagada")
            expect(page.locator("#connected")).to_be_hidden()
        page.select_option("#devices-list", pins[0])
        expect(page.locator("#board-name")).to_contain_text("aaaaaa")
        page.get_by_text("Encender", exact=True).click()
        expect(page.locator("#objects-list .output .state")).to_have_text("Encendida")
        assert lights == {pins[0]: True, pins[1]: False}
        for width in [320, 390, 430]:
            page.set_viewport_size({"width": width, "height": 844})
            assert page.evaluate("document.body.scrollWidth<=innerWidth")
        if os.getenv("SHOTS"):
            page.set_viewport_size({"width": 390, "height": 844})
            page.screenshot(path="/tmp/objects.png", full_page=True)
        page.evaluate("window.hold=true")
        page.get_by_text("Apagar", exact=True).click()
        page.wait_for_function("!!window.late")
        page.select_option("#devices-list", pins[1])
        expect(page.locator("#board-name")).to_contain_text("bbbbbb")
        page.evaluate("window.late()")
        expect(page.locator("#message")).to_be_empty()
        expect(page.locator("#board-name")).to_contain_text("bbbbbb")
        assert not any(lights.values())
        page.select_option("#devices-list", pc)
        expect(page.locator(".shortcut")).to_have_text("Descargas")
        expect(page.locator("#objects")).to_be_hidden()
        assert not errors, errors
        browser.close()
        print(
            "APK assets: two boards, isolated switching, late reply, desktop and three widths OK"
        )


try:
    with tempfile.TemporaryDirectory() as tmp:
        with zipfile.ZipFile("dist/FreeHands-android.apk") as apk:
            for name in ["app.js", "style.css", "mobile.html"]:
                (Path(tmp) / name).write_bytes(apk.read("assets/" + name))
        run(Path(tmp))
finally:
    for board in boards.values():
        board.terminate()
        board.wait()
