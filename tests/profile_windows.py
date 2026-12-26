"""Optional Windows idle memory measurement. Requires psutil and a ui-test build."""
import os
from pathlib import Path
import secrets
from statistics import median
import subprocess
import sys
import time

import psutil


def main():
    executable = Path(sys.argv[1]).resolve()
    if sys.platform != "win32" or b"NUT_TEST_IDLE" not in executable.read_bytes():
        raise SystemExit("Pass a Windows build compiled with --features ui-test.")
    home = Path(os.environ["LOCALAPPDATA"]) / "NutBuild" / "qa"
    while True:
        port = str(10000 + secrets.randbelow(55000))
        profile = home / ("verify-" + port)
        if not profile.exists():
            break
    log = profile / "verify.log"
    env = dict(os.environ, NUT_TEST_IDLE="1", NUT_UI_VERIFY=port)
    start = time.monotonic()
    stage, since = None, start
    samples = {"idle": [], "minimized": []}
    with subprocess.Popen([executable], env=env) as app:
        try:
            root = psutil.Process(app.pid)
            while app.poll() is None:
                time.sleep(0.5)
                now = time.monotonic()
                if now - start > 55:
                    raise RuntimeError("UI test did not exit")
                if not log.exists():
                    continue
                text = log.read_text(encoding="utf-8")
                state = next((name for name in reversed(samples) if f'"{name}"' in text), None)
                if state != stage:
                    stage, since = state, now
                if not stage or now - since < 3:
                    continue
                try:
                    processes = [root, *root.children(recursive=True)]
                    sizes = [proc.memory_full_info().uss / (1024 ** 2) for proc in processes]
                    samples[stage].append((sizes[0], sum(sizes)))
                except psutil.NoSuchProcess:
                    continue
        finally:
            if app.poll() is None:
                app.kill()
    assert app.returncode == 0
    for stage, rows in samples.items():
        assert len(rows) >= 3, stage
        core, tree = zip(*rows)
        print(f"{stage} ({len(rows)} samples), median private resident memory in MiB")
        print(f"  nut.exe {median(core):.1f}, including WebView2 {median(tree):.1f}")


if __name__ == "__main__":
    main()
