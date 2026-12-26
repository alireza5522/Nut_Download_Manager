# Nut Download Manager

Nut is a free, open-source download manager for **Windows x64**. Paste a direct link, send a selection of links from your browser, or schedule a queue for later. Nut can split a file across connections and resume interrupted transfers when the server supports it.

**[Install](#install-on-windows) · [Connect a browser](#connect-a-browser) · [Build from source](#build-from-source) · [Release guide](docs/RELEASING.md) · [MIT license](LICENSE)**

![Nut showing the progress of a local test download, including speed, time remaining and individual connections](docs/progress.png)

## Install on Windows

1. Open **Releases** on the GitHub repository page. Download `Nut-<version>-Windows-x64.zip` under **Assets**. This ZIP includes the app, the native messaging bridge and both browser extensions. The GitHub source archives require compilation.
2. Check the ZIP against `SHA256SUMS.txt` if you want to verify the download. For example, run `Get-FileHash .\Nut-0.3.5-Windows-x64.zip -Algorithm SHA256` in PowerShell and compare the result with the line for that filename.
3. Extract **all** files to a permanent folder that you control, such as `%USERPROFILE%\Apps\Nut`. Keep `Nut.exe`, `nut-bridge.exe` and the `browser` folder together.
4. Launch `Nut.exe` as your regular Windows user. No installer, registration, Rust toolchain or browser extension is needed for desktop downloads.

Nut uses the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). If the runtime is missing, install the Evergreen Runtime for Windows and reopen Nut. The current executables are unsigned. Only run builds from a source you trust.

**Platform support.** The desktop app and browser bridge target 64-bit x86 Windows. There are no native Linux, macOS or Windows ARM64 builds in this release.

## Your first download

1. Copy a direct HTTP or HTTPS file link. Choose **Add URL** or press **Ctrl+V** in Nut.
2. Review the filename and save location. The default destination is your Windows Downloads folder. Select a category or create one with **+**.
3. Choose **Start Download** to begin or **Download Later** to keep it in a queue. Use **Start Queue** to run waiting jobs.
4. Select a job and press **Space** to pause or resume it. Press **Enter** for details or right-click to locate the file in Explorer.

You can also pass a URL from PowerShell. Replace the example address with your file link.

```powershell
.\Nut.exe "https://example.org/file.zip"
```

Nut may contact the server to check a file's name, size and availability before you confirm. Consider this when using one-time links. Closing the main window normally leaves Nut in the notification area. Click the pistachio icon to restore it or use **Tasks → Exit** to quit.

## Connect a browser

This is optional. The extensions send links through a per-user Windows native messaging host. **Both extensions require the desktop application.** Installing one from a standalone ZIP still requires the bridge from the Windows bundle.

### Register the bridge

1. Run the extracted `Nut.exe` once. Check **Options → General** to enable your browser.
2. From the extracted **Windows bundle**, double-click `browser\Connect-Nut.cmd`.
3. Choose the browser and press **C** to connect. Repeat for each browser. This creates a host manifest in `%LOCALAPPDATA%\Nut` and registers it under the current user's registry hive.

### Chrome, Edge and compatible Chromium browsers

1. Open `chrome://extensions` or `edge://extensions` and enable **Developer mode**.
2. Click **Load unpacked** and select `browser\extension` from the Windows bundle. If using `Nut-<version>-Chromium.zip`, extract it first and select its folder containing `manifest.json`.
3. Keep the folder in place. Reload any page that was already open.

### Firefox 140 or newer

1. Go to `about:debugging#/runtime/this-firefox`.
2. Select **Load Temporary Add-on** and choose `browser\firefox\manifest.json` from the extracted Windows bundle or select `Nut-<version>-Firefox.zip`.
3. Grant site access as needed and reload the page. The add-on is unsigned, so repeat the temporary installation after each Firefox restart. Persistent installation in standard Firefox requires [Mozilla signing](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/).

### Send a link

Right-click a direct file link on a normal web page and choose **Download with Nut**. To collect multiple files, select several links and choose **Download selected links with Nut**. Review the selection in the batch dialog, confirm and start the queue.

Use **Options → General** for integration, menus and panels, and **File types** for automatic link handling and site exceptions. Click the extension icon to refresh settings. A **!** badge indicates a problem. Hover over the icon for details.

To disconnect, run `Connect-Nut.cmd` again, select the browser and press **D**, then remove the extension in your browser. See the [browser guide](browser/README.md) for permissions, custom IDs, troubleshooting and other Chromium browsers.

## Features and limits

| Task | How it works |
| --- | --- |
| Resume a large file | Nut verifies byte ranges and the server's file identifier. A changed file or a server without reliable range support can require restarting from zero. |
| Download in batches | Paste one direct URL per line, import a list, or use **Tasks → Add batch download**. A pattern such as `episode*.zip` with 1–10 and two digits generates `episode01.zip` through `episode10.zip`. Review up to 500 links at a time. |
| Schedule transfers | In **Scheduler**, create a queue and choose a date or weekly schedule in local time. Leave Nut running and the computer awake. |
| Control bandwidth | Configure up to 6 simultaneous downloads and 32 connections per file. Use **Downloads → Speed Limiter** for per-file limits and **Scheduler → Download limits** for a shared data allowance. |
| Use multiple networks | **Multi-Network** can split eligible transfers across selected adapters or use a backup connection. It is off by default. Speed gains depend on the server and available paths. |
| Configure a proxy | **Options → Proxy / Socks** supports system, manual and browser-derived routes. HTTPS proxy and SOCKS transfers use Windows `curl.exe`. Send links with different browser proxy routes in separate groups. |
| Organize downloads | Use categories, custom folders, search, sortable columns and TXT or EF2 import and export. |
| Change the interface | **View → Language** offers 39 languages. New profiles start in English. Some translations are machine-assisted. Press **F1** for illustrated help. |

