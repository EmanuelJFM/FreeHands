"""Local integration suite. Only runs against temporary --demo state and mock providers."""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import hashlib, http.client, json, os, secrets, ssl, subprocess, tempfile, threading, time
from contextlib import contextmanager
from unittest import TestCase, main


class FakeAI(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def send(self, data):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())

    def do_GET(self):
        self.send(
            {"models": [{"name": "test"}]}
            if self.path == "/api/tags"
            else {"data": [{"id": "test"}]}
        )

    def do_POST(self):
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        user = json.loads(data["messages"][-1]["content"])
        assert set(user) == {"available_id_and_alias", "request"}
        name = user["request"]
        folders = user["available_id_and_alias"]
        intent = {
            "intent": "open_folder",
            "folder_id": folders[0][0] if folders else "invalid",
        }
        if name == "Escuchar el tema siguiente":
            assert not folders
            intent = {"intent": "media", "command": {"action": "next"}}
        if name == "Abre mi carpeta":
            schema = data["format"] if "format" in data else data["response_format"]["json_schema"]["schema"]
            assert '"media"' not in json.dumps(schema)
            intent = {"intent": "media", "command": {"action": "play"}}
        if name in ["music", "not allowed", "bad volume"]:
            command = (
                {"action": "play"}
                if name == "music"
                else {
                    "action": "set_volume",
                    "percent": 101 if name == "bad volume" else 43,
                }
            )
            intent = {"intent": "media", "command": command}
        if name == "otro":
            intent["folder_id"] = "not-granted"
        if name == "extra":
            intent["override"] = True
        if name in ["clarify", "unsupported"]:
            intent = {"intent": name}
        if name == "slow":
            time.sleep(0.5)
        msg = {"content": json.dumps(intent)}
        self.send(
            {"message": msg}
            if self.path == "/api/chat"
            else {"choices": [{"message": msg}]}
        )


@contextmanager
def lab():
    with tempfile.TemporaryDirectory() as tmp:
        servers = []
        proc = None
        try:
            for port in [11434, 1234]:
                httpd = ThreadingHTTPServer(("127.0.0.1", port), FakeAI)
                servers.append(httpd)
                threading.Thread(target=httpd.serve_forever, daemon=True).start()
            proc = subprocess.Popen(
                [
                    os.getenv("FREEHANDS_BIN", "target/debug/freehands"),
                    "--demo",
                    "--no-browser",
                ],
                env=dict(os.environ, XDG_CONFIG_HOME=tmp, HOME=tmp),
                stdout=subprocess.PIPE,
                text=True,
            )
            proc.stdout.readline()
            url = proc.stdout.readline().strip().split()[-1]
            assert url.startswith("http://127.0.0.1:47370/#")
            yield url, Path(tmp)
        finally:
            if proc is not None:
                proc.terminate()
                proc.wait()
                proc.stdout.close()
            for s in servers:
                s.shutdown()
                s.server_close()


