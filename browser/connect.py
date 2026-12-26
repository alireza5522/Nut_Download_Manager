#!/usr/bin/env python3
"""Install or remove the current user's Nut native messaging manifest."""
import argparse
import json
import os
from pathlib import Path
import sys
from tempfile import NamedTemporaryFile

NAME = "app.nut.download"
CHROME_ID = "lhpojfgmhohejeeeadbdmbicphlkahcf"
FIREFOX_ID = "integration@nut-download-manager.local"
BROWSERS = {
    "chrome": ("google-chrome", "Google/Chrome"),
    "chromium": ("chromium", "Chromium"),
    "brave": ("BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser"),
    "edge": ("microsoft-edge", "Microsoft Edge"),
    "vivaldi": ("vivaldi", "Vivaldi"),
    "opera": ("opera", "com.operasoftware.Opera"),
    "firefox": (".mozilla/native-messaging-hosts", "Mozilla/NativeMessagingHosts"),
}


def destination(browser, home, mac):
    directory = BROWSERS[browser][int(mac)]
    base = home / "Library/Application Support" if mac else home
    if browser == "firefox":
        return base / directory / (NAME + ".json")
    if not mac:
        config = Path(os.environ.get("XDG_CONFIG_HOME", ""))
        base = config if config.is_absolute() else home / ".config"
    return base / directory / "NativeMessagingHosts" / (NAME + ".json")


def connect(browser, bridge, path, remove):
    manifest = {"name": NAME, "description": "Nut link receiver", "path": str(bridge), "type": "stdio"}
    if browser == "firefox":
        manifest["allowed_extensions"] = [FIREFOX_ID]
    else:
        manifest["allowed_origins"] = [f"chrome-extension://{CHROME_ID}/"]
    if path.exists():
        prev = json.loads(path.read_text(encoding="utf-8"))
        if prev.get("name") != NAME or Path(prev.get("path", "")).name != "nut-bridge":
            raise ValueError(f"Unrecognized manifest at {path}")
        if remove:
            if prev["path"] != str(bridge):
                raise ValueError("This browser is connected to a different copy of Nut")
            path.unlink()
    if remove:
        return
    for program in (bridge, bridge.with_name("nut")):
        if not program.is_file() or not os.access(program, os.X_OK):
            raise ValueError(f"Missing executable: {program}")
    path.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile("w", dir=path.parent, encoding="utf-8", delete=False) as out:
        json.dump(manifest, out, indent=2)
    os.replace(out.name, path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("browser", choices=BROWSERS)
    parser.add_argument("--disconnect", action="store_true")
    parser.add_argument("--bridge", type=Path, help="Override the native host path for a source build")
    args = parser.parse_args()
    if sys.platform not in ("linux", "darwin"):
        parser.error("Use Connect-Nut.cmd on Windows")
    mac = sys.platform == "darwin"
    base = Path(__file__).resolve().parents[1]
    if mac:
        base /= "Nut.app/Contents/MacOS"
    program = (args.bridge or base / "nut-bridge").resolve()
    target = destination(args.browser, Path.home(), mac)
    connect(args.browser, program, target, args.disconnect)
    print("Disconnected" if args.disconnect else "Connected", args.browser, target)
