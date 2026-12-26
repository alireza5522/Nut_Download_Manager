"""Exercise both package layouts and host registration using a private fake home."""
import base64
import hashlib
import json
import os
from pathlib import Path
import plistlib
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import package_unix as package
from browser import connect


class Bundle(unittest.TestCase):
    def test_native_messaging(self):
        for mac in (False, True):
            with self.subTest(mac=mac), tempfile.TemporaryDirectory() as temp:
                home = Path(temp)
                binary, base = home / "build", home / "Nut portable"
                binary.mkdir()
                base.mkdir()
                for exe in ("nut", "nut-bridge"):
                    (binary / exe).write_bytes(b"fixture")
                repo = "https://github.com/example/nut"
                package.stage(base, binary, mac, repo)
                contents = base / "Nut.app/Contents"
                bridge = (contents / "MacOS" if mac else base) / "nut-bridge"
                resources = contents / "Resources" if mac else base
                if mac:
                    info = plistlib.loads((contents / "Info.plist").read_bytes())
                    self.assertEqual(info["CFBundleShortVersionString"], package.VERSION)
                    self.assertEqual(info["CFBundleExecutable"], "nut")
                self.assertEqual(json.loads((resources / "support.json").read_bytes())["github"], repo)
                for file in ("browser/README.md", "README.md"):
                    self.assertTrue((resources / file).is_file())
                for browser, folder in (("chrome", "extension"), ("firefox", "firefox")):
                    with patch.dict(os.environ, XDG_CONFIG_HOME=""):
                        path = connect.destination(browser, home, mac)
                    if browser == "firefox":
                        rel = "Library/Application Support/Mozilla/NativeMessagingHosts" if mac else ".mozilla/native-messaging-hosts"
                    else:
                        rel = "Library/Application Support/Google/Chrome/NativeMessagingHosts" if mac else ".config/google-chrome/NativeMessagingHosts"
                    self.assertEqual(path, home / rel / "app.nut.download.json")
                    connect.connect(browser, bridge, path, False)
                    host = json.loads(path.read_bytes())
                    self.assertEqual(host["path"], str(bridge))
                    extension = base / "browser" / folder
                    manifest = json.loads((extension / "manifest.json").read_bytes())
                    self.assertEqual(manifest["version"], package.VERSION)
                    for file in ("LICENSE", "panel.js", "start.js", "background.js", *manifest["icons"].values()):
                        self.assertTrue((extension / file).is_file())
                    if browser == "firefox":
                        self.assertEqual(host["allowed_extensions"], [manifest["browser_specific_settings"]["gecko"]["id"]])
                    else:
                        digest = hashlib.sha256(base64.b64decode(manifest["key"])).hexdigest()[:32]
                        ident = "".join(chr(97 + int(d, 16)) for d in digest)
                        self.assertEqual(host["allowed_origins"], [f"chrome-extension://{ident}/"])
                    with self.assertRaises(ValueError):
                        connect.connect(browser, binary / "nut-bridge", path, True)
                    self.assertTrue(path.exists())
                    connect.connect(browser, bridge, path, True)
                    self.assertFalse(path.exists())
                    path.write_text('{"name": "another.app"}', encoding="utf-8")
                    with self.assertRaises(ValueError):
                        connect.connect(browser, bridge, path, False)
                    self.assertEqual(json.loads(path.read_bytes())["name"], "another.app")

    def test_missing_bridge(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "host.json"
            with self.assertRaises(ValueError):
                connect.connect("chrome", Path(temp) / "nut-bridge", path, False)
            self.assertFalse(path.exists())


if __name__ == "__main__":
    unittest.main()