**VPN users.** Selecting a physical network adapter can change the public IP seen by the server. Automatic VPN detection is heuristic. Leave Multi-Network off or restrict it to the required tunnel when routing matters.

Nut handles direct HTTP and HTTPS files. Browser cookies are not transferred. Login-dependent URLs, protected media, `blob:` URLs, HLS, DASH and FTP are outside the current scope. The desktop **Run site grabber** command is unavailable in this version. Use the browser extension to select links on an open page.

## Storage, updates and removal

- Settings and history live in `%LOCALAPPDATA%\Nut\downloads.json`. Partial files normally live in `%LOCALAPPDATA%\Nut\parts`. Keep enough free space for both the parts and the completed file.
- URLs, usernames and paths can appear in plain text. Treat signed URLs, history and exported lists as private. Saved site, proxy and VPN passwords use Windows DPAPI for the current account.
- **Update** by exiting Nut completely, extracting the new bundle and starting the new executable. If the path changes, reconnect the bridge and reload the extension from the new location. Back up the profile before upgrading.
- **Remove** by disconnecting each browser, removing its extension, exiting Nut and deleting the extracted program folder. Delete `%LOCALAPPDATA%\Nut` only if you also want to lose settings, history and unfinished downloads.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| The app does not open | Look in the notification area, exit an older instance and verify that the WebView2 Runtime is installed. |
| A download starts over | The server may reject byte ranges, rotate a signed link or change the file identifier. Try a fresh direct URL. |
| A queue stays idle | Check the local schedule, data limit, paused jobs and whether the selected network adapters are available. |
| A browser link does nothing | Ensure both executables are in one folder, rerun the bridge registration, grant site access and refresh the page. See [browser troubleshooting](browser/README.md#troubleshooting-and-removal). |

## Build from source

Use a Windows x64 development machine with the following tools.

- [Rust](https://rustup.rs/) 1.90 or newer with Cargo and the `x86_64-pc-windows-msvc` toolchain.
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++**, the MSVC x64 compiler and a Windows SDK including `rc.exe`.
- WebView2 Runtime for running the app. PowerShell 5.1 or later for packaging. Node.js and Python are only needed for their respective tests.

Clone the repository using **Code → HTTPS** or extract the GitHub source archive. In PowerShell, open the folder containing `Cargo.toml` and run the following. If Rust is already installed for x64 MSVC, skip the first command.

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc build --locked --release --bins
.\target\release\nut.exe
```

Cargo downloads the dependencies pinned in `Cargo.lock`. The build script embeds the interface, translations, help images and Windows resources. If `CARGO_TARGET_DIR` is configured, use that directory in place of `target` for Cargo outputs. To test browser integration, package the full application and extract the Windows ZIP.

### Build only the extensions

```powershell
.\browser\pack.ps1 -Destination "$PWD\target\extensions"
```

This creates two unpacked folders and two ZIP files under `target\extensions`. The source folder `browser\firefox` contains only a manifest. The packer supplies the shared JavaScript, icons and license.

### Check the code

Run the following on Windows with Rust's `rustfmt` and `clippy` components, Node.js 22+ and Python 3.11+. The browser tests use Node's built-in modules. The UI test requires an interactive desktop, runs a local HTTP server and uses a separate profile under `%LOCALAPPDATA%\NutBuild\qa`.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --release -- -D warnings
cargo test --locked --release
node tests/browser.cjs
cargo build --locked --release --features ui-test --bin nut
python tests/verify_ui.py .\target\release\nut.exe
```

The live multi-network test is skipped by default because it needs two independent Windows adapters and internet access. Keep the `ui-test` build out of releases.

### Package a release

```powershell
.\package.ps1
python tests/verify_release.py
```

Find the Windows ZIP, Chromium ZIP, Firefox ZIP and `SHA256SUMS.txt` in `release\v<version>\`. The package script builds a fresh production target and checks that the two extension versions match Cargo. It does not publish anything.

GitHub links are disabled until a valid repository is configured. Pass `-Repository` with the full GitHub repository URL when packaging, or set `github` in `support.json` next to `Nut.exe` and restart Nut. The GitHub Actions tag workflow fills this in automatically. See [Releasing Nut](docs/RELEASING.md) for tagging, draft releases and platform-specific assets.

## Contributing

Open an issue with your Windows version, Nut version, browser version if applicable, and steps to reproduce the problem. Remove tokens, passwords and private file paths from examples. For a pull request, keep changes focused, include tests where possible and describe how you verified them.

| Path | Contents |
| --- | --- |
| `src/` | Rust transfer engine, queues, network selection, settings and Windows interface |
| `src/bin/nut-bridge.rs` | Native messaging host |
| `ui/` | Local HTML, CSS, JavaScript, translations and help |
| `browser/` | Extensions, native host registration and packaging |
| `tests/` | Browser, desktop UI and packaged release checks |

## License

Copyright © 2026 Nut Download Manager contributors.

The application and browser extensions are available under the [MIT License](LICENSE). Keep the copyright and license notice with redistributed copies or substantial portions. Third-party components retain their [own notices](THIRD_PARTY_NOTICES.txt).
