"""Inspect the Windows and browser release ZIPs without registering a host."""
import base64
import hashlib
import json
import os
from pathlib import Path
import struct
import sys
import tomllib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
OUT = ROOT / "release" / f"v{VERSION}"
PREFIX = f"Nut-{VERSION}-"
ARCH = sys.argv[1] if len(sys.argv) > 1 else "x64"
MACHINE = {"x64": 0x8664, "arm64": 0xAA64}[ARCH]
EXTENSIONS = {"Chromium": "extension", "Firefox": "firefox"}


def check(condition, message):
    if not condition:
        raise ValueError(message)


def verify_binary(data, name):
    check(data[:2] == b"MZ", f"Missing executable header in {name}")
    offset = struct.unpack_from("<I", data, 60)[0]
    check(data[offset:offset + 6] == b"PE\0\0" + struct.pack("<H", MACHINE), f"Expected {ARCH} PE in {name}")
    for path in (os.getenv("USERPROFILE"), str(ROOT)):
        if path:
            for encoding in ("utf-8", "utf-16le"):
                check(path.lower().encode(encoding) not in data.lower(), f"Local path in {name}")
    check(b"NUT_UI_VERIFY" not in data, f"UI test build in {name}")


def verify_extension(app, family, folder):
    prefix = f"browser/{folder}/"
    with ZipFile(OUT / f"{PREFIX}{family}.zip") as ext:
        manifest = json.loads(ext.read("manifest.json"))
        check(manifest["version"] == VERSION, f"{family} version mismatch")
        if family == "Chromium":
            digest = hashlib.sha256(base64.b64decode(manifest["key"])).hexdigest()[:32]
            identifier = "".join(chr(97 + int(d, 16)) for d in digest)
            check(identifier.encode() in app.read("browser/connect.ps1"), "Chromium ID mismatch")
        else:
            identifier = manifest["browser_specific_settings"]["gecko"]["id"]
            check(identifier.encode() in app.read("browser/connect.ps1"), "Firefox ID mismatch")
        files = {"LICENSE", "manifest.json", "background.js", "start.js", "panel.js"}
        files.update(manifest["icons"].values())
        check(set(ext.namelist()) == files and len(ext.namelist()) == len(files), family)
        for file in files:
            check(ext.read(file) == app.read(prefix + file), f"{family} differs in {file}")
        check(ext.read("LICENSE") == (ROOT / "LICENSE").read_bytes(), family)
        return {prefix + file for file in files}


def main():
    hashes = []
    for family in [f"Windows-{ARCH}", *EXTENSIONS]:
        path = OUT / f"{PREFIX}{family}.zip"
        hashes.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
    check(hashes == (OUT / "SHA256SUMS.txt").read_text(encoding="ascii").splitlines(),
          "SHA-256 list differs from the archives")
    with ZipFile(OUT / f"{PREFIX}Windows-{ARCH}.zip") as app:
        check(app.testzip() is None, "Damaged Windows ZIP")
        files = {"LICENSE", "README.md", "THIRD_PARTY_NOTICES.txt", "docs/progress.png", "docs/completion.png",
                 "docs/RELEASING.md", "browser/README.md", "browser/Connect-Nut.cmd",
                 "browser/connect.ps1"}
        for file in files:
            check(app.read(file) == (ROOT / file).read_bytes(), f"Outdated {file}")
        for family, folder in EXTENSIONS.items():
            files.update(verify_extension(app, family, folder))
        for binary in ["Nut.exe", "nut-bridge.exe"]:
            verify_binary(app.read(binary), binary)
            files.add(binary)
        config = json.loads(app.read("support.json"))
        check(isinstance(config["donations"], list), "Invalid donation settings")
        if os.getenv("GITHUB_ACTIONS") == "true":
            check(config["github"] == "https://github.com/" + os.environ["GITHUB_REPOSITORY"],
                  "Repository URL mismatch")
        files.add("support.json")
        check(set(app.namelist()) == files and len(app.namelist()) == len(files),
              "Unexpected Windows ZIP contents")
    print(f"Verified Nut {VERSION} for Windows {ARCH}, Chromium and Firefox, including SHA-256 digests.")


if __name__ == "__main__":
    main()
