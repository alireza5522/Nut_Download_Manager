"""Verify the native WebKit UI, Rust message bridge, probe and download together."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import struct
import time
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

DATA = bytes(range(256)) * 8192


class Site(BaseHTTPRequestHandler):
    def do_GET(self):
        span = self.headers.get("Range")
        start, end = map(int, span[6:].split("-")) if span else (0, len(DATA)-1)
        self.send_response(206 if span else 200)
        if span:
            self.send_header("Content-Range", f"bytes {start}-{end}/{len(DATA)}")
        self.send_header("ETag", '"sample"')
        self.send_header("Content-Length", str(end-start+1))
        self.end_headers()
        self.wfile.write(DATA[start:end+1])


def message(bridge, env, request):
    payload = json.dumps(request).encode()
    data = subprocess.run([bridge], env=env, input=struct.pack("<I", len(payload)) + payload,
                          stdout=subprocess.PIPE, timeout=10, check=True).stdout
    assert len(data) == 4 + struct.unpack("<I", data[:4])[0]
    return json.loads(data[4:])


def run(site, browser):
    url = f"http://127.0.0.1:{site.server_port}/sample.zip"
    app = Path(sys.argv[1]).resolve()
    bridge = app.with_name("nut-bridge")
    with tempfile.TemporaryDirectory(dir="/tmp") as home:
        env = dict(os.environ, HOME=home, XDG_DATA_HOME=home, NUT_SMOKE="1")
        args = [app] if browser else [app, url]
        with subprocess.Popen(args, env=env, stdout=subprocess.PIPE, text=True) as proc:
            try:
                if browser:
                    for _ in range(150):
                        if list(Path(home).rglob("browser-options.json")) or proc.poll() is not None:
                            break
                        time.sleep(0.1)
                    assert message(bridge, env, {"options": True})["chrome"] is True
                    assert message(bridge, env, {"url": url})["accepted"] is True
                output, _ = proc.communicate(timeout=70)
                print(output)
                assert proc.returncode == 0 and 'NUT-SMOKE "PASS"' in output
            finally:
                if proc.poll() is None:
                    proc.kill()
        files = list(Path(home).rglob("sample.zip"))
        assert len(files) == 1 and files[0].read_bytes() == DATA


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Site) as site:
        threading.Thread(target=site.serve_forever, daemon=True).start()
        try:
            run(site, browser=False)
            run(site, browser=True)
        finally:
            site.shutdown()
