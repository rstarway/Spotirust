"""Exercise a packaged router and its registered browser with one loopback URL."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import secrets
import subprocess
import threading
import urllib.parse
import winreg


def verify(exe):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Spotirust\WebCapabilities") as key:
        if not winreg.QueryValueEx(key, "http")[0]:
            raise RuntimeError("Register Spotirust Links first")

    target = "/check/" + secrets.token_hex(16) + "?q=" + urllib.parse.quote("Кино / 1989") + "&id=AbC123"
    delivered = threading.Event()

    class Receiver(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if self.path != target:
                self.send_error(404)
                return
            body = (b'<!doctype html><meta charset="utf-8"><title>Spotirust Links</title>'
                    b'<main style="font:18px system-ui;max-width:32em;margin:12vh auto">'
                    b'<h1>Spotirust Links</h1>The browser received the complete test link. '
                    b'You can close this tab.</main>')
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Referrer-Policy", "no-referrer")
            self.send_header("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            delivered.set()

    with ThreadingHTTPServer(("127.0.0.1", 0), Receiver) as server:
        url = f"http://127.0.0.1:{server.server_port}{target}"
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            subprocess.run([exe, "--route-web", url], check=True, timeout=30)
            if not delivered.wait(15):
                raise TimeoutError("No matching browser request reached the local listener")
        finally:
            server.shutdown()
            worker.join()
    print("PASS browser received the exact path and query over loopback")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=Path(__file__).resolve().parents[2] / "dist/Spotirust.exe")
    verify(parser.parse_args().exe.resolve(strict=True))
