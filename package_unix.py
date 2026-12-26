#!/usr/bin/env python3
"""Build a native Linux or macOS archive. Run on the target operating system."""
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parent
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]


def stage(base, binary, mac, repository):
    app = base
    if mac:
        contents = base / "Nut.app/Contents"
        app = contents / "MacOS"
        app.mkdir(parents=True)
        info = {
            "CFBundleName": "Nut",
            "CFBundleDisplayName": "Nut Download Manager",
            "CFBundleExecutable": "nut",
            "CFBundleIdentifier": "app.nut.download",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": VERSION,
            "CFBundleVersion": VERSION,
            "NSHighResolutionCapable": True,
            "LSFileQuarantineEnabled": True,
        }
        (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    for name in ("nut", "nut-bridge"):
        shutil.copy2(binary / name, app / name)
        (app / name).chmod(0o755)
    for name in ("LICENSE", "THIRD_PARTY_NOTICES.txt", "README.md", "docs/progress.png", "docs/completion.png",
                 "docs/RELEASING.md", "browser/README.md", "browser/connect.py"):
        (base / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, base / name)
    (base / "browser/connect.py").chmod(0o755)
    config = json.loads((ROOT / "support.json").read_text(encoding="utf-8"))
    if repository:
        if not re.fullmatch(r"https://github\.com/[\w.-]+/[\w.-]+", repository, re.ASCII):
            raise ValueError("Invalid repository URL")
        config["github"] = repository
    resources = base / "Nut.app/Contents/Resources" if mac else base
    resources.mkdir(exist_ok=True)
    (resources / "support.json").write_text(json.dumps(config, indent=2), encoding="utf-8")
    for folder in ("extension", "firefox"):
        manifest = ROOT / "browser" / folder / "manifest.json"
        if json.loads(manifest.read_text(encoding="utf-8"))["version"] != VERSION:
            raise ValueError(f"Update {folder} manifest to {VERSION}")
        dest = base / "browser" / folder
        dest.mkdir()
        shutil.copy2(manifest, dest)
        shutil.copy2(ROOT / "LICENSE", dest)
        for name in ("background.js", "start.js", "panel.js", "nut-16.png", "nut-32.png",
                     "nut-48.png", "nut-128.png"):
            shutil.copy2(ROOT / "browser/extension" / name, dest)
    if mac:
        for name in ("README.md", "browser/README.md"):
            (resources / name).parent.mkdir(exist_ok=True)
            shutil.copy2(ROOT / name, resources / name)


def main():
    if sys.platform not in ("darwin", "linux"):
        sys.exit("Run this script on Linux or macOS. Use package.ps1 on Windows.")
    mac = sys.platform == "darwin"
    arch = {"x86_64": "x64", "arm64": "arm64", "aarch64": "arm64"}[platform.machine()]
    name = f"Nut-{VERSION}-{'macOS' if mac else 'Linux'}-{arch}"
    out = ROOT / "release" / ("v" + VERSION)
    out.mkdir(exist_ok=True, parents=True)
    env = os.environ.copy()
    repo = env.get("GITHUB_REPOSITORY")
    repository = f"https://github.com/{repo}" if repo and env.get("GITHUB_ACTIONS") == "true" else None
    flags = [f"--remap-path-prefix={Path.home()}=/user", f"--remap-path-prefix={ROOT}=/nut"]
    previous = env.get("CARGO_ENCODED_RUSTFLAGS") or "\x1f".join(env.get("RUSTFLAGS", "").split())
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(([previous] if previous else []) + flags)
    subprocess.run(["cargo", "build", "--release", "--locked", "--bins"], cwd=ROOT, env=env, check=True)
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT))
    binary = Path(meta["target_directory"]) / "release"
    with tempfile.TemporaryDirectory() as temp:
        base = Path(temp) / name
        base.mkdir()
        stage(base, binary, mac, repository)
        if mac:
            resources = base / "Nut.app/Contents/Resources"
            # Use a native icon set generated from Nut's existing artwork.
            iconset = Path(temp) / "Nut.iconset"
            iconset.mkdir()
            for size in (16, 32, 128, 256, 512):
                for scale in (1, 2):
                    pixels = size * scale
                    suffix = "@2x" if scale == 2 else ""
                    dest = iconset / f"icon_{size}x{size}{suffix}.png"
                    subprocess.run(["sips", "-z", str(pixels), str(pixels),
                                    str(base / "browser/extension/nut-128.png"), "--out", str(dest)],
                                   check=True, stdout=subprocess.DEVNULL)
            subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(resources / "Nut.icns")], check=True)
            plist = base / "Nut.app/Contents/Info.plist"
            plist.write_bytes(plistlib.dumps(dict(plistlib.loads(plist.read_bytes()), CFBundleIconFile="Nut")))
            subprocess.run(["codesign", "--force", "--sign", "-", str(base / "Nut.app/Contents/MacOS/nut-bridge")], check=True)
            subprocess.run(["codesign", "--force", "--sign", "-", str(base / "Nut.app")], check=True)
            subprocess.run(["codesign", "--verify", "--deep", str(base / "Nut.app")], check=True)
        archive = out / (name + ".tar.gz")
        with tarfile.open(archive, "w:gz") as tar:
            tar.add(base, arcname=name)
        with tarfile.open(archive) as tar:
            prefix = name + ("/Nut.app/Contents/MacOS" if mac else "")
            for exe in ("nut", "nut-bridge"):
                member = tar.getmember(f"{prefix}/{exe}")
                if not member.mode & 0o111:
                    raise ValueError(f"Missing execute permission on {exe}")
                data = tar.extractfile(member).read()
                if not data.startswith(b"\xcf\xfa\xed\xfe" if mac else b"\x7fELF") or b"NUT_SMOKE" in data:
                    raise ValueError(f"Unexpected binary in {exe}")
                cpu = int.from_bytes(data[4:8] if mac else data[18:20], "little")
                expected = ({"x64": 0x01000007, "arm64": 0x0100000C} if mac
                            else {"x64": 62, "arm64": 183})
                if cpu != expected[arch]:
                    raise ValueError(f"Expected {arch} machine code in {exe}")
    print(hashlib.sha256(archive.read_bytes()).hexdigest(), archive)


if __name__ == "__main__":
    main()
