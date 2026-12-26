# Nut Download Manager

Nut is a free, open-source download manager for **Windows, Linux and macOS**. Paste a direct link, send a selection of links from your browser, or schedule a queue for later. Nut can split a file across connections and resume interrupted transfers when the server supports it.

**[Install](#install) · [Connect a browser](#connect-a-browser) · [Build from source](#build-from-source) · [Release guide](docs/RELEASING.md) · [MIT license](LICENSE)**

![Nut showing the progress of a local test download, including speed, time remaining and individual connections](docs/progress.png)

## Install

Open **Releases** on the repository page. Under **Assets**, choose a desktop archive for your operating system and CPU. Each desktop archive contains Nut, the native messaging host, both optional browser extensions and the documentation. The automatic GitHub source archives require compilation.

| Platform | Intel or AMD 64-bit | ARM64 |
| --- | --- | --- |
| Windows | `Windows-x64.zip` | `Windows-arm64.zip` |
| Linux | `Linux-x64.tar.gz` | `Linux-arm64.tar.gz` |
| macOS | `macOS-x64.tar.gz` | `macOS-arm64.tar.gz` (Apple silicon) |

These are filename endings. A full filename looks like `Nut-0.4.0-Windows-x64.zip`. **0.4.0 introduces preview ports for Linux, macOS and Windows ARM64.** Use the assets actually attached to a release. Desktop integration and font rendering can differ across systems. The screenshot above is from Windows.

Check the hash for your filename against `SHA256SUMS.txt`. Use `Get-FileHash .\Nut-0.4.0-Windows-x64.zip -Algorithm SHA256` in PowerShell, `sha256sum` on Linux or `shasum -a 256` on macOS. Run only trusted builds. You can use Nut without an extension.

### Windows

1. Extract the entire ZIP into a permanent folder, such as `%USERPROFILE%\Apps\Nut`. Keep `Nut.exe`, `nut-bridge.exe` and the `browser` folder together.
2. Launch `Nut.exe` as your regular user. These executables are unsigned. If the [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) is missing, install the Evergreen Runtime and reopen Nut.

### Linux

The Linux builds target a graphical desktop with GTK 3, WebKitGTK 4.1, libcurl and libsecret. The automated builds use Ubuntu 24.04. Older distributions may require a local build. On Ubuntu 24.04, install the runtime dependencies and extract the archive as your regular user. Substitute your version and CPU.

```sh
sudo apt install libwebkit2gtk-4.1-0 libcurl4t64 libsecret-1-0 xdg-utils xdg-user-dirs
mkdir -p "$HOME/Applications"
tar -xzf Nut-0.4.0-Linux-x64.tar.gz -C "$HOME/Applications"
cd "$HOME/Applications/Nut-0.4.0-Linux-x64"
./nut
```

An unlocked Secret Service provider is needed for saved passwords. Custom WAV sounds use `paplay` or `aplay`. Desktop actions such as suspend depend on local system permissions.

### macOS

1. Choose `arm64` for Apple silicon or `x64` for Intel. Open the tar archive in Finder and move the extracted folder to a permanent location, such as `~/Applications`.
2. Open `Nut.app`. Keep the adjacent `browser` folder if you want browser integration. The host lives inside `Nut.app/Contents/MacOS`.
3. Preview bundles use an ad hoc signature and have no Apple notarization. If macOS blocks a downloaded bundle, build from the reviewed source using the instructions below.

## Your first download

1. Copy a direct HTTP or HTTPS file link. Choose **Add URL** or press **Ctrl+V** in Nut. On macOS you can also use **Command+V**.
2. Review the filename and save location. The default destination is your Downloads folder. Select a category or create one with **+**.
3. Choose **Start Download** to begin or **Download Later** to keep it in a queue. Use **Start Queue** to run waiting jobs.
4. Select a job and press **Space** to pause or resume it. Press **Enter** for details or right-click to locate the file in your file manager.

You can also pass a URL from PowerShell. Replace the example address with your file link.

```powershell
.\Nut.exe "https://example.org/file.zip"
```

Nut may contact the server to check a file's name, size and availability before you confirm. Consider this when using one-time links. On Linux, use `./nut "https://example.org/file.zip"`. On macOS, run `./Nut.app/Contents/MacOS/nut "https://example.org/file.zip"` from the extracted folder.

Closing the main window leaves Nut running. Restore it from the notification area on Windows, the menu bar or Dock on macOS, or the tray on supported Linux desktops. Without a tray, the Linux window minimizes. Use **Tasks → Exit** to quit.

### When a download finishes

For a single download started immediately, the progress window closes and **Download complete** shows the final size, source URL and actual saved path. **Open** uses your default app. **Open with...** opens the Windows app chooser, a GTK application chooser on Linux or a macOS application picker. **Open folder** shows the saved file in your file manager. **Close** dismisses the window. The small hand button copies the path or lets you drag the path to another application.

![Download complete window for a local test file](docs/completion.png)

Choose **Don't show this dialog again** to change the default for new downloads. Re-enable it under **Options → Downloads → Show download complete dialog**. The completion options for individual transfers and queues still apply. Select a finished download and press **Enter** to reopen its details.

## Connect a browser

This is optional. The extensions send links through a per-user native messaging host. **Both extensions require the desktop application.** Installing one from a standalone ZIP still requires the bridge from a desktop bundle.

### Register the bridge

Open Nut once and check your browser under **Options → General**.

- **Windows** — Double-click `browser\Connect-Nut.cmd`. Choose the browser and press **C** to connect. Repeat for each browser. This creates a host manifest in `%LOCALAPPDATA%\Nut` and registers it under the current user's registry hive.
- **Linux or macOS** — From a terminal in the extracted folder, run `python3 browser/connect.py chrome` or `python3 browser/connect.py firefox`. Repeat for each browser. Use Python 3 and your normal account. The script prints the manifest path. If you moved the app separately, pass `--bridge /Applications/Nut.app/Contents/MacOS/nut-bridge` or the corresponding absolute path.

The script accepts `chrome`, `chromium`, `edge`, `brave`, `vivaldi`, `opera` and `firefox`. A sandboxed browser may block access to external native messaging hosts.

### Chrome, Edge and compatible Chromium browsers

1. Open `chrome://extensions` or `edge://extensions` and enable **Developer mode**.
2. Click **Load unpacked** and select `browser/extension` from the desktop bundle. If using `Nut-<version>-Chromium.zip`, extract it first and select its folder containing `manifest.json`.
3. Keep the folder in place. Reload any page that was already open.

### Firefox 140 or newer

1. Go to `about:debugging#/runtime/this-firefox`.
2. Select **Load Temporary Add-on** and choose `browser/firefox/manifest.json` from the extracted desktop bundle or select `Nut-<version>-Firefox.zip`.
3. Grant site access as needed and reload the page. The add-on is unsigned, so repeat the temporary installation after each Firefox restart. Persistent installation in standard Firefox requires [Mozilla signing](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/).

### Send a link

Right-click a direct file link on a normal web page and choose **Download with Nut**. To collect multiple files, select several links and choose **Download selected links with Nut**. Review the selection in the batch dialog, confirm and start the queue.

Use **Options → General** for integration, menus and panels, and **File types** for automatic link handling and site exceptions. Click the extension icon to refresh settings. A **!** badge indicates a problem. Hover over the icon for details.

To disconnect, run `Connect-Nut.cmd` again on Windows, select the browser and press **D**. On Linux and macOS, run `python3 browser/connect.py chrome --disconnect` with the appropriate browser name. Remove the extension in the browser. See the [browser guide](browser/README.md) for permissions, custom IDs, troubleshooting and other Chromium browsers.

## Features and limits

| Task | How it works |
| --- | --- |
| Resume a large file | Nut verifies byte ranges and the server's file identifier. A changed file or a server without reliable range support can require restarting from zero. |
| Download in batches | Paste one direct URL per line, import a list, or use **Tasks → Add batch download**. A pattern such as `episode*.zip` with 1–10 and two digits generates `episode01.zip` through `episode10.zip`. Review up to 500 links at a time. |
| Schedule transfers | In **Scheduler**, create a queue and choose a date or weekly schedule in local time. Leave Nut running and the computer awake. |
| Control bandwidth | Configure up to 6 simultaneous downloads and 32 connections per file. Use **Downloads → Speed Limiter** for per-file limits and **Scheduler → Download limits** for a shared data allowance. |
| Use multiple networks | **Multi-Network** can split eligible transfers across selected adapters or use a backup connection. It is off by default. Speed gains depend on the server and available paths. |
| Configure a proxy | **Options → Proxy / Socks** supports system, manual and browser-derived routes. Windows uses WinHTTP and `curl.exe` for selected proxy types. Linux and macOS use libcurl. System mode on these platforms reads proxy environment variables. Use a fixed proxy for networks that require a PAC script. Send links with different browser proxy routes in separate groups. |
| Organize downloads | Use categories, custom folders, search, sortable columns and TXT or EF2 import and export. |
| Change the interface | **View → Language** offers 39 languages. New profiles start in English. Some translations are machine-assisted. Press **F1** for illustrated help. |

**VPN users.** Selecting a physical network adapter can change the public IP seen by the server. Automatic VPN detection is heuristic. Leave Multi-Network off or restrict it to the required tunnel when routing matters.

Nut handles direct HTTP and HTTPS files. Browser cookies are not transferred. Login-dependent URLs, protected media, `blob:` URLs, HLS, DASH and FTP are outside the current scope. The desktop **Run site grabber** command is unavailable in this version. Use the browser extension to select links on an open page.

### Desktop differences

The main window, forms, progress views, translations and help use the same local HTML, CSS and JavaScript. Nut uses WebView2 on Windows, WebKitGTK on Linux and WKWebView on macOS. Secondary WebKit windows are created on demand. The Rust engine streams transfers to disk using bounded buffers. No browser server or JavaScript package installation is required.

- Manage dial-up and VPN connections through the OS on Linux and macOS. Windows RAS commands, forcing applications to close and PAC evaluation are Windows-specific. The existing help includes Windows examples.
- Linux and macOS minimize individual progress windows and use the server timestamp as the file modification time when requested. Native dialogs, fonts, shortcuts and file icons follow the system.
- Minimize-to-tray, clipboard monitoring, keeping windows above others and network binding depend on the desktop environment and permissions. Some Wayland compositors restrict those features.

## Storage, updates and removal

| System | Default profile | Saved passwords |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%\Nut` | Windows DPAPI |
| Linux | `$XDG_DATA_HOME/nut` or `~/.local/share/nut` | Secret Service |
| macOS | `~/Library/Application Support/Nut` | Keychain |


- Settings and history live in `downloads.json` in your profile. Partial files normally live in its `parts` folder. Keep enough free space for both the parts and the completed file.
- URLs, usernames and paths can appear in plain text. Treat signed URLs, history and exported lists as private. The profile is specific to the current account and platform. Stored credentials cannot be transferred by copying the profile.
- **Update** by exiting Nut completely, extracting the new bundle and starting the new executable. If the path changes, reconnect the bridge and reload the extension from the new location. Back up the profile before upgrading.
- **Remove** by disabling launch at login, disconnecting each browser, removing its extension, exiting Nut and deleting the extracted program folder. Delete the profile folder only if you also want to lose settings, history and unfinished downloads.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| The app does not open | Check the tray, Dock or window list. Exit older instances and verify the runtime requirements for your OS. On Linux, run `./nut` from a terminal to see startup errors. |
| A download starts over | The server may reject byte ranges, rotate a signed link or change the file identifier. Try a fresh direct URL. |
| A queue stays idle | Check the local schedule, data limit, paused jobs and whether the selected network adapters are available. |
| A browser link does nothing | Ensure both executables are in one folder, rerun the bridge registration, grant site access and refresh the page. See [browser troubleshooting](browser/README.md#troubleshooting-and-removal). |

## Build from source

Clone the repository with **Code → HTTPS** or extract the GitHub source archive. Install [Rust](https://rustup.rs/) 1.90 or later with Cargo. Open a terminal in the folder containing `Cargo.toml`. Use the native Rust toolchain for the target OS and CPU. The build script embeds the interface, translations and help. Cargo uses the dependency versions in `Cargo.lock`.

### Windows build

Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++**, the matching MSVC compiler and a Windows SDK including `rc.exe`. Use `x86_64-pc-windows-msvc` or `aarch64-pc-windows-msvc` and install WebView2. PowerShell 5.1 or later is required for packaging.

```powershell
cargo build --locked --release --bins
.\target\release\nut.exe
```

### Linux build

Install a C compiler and the development packages. For Ubuntu 24.04 use the following commands.

```sh
sudo apt update
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libcurl4-openssl-dev libsecret-1-dev xdg-utils xdg-user-dirs
cargo build --locked --release --bins
./target/release/nut
```

### macOS build

Install the Xcode Command Line Tools with `xcode-select --install` if necessary. The app links to Cocoa, WebKit, Security and the system libcurl.

```sh
cargo build --locked --release --bins
./target/release/nut
```

Use `python3 package_unix.py` to build a complete Linux folder or macOS application bundle in a tar archive. Extract it before connecting the browser. For local development, `python3 browser/connect.py chrome --bridge "$PWD/target/release/nut-bridge"` registers the compiled bridge directly. Adjust the paths if you set `CARGO_TARGET_DIR`.

### Build only the extensions

```powershell
.\browser\pack.ps1 -Destination "$PWD\target\extensions"
```

On Windows, this creates two unpacked folders and two ZIP files under `target\extensions`. The source folder `browser\firefox` contains only a manifest. The packer supplies the shared JavaScript, icons and license. Linux and macOS bundles also contain both complete extension folders under `browser/`.

### Check the code

Run the following on Windows with Rust's `rustfmt` and `clippy` components, Node.js 22+ and Python 3.11+. The browser tests use Node's built-in modules. The UI test requires an interactive desktop, runs a local HTTP server and uses a separate profile under `%LOCALAPPDATA%\NutBuild\qa`.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --release -- -D warnings
cargo test --locked --release
node tests/browser.cjs
cargo build --locked --release --features ui-test --bin nut
python tests/verify_ui.py .\target\release\nut.exe
$env:NUT_TEST_COMPLETION = '1'
python tests/verify_ui.py .\target\release\nut.exe
$env:NUT_TEST_COMPLETION = $null
```

To measure idle memory on Windows, install the optional Python package `psutil` and run `python tests/profile_windows.py .\target\release\nut.exe` against the UI test build. The script samples private resident memory for Nut and its WebView2 children with the main window visible and minimized to the tray. Use the same runtime and a fresh profile when comparing builds.

On Linux and macOS, run the same Rust and Node checks. Use Python 3.11+ for the packaging tests and the following native WebKit test. It uses a temporary profile, a loopback server and a test file. It checks both a command-line URL and a native messaging request sent through the bridge.

```sh
python3 tests/verify_unix.py
cargo build --locked --release --features ui-test --bins
python3 tests/verify_webkit.py target/release/nut
```

The live multi-network test is skipped by default because it needs two independent adapters and internet access. Keep the `ui-test` build out of releases.

### Package a release

```powershell
.\package.ps1
python tests/verify_release.py
```

For Windows ARM64, pass `-Architecture arm64` to the script and `arm64` to the verifier. Find the Windows ZIP, Chromium ZIP, Firefox ZIP and `SHA256SUMS.txt` in `release\v<version>\`. The package script builds a fresh production target and checks that the two extension versions match Cargo. It does not publish anything.

On Linux and macOS run `python3 package_unix.py` with Python 3.11+ on the target machine. It writes the platform archive to `release/v<version>/` and prints its SHA-256 digest.

GitHub links are disabled until a valid repository is configured. Pass `-Repository` with the full GitHub repository URL when packaging, or set `github` in `support.json` next to `Nut.exe` and restart Nut. The GitHub Actions tag workflow fills this in automatically. See [Releasing Nut](docs/RELEASING.md) for tagging, draft releases and platform-specific assets.

## Contributing

Open an issue with your OS, CPU architecture, Nut version, browser version if applicable, and steps to reproduce the problem. Remove tokens, passwords and private file paths from examples. For a pull request, keep changes focused, include tests where possible and describe how you verified them.

| Path | Contents |
| --- | --- |
| `src/` | Rust transfer engine, queues, network selection, settings and platform integrations |
| `native/` | GTK, Cocoa, WebKit and libcurl bindings |
| `src/bin/nut-bridge.rs` | Native messaging host |
| `ui/` | Local HTML, CSS, JavaScript, translations and help |
| `browser/` | Extensions, native host registration and packaging |
| `tests/` | Browser, desktop UI and packaged release checks |

## License

Copyright © 2026 Nut Download Manager contributors.

The application and browser extensions are available under the [MIT License](LICENSE). Keep the copyright and license notice with redistributed copies or substantial portions. Third-party components retain their [own notices](THIRD_PARTY_NOTICES.txt).
