# Nut browser integration

The extensions send direct HTTP and HTTPS links to Nut Download Manager on Windows, Linux and macOS. Each desktop archive includes both extensions and the required native messaging host (`nut-bridge.exe` on Windows, `nut-bridge` on Linux and macOS). You can also download them separately to update an existing installation.

## 1. Connect the desktop app

### Windows

1. Extract the Windows ZIP into a permanent folder. Keep `Nut.exe`, `nut-bridge.exe` and the `browser` folder together.
2. Launch `Nut.exe` once as your normal Windows user. In **Options → General**, check that integration is enabled for your browser.
3. Double-click `browser\Connect-Nut.cmd`. Choose your browser, then press **C**. Repeat for each browser you use.

This registers a native messaging host named `app.nut.download` for the current Windows user. It writes `%LOCALAPPDATA%\Nut\bridge-<browser>.json` and sets the default value of the browser's `NativeMessagingHosts\app.nut.download` key under `HKEY_CURRENT_USER\Software`. The host points to the exact path of `nut-bridge.exe`. Repeat this step after moving the app.

### Linux and macOS

Extract the native archive. Open Nut and enable your browser in **Options → General**. From the extracted folder, use Python 3 to register the browser for the current user. Avoid `sudo`. Run one command per browser.

```sh
python3 browser/connect.py chrome
python3 browser/connect.py firefox
```

Other accepted names are `edge`, `brave`, `chromium`, `vivaldi` and `opera`. The script prints the location of `app.nut.download.json`. It writes the absolute path of the bridge and restricts access to the matching extension ID. A Linux Chrome manifest normally lives in `~/.config/google-chrome/NativeMessagingHosts/`. Linux Firefox uses `~/.mozilla/native-messaging-hosts/`. On macOS, the browser folders are under `~/Library/Application Support/`.

Keep the browser folder in place. If you move the macOS app separately, specify its new path when connecting and disconnecting.

```sh
python3 browser/connect.py chrome --bridge /Applications/Nut.app/Contents/MacOS/nut-bridge
```

## 2. Load an extension

### Chrome, Edge and other Chromium browsers

1. Visit `chrome://extensions` in Chrome or `edge://extensions` in Edge. For another Chromium browser, open its extensions manager.
2. Enable **Developer mode**, select **Load unpacked** and choose `browser/extension` from the extracted desktop bundle. For a standalone Chromium ZIP, extract it first and select the folder containing `manifest.json`.
3. Keep the unpacked folder in place. After updating its files, use **Reload** in the extensions manager.

The expected extension ID is `lhpojfgmhohejeeeadbdmbicphlkahcf`. If a custom build uses another ID, verify the extension's origin first. From the extracted Windows folder, substitute the trusted 32-letter ID and the correct browser name in this example.

```powershell
.\browser\connect.ps1 -Browser Chrome -Id 'lhpojfgmhohejeeeadbdmbicphlkahcf'
```

The Windows connection script offers Chrome, Edge, Brave, Chromium, Vivaldi and Opera. Support depends on how each browser handles native messaging. Some variants use Chrome's registry location.

### Firefox 140 or newer

1. Open `about:debugging#/runtime/this-firefox`.
2. Click **Load Temporary Add-on** and select `browser/firefox/manifest.json` from the **extracted desktop bundle** or the standalone Firefox ZIP.
3. Grant site access where needed. Reload the temporary add-on after restarting Firefox.

The supplied build is unsigned. Permanent installation in standard Firefox requires Mozilla signing. The Firefox folder in the **source tree** contains only its manifest. Build the extension first as described below.

## 3. Check the connection

Reload a normal web page and right-click a direct file link. Choose **Download with Nut**. A download dialog should open. Review the destination and either start or cancel the download. Nut may request file metadata before you confirm, so avoid one-time links for testing.

Select several links and choose **Download selected links with Nut** to open the batch dialog. Check the files you want, confirm, then start the queue. Press **Esc** to dismiss the selection panel. Each message is limited to 500 URLs and 29,000 encoded bytes. Links with different proxy routes must be sent separately.

In Nut, use **Options → General** for integration, menus, key combinations and panels. Use **File types** for extensions and site exceptions. Click the browser toolbar icon to refresh settings, then reload the page.

## What the permissions do

| Permission | Purpose |
| --- | --- |
| HTTP and HTTPS site access | Detect direct links, selections and supported media on permitted pages. |
| Context menus | Offer single-link and batch actions. |
| Active tab and scripting | Read selected links or refresh the panel on the active page. |
| Proxy | Read routing settings when browser proxy support is enabled. The extension leaves the settings unchanged. |
| Native messaging | Exchange options, selected URLs and relevant proxy details with the local bridge. |

The extension does not forward browser cookies, saved passwords or full page contents to Nut. URLs may contain private tokens. Files that need a browser login, protected streams, `blob:` URLs and browser-internal pages may be unavailable.

## Troubleshooting and removal

- **An exclamation mark appears on the icon.** Hover over it for the error. Check the browser selection, the extension ID and the location of both executables. Run the connection script again from the extracted bundle.
- **No menu or panel appears.** Check site access, integration settings and file type exceptions. Reload the page. A browser policy may restrict unpacked extensions or native messaging.
- **The script is blocked.** Check the download source, compare the published SHA-256 digest and inspect the scripts. If Windows flagged a trusted download, use the ZIP's **Properties → Unblock** option if available, then extract again. Respect any policy set by your administrator.
- **Linux or macOS cannot reach the host.** Check that the host manifest points to an executable `nut-bridge` next to `nut` and that the browser can access both files. A sandboxed browser package may require a desktop portal or block external hosts. Store, managed and custom builds can have different extension IDs.
- **Disconnect.** On Windows run `Connect-Nut.cmd`, select the browser and press **D**. On Linux and macOS use `python3 browser/connect.py chrome --disconnect` with the registered browser and bridge path. Repeat for each connected browser, then remove the extension in the browser.

## For developers

On Linux or macOS, run `python3 package_unix.py` from the repository root and extract the archive to get both complete extension folders. For a source build, register the host with `python3 browser/connect.py firefox --bridge "$PWD/target/release/nut-bridge"` after building both binaries. Run `node tests/browser.cjs` for the browser checks.

Run the following in PowerShell from the repository root to package just the extensions. Use a fresh output directory.

```powershell
.\browser\pack.ps1 -Destination "$PWD\target\extensions"
node tests/browser.cjs
```

The output includes `extension\`, `firefox\`, `Nut-Chromium.zip` and `Nut-Firefox.zip`. The implementation and icons are shared under `browser/extension/`. The packer selects each browser's manifest and includes the MIT license. To test the full native messaging path, run `.\package.ps1` and extract the Windows ZIP.

[Chrome developer guide](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world) · [Temporary installation in Firefox](https://extensionworkshop.com/documentation/develop/temporary-installation-in-firefox/) · [Mozilla signing](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/)
