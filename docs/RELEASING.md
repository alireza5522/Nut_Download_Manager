# Releasing Nut Download Manager

Use one tag for each source version. Attach separate archives for each operating system and CPU to the same GitHub release. The app, bridge, Chromium extension and Firefox extension share the same numeric version. Generated bundles stay under the ignored `release/` directory.

## First push

Create an empty GitHub repository. From the project root, replace `OWNER` with your account or organization. Use your actual repository name.

```sh
git status
git remote add origin https://github.com/OWNER/Nut_Download_Manager.git
git push -u origin main
```

## Check the desktop builds before tagging

Open **Actions → Desktop checks and release**. A push to `main` runs the build matrix. You can also choose **Run workflow** to check a branch without publishing. Inspect the logs for every target.

| Target | Runner | Desktop asset for 0.4.0 |
| --- | --- | --- |
| Windows x64 | `windows-latest` | `Nut-0.4.0-Windows-x64.zip` |
| Windows ARM64 | `windows-11-arm` | `Nut-0.4.0-Windows-arm64.zip` |
| Linux x64 | `ubuntu-24.04` | `Nut-0.4.0-Linux-x64.tar.gz` |
| Linux ARM64 | `ubuntu-24.04-arm` | `Nut-0.4.0-Linux-arm64.tar.gz` |
| macOS Intel | `macos-15-intel` | `Nut-0.4.0-macOS-x64.tar.gz` |
| macOS Apple silicon | `macos-15` | `Nut-0.4.0-macOS-arm64.tar.gz` |

Hosted runner availability depends on the repository and plan. For each non-PR run the workflow retains successful build artifacts for seven days. Extract the GitHub Actions artifact wrapper to access the actual archives. The Windows x64 job also supplies `Nut-0.4.0-Chromium.zip` and `Nut-0.4.0-Firefox.zip`. The extensions are shared across desktop platforms.

The Linux and macOS jobs run WebKit against a loopback server and check the downloaded bytes. On a real desktop also exercise the clipboard, drag and drop, file dialogs, tray or Dock restore, pause and resume, schedules, password storage and browser handoff. Test multiple independent network adapters where available. Confirm that quitting closes the app and that the browser host can be disconnected. Test on a clean user account before advertising a new platform as stable.

## Create a draft from a tag

Enable GitHub Actions and allow the release job to write repository contents. Once the release commit has passed the checks, run the following at that exact commit.

```sh
git tag -a v0.4.0 -m "Nut Download Manager 0.4.0"
git push origin v0.4.0
```

The workflow checks the tag against Cargo, sets the GitHub URL in the packaged `support.json`, builds the target matrix and verifies the eight filenames. After all jobs succeed it creates `SHA256SUMS.txt` and a **draft** using `docs/releases/v0.4.0.md`. If a release already exists for the tag, the job leaves it unchanged.

Open **Releases**, review the draft, download and verify the assets and choose **Publish release** when ready. Mark a preview as a pre-release. No Windows signing certificate, Apple Developer ID, notarization or Firefox store signing is included. macOS bundles receive a local ad hoc signature. Signing or notarizing a bundle later requires repackaging and regenerating the hashes.

## Build and upload manually

Use the [build instructions](../README.md#build-from-source) on each target machine. Run the following in a fresh checkout of the tagged version. To enable app links in a manual build, set the GitHub URL in `support.json` before packaging. Windows also accepts `-Repository 'https://github.com/OWNER/Nut_Download_Manager'`. Leave the URL empty if it is undecided.

```powershell
# Windows x64
.\package.ps1
python tests/verify_release.py

# Windows ARM64 on an ARM64 development machine
.\package.ps1 -Architecture arm64
python tests/verify_release.py arm64
```

```sh
# Linux or macOS with Python 3.11+
python3 tests/verify_unix.py
python3 package_unix.py
```

Collect only tested archives in a clean folder. Include one copy of each extension. Windows packaging creates a checksum file for the three ZIP files from that invocation. For a combined release, run the following from the folder containing exactly the archives you will attach.

```powershell
Get-ChildItem -File | Where-Object { $_.Name -match '^Nut-.*\.(zip|tar\.gz)$' } |
    Sort-Object Name | ForEach-Object {
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $($_.Name)"
    } | Set-Content -Encoding ascii SHA256SUMS.txt
```

Open **Releases → Draft a new release**, choose the matching tag and commit, enter the title and copy the matching release notes. Attach the archives and checksum list. For a partial release, specify which targets are included. Creating a tag can also start the workflow. Check for an existing draft before creating another one. GitHub provides source archives automatically.

## Prepare the next version

1. Choose a new version, such as `0.4.1` for a fix or `0.5.0` for a new feature. Keep published tags unchanged.
2. Update `Cargo.toml`, `browser/extension/manifest.json` and `browser/firefox/manifest.json`. Run `cargo check` to refresh the root version in `Cargo.lock`. Review the diff and third-party notices.
3. Add `docs/releases/v0.4.1.md` with requirements, upgrade steps and known limitations. Adjust sample filenames where appropriate.
4. Run the checks from the README and test the packaged files. Commit and push the source and notes. Create the new tag only after the matrix passes.

[Managing releases on GitHub](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository) · [Hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
