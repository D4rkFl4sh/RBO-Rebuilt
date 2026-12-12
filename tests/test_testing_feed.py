"""Local fake distribution service. Never serves workspace files or real builds."""
import hashlib

import os
import secrets
import subprocess
import sys
import tempfile
import threading
from wsgiref.simple_server import make_server, WSGIRequestHandler
from pathlib import Path


def run_feed(updater):
    token = secrets.token_hex(24)
    with tempfile.TemporaryDirectory(prefix="rbo local testing ") as tmp:
        root = Path(tmp)

        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
        from testing_feed import feed
        allow = root / "authorized"
        allow.write_text(hashlib.sha256(token.encode()).hexdigest(), encoding="ascii")

        class Quiet(WSGIRequestHandler):
            def log_message(self, *args):
                pass

        def simulate(env, respond):
            mode = (root / "mode").read_text().strip()
            if mode == "redirect":
                respond("302 Found", [("Location", "/forbidden")])
                return []
            app = feed(root / ("one" if mode == "one" else "two"), allow)
            name = env["PATH_INFO"].split("/")[-1]
            if (mode, name) in {("broken", "core.patch"), ("tampered", "manifest.json")}:
                result = app(env, respond)
                try:
                    data = b"".join(result)
                    return [data[:-1] + bytes([data[-1] ^ 1])]
                finally:
                    result.close()
            return app(env, respond)

        with make_server("127.0.0.1", 0, simulate, handler_class=Quiet) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass",
                                "-File", str(Path(__file__).with_suffix(".ps1")), tmp,
                                str(Path(updater).resolve()), str(server.server_port)],
                               env=dict({k:v for k,v in os.environ.items() if k.upper() != "PSMODULEPATH"}, RBO_FIXTURE_SECRET=token), check=True, timeout=90)
            finally:
                server.shutdown()


if __name__ == "__main__":
    run_feed(sys.argv[1])