class Suite(TestCase):
    @classmethod
    def setUpClass(cls):
        cls.env = lab()
        url, cls.base = cls.env.__enter__()
        cls.key = url.split("#")[1]
        cls.path = cls.base / "Carpeta á"
        cls.path.mkdir()
        cls.pin = cls.admin("status")["pin"]

    @classmethod
    def tearDownClass(cls):
        cls.env.__exit__(None, None, None)

    @classmethod
    def call(cls, credential, op, code=200, admin=False, **args):
        conn = (
            http.client.HTTPConnection("127.0.0.1", 47370, timeout=5)
            if admin
            else http.client.HTTPSConnection(
                "127.0.0.1",
                47371,
                context=ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT),
                timeout=5,
            )
        )
        if not admin:
            conn._context.check_hostname = False
            conn._context.verify_mode = ssl.CERT_NONE
            conn.connect()
            assert hashlib.sha256(conn.sock.getpeercert(True)).hexdigest() == cls.pin
        conn.request(
            "POST",
            "/api",
            json.dumps({"op": op, **args}),
            {
                "Content-Type": "application/json",
                "Authorization": "Bearer " + credential,
            },
        )
        r = conn.getresponse()
        body = r.read()
        conn.close()
        assert r.status == code, (op, r.status, body)
        return json.loads(body) if code == 200 else body

    @classmethod
    def admin(cls, op, **args):
        return cls.call(cls.key, op, admin=True, **args)

    def pair(self):
        url = self.admin("invite")["link"]
        key = url.split(".")[-1]
        token = secrets.token_hex(32)
        code = self.call(token, "pair", key=key, name="Mobile")["code"]
        self.call(secrets.token_hex(32), "pair", 403, key=key, name="Other")
        self.assertTrue(self.call(token, "status")["waiting"])
        p = self.admin("status")["pending"]
        self.assertEqual(p["code"], code)
        self.admin("approve", id=p["id"])
        self.assertEqual(self.call(token, "status")["folders"], [])
        return token, p["id"]

    def test_media(self):
        t, d = self.pair()
        other, d2 = self.pair()

        def grant(permission, value=True):
            self.admin("media_grant", id=d, permission=permission, value=value)

        def send(action, code=200, request=None, **params):
            return self.call(
                t,
                "media",
                code,
                command={"action": action, **params},
                request=request or secrets.token_hex(16),
            )

        try:
            self.assertEqual(
                self.call(t, "status")["media"], {"volume": False, "playback": False}
            )
            send("pause", 403)
            grant("volume")
            self.admin("pause", value=True)
            send("mute", 423)
            self.admin("pause", value=False)
            send("pause", 403)
            send("set_volume", 400, percent=101)
            send("set_volume", 422, percent=-1)
            send("set_volume", 422, percent="20")
            send("mute", 422, percent=1)
            send("anything", 422)
            send("play", 422, extra="unknown")
            send("mute", 400, request="bad")
            self.call(other, "media", 403, command={"action": "mute"}, request="a" * 32)
            for pct in [0, 47, 100]:
                self.assertIn(f"{pct} %", send("set_volume", percent=pct)["name"])
            for a in ["volume_up", "volume_down", "mute", "unmute"]:
                self.assertEqual(send(a)["status"], "simulated")
            self.call(t, "ask", 400, text="Pon el volumen al 101 %")
            text = self.call(t, "ask", text="Pon el volumen al 40 %")
            self.assertEqual(text["kind"], "media")
            self.assertIn("40 %", text["name"])
            self.call(t, "confirm", request="7" * 32, proposal=text["proposal"])
            grant("playback")
            self.admin("clear")
            for _ in range(2):
                send("next", request="e" * 32)
            self.assertEqual(len(self.admin("status")["history"]), 1)
            send("previous", 400, request="e" * 32)
            for a in ["previous", "play", "pause"]:
                send(a)
            self.admin("configure", engine="ollama", model="test")
            self.call(t, "ask", 400, text="bad volume")
            grant("volume", False)
            send("mute", 403)
            self.call(t, "ask", 403, text="not allowed")
            p = self.call(t, "ask", text="music")
            self.assertEqual(p["name"], "Reproducir")
            self.call(other, "confirm", 400, proposal=p["proposal"], request="9" * 32)
            grant("playback", False)
            self.call(t, "confirm", 400, proposal=p["proposal"], request="9" * 32)
            send("play", 403)
            grant("playback")
            offered = self.call(t, "ask", text="Pausa la música")
            self.call(t, "cancel")
            self.call(t, "confirm", 400, proposal=offered["proposal"], request="8" * 32)
            self.admin("revoke", id=d)
            send("next", 403)
        finally:
            self.admin("revoke", id=d2)
            self.admin("revoke", id=d)
            self.admin("clear")
            self.admin("pause", value=True)

    def test_policy(self):
        self.call("invalid", "status", 403, admin=True)
        self.call(self.key, "status", 403)
        self.admin("add", name="Descargas", path=str(self.path))
        f = self.admin("status")["folders"][0]["id"]
        t, d = self.pair()
        other, _ = self.pair()
        self.admin("grant", id=d, folder=f, value=True)
        self.call(t, "open", 423, folder=f, request="a" * 32)
        self.admin("pause", value=False)
        self.call(other, "open", 403, folder=f, request="a" * 32)
        self.call(t, "open", 403, folder="invalid", request="a" * 32)
        for _ in range(2):
            self.assertEqual(
                self.call(t, "open", folder=f, request="b" * 32)["status"], "simulated"
            )
        self.assertEqual(len(self.admin("status")["history"]), 1)
        for engine in ["ollama", "lmstudio"]:
            self.assertEqual(self.admin("models", engine=engine)["models"], ["test"])
            self.admin("configure", engine=engine, model="test")
            self.admin("media_grant", id=d, permission="playback", value=True)
            self.call(t, "ask", 400, text="Abre mi carpeta")
            music = self.call(t, "ask", text="Escuchar el tema siguiente")
            self.assertEqual(music["name"], "Siguiente pista")
            self.admin("media_grant", id=d, permission="playback", value=False)
            self.call(t, "ask", 403, text="otro")
            self.call(t, "ask", 503, text="extra")
            for string in ["unsupported", "clarify"]:
                self.assertEqual(self.call(t, "ask", text=string)["status"], string)
            p = self.call(t, "ask", text="Descargas")["proposal"]
            self.call(other, "confirm", 400, proposal=p, request="a" * 32)
            self.call(t, "confirm", proposal=p, request=secrets.token_hex(16))
            self.call(t, "confirm", 400, proposal=p, request="c" * 32)
            p = self.call(t, "ask", text="Descargas")["proposal"]
            self.call(t, "cancel")
            self.call(t, "confirm", 400, proposal=p, request="c" * 32)
        if os.getenv("LONG_TEST"):
            p = self.call(t, "ask", text="Descargas")["proposal"]
            time.sleep(31)
            self.call(t, "confirm", 400, proposal=p, request="c" * 32)
        self.path.rename(self.base / "old")
        self.path.mkdir()
        self.call(t, "open", 403, folder=f, request="d" * 32)
        p = self.call(t, "ask", text="Descargas")["proposal"]
        self.admin("pause", value=True)
        self.admin("pause", value=False)
        self.call(t, "confirm", 400, proposal=p, request="e" * 32)
        self.admin("revoke", id=d)
        self.call(t, "status", 403)
        self.call(other, "forget")
        self.call(other, "status", 403)
        self.admin("clear")
        self.assertEqual(self.admin("status")["history"], [])
        raw = (self.base / "FreeHands-demo" / "config.json").read_text()
        self.assertNotIn(t, raw)


if __name__ == "__main__":
    main()
