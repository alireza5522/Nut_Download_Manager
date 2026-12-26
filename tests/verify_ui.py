"""Run with the path to a --features ui-test build. Uses only synthetic loopback downloads."""
import os
import json
import re
import sys
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path

class Site(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_GET(self):
        if self.path=="/episode00.zip":self.send_error(404);return
        completion = self.path in ("/first.zip", "/second.zip")
        size = 32644 if completion else 16*1024*1024
        header=self.headers.get("Range","")
        match=re.fullmatch(r"bytes=(\d+)-(\d+)",header)
        start,end=map(int,match.groups()) if match else (0,size-1)
        self.send_response(206 if match else 200)
        if match:self.send_header("Content-Range",f"bytes {start}-{end}/{size}")
        self.send_header("Content-Length",str(end-start+1))
        self.send_header("Content-Type","text/html" if self.path.endswith(".html") else "application/octet-stream")
        self.send_header("ETag",'"nutfixture"')
        self.end_headers()
        try:
            while start<=end:
                n=min(8192,end-start+1)
                self.wfile.write(bytes(n))
                start+=n
                time.sleep(.5 if completion else .045)
        except OSError:pass

with ThreadingHTTPServer(("127.0.0.1",0),Site) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    port=str(server.server_port)
    path=Path(os.environ["LOCALAPPDATA"])/"NutBuild"/"qa"/("verify-"+port)
    print(path,flush=True)
    assert not path.exists()
    proc=subprocess.Popen([sys.argv[1]],env=dict(os.environ,NUT_UI_VERIFY=port))
    try:
        proc.wait(timeout=155)
    finally:
        server.shutdown()
        if proc.poll() is None:proc.kill()
        log=(path/"verify.log").read_text(encoding="utf-8")
        print(log)
        assert 'enabled=true "PASS"' in log and "ERROR" not in log and "FAIL" not in log
        if 'NUT_TEST_COMPLETION' in os.environ:
            assert log.count('PROGRESS CLOSED') == 3 and log.count('"complete" rendering') == 1
            db = json.loads((path / "downloads.json").read_bytes())
            assert db["settings"]["display"]["options"]["showComplete"] is False
            assert len(db["jobs"]) == 2 and all(j["state"] == "finished" for j in db["jobs"])
            assert [j["completion"]["dialog"] for j in db["jobs"]] == [True, False]
        else:
            assert "tray=true hidden=true" in log and "RESTORED" in log and "TRAY EXIT" in log
            if 'NUT_TEST_TRAY' not in os.environ: assert '"settings" enabled=false' in log and '"add" enabled=false' in log
