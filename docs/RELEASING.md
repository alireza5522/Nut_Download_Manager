# Releasing Nut Download Manager

Nut uses a single version for the desktop app, native messaging host package and both extensions. Each stable release has a tag such as `v0.3.5`. The public downloads are ZIP files attached to the GitHub release. Keep outputs out of Git.

## First push

Create an empty GitHub repository without initializing files. Open PowerShell in your local repository and run the following once. Substitute your actual repository URL.

```powershell
git status
git remote add origin https://github.com/OWNER/Nut_Download_Manager.git
git push -u origin main
```

Choose **one** of the following release paths. Creating a tag through GitHub while publishing a manual release can also trigger tag workflows. The automated workflow checks for an existing release before creating a draft.

## Publish the prepared files manually

1. Open **Releases → Draft a new release** in the GitHub repository.
2. Select or create `v0.3.5` at the exact commit used for packaging. For a first upload this is the initial `main` commit.
3. Use **Nut Download Manager 0.3.5** as the title and paste the contents of `docs/releases/v0.3.5.md` as the description.
4. Attach the three ZIP files and `SHA256SUMS.txt` from `release\v0.3.5\`. Keep the filenames unchanged. GitHub provides source archives for the tag.
5. Check the version, release notes and asset names. Choose **Publish release** when ready. Mark a test release as a pre-release if appropriate.

The prepared local ZIP has no hardcoded repository URL. To enable the in-app GitHub links before a manual upload, rebuild it with `.\package.ps1 -Repository 'https://github.com/OWNER/Nut_Download_Manager'` using the real URL. Upload the new ZIPs and matching checksum file together.

## Create a draft from a tag

Enable GitHub Actions for the repository. The tag job requires permission to write repository contents. Push the release commit first, then its tag.

```powershell
git push origin main
git tag -a v0.3.5 -m "Nut Download Manager 0.3.5"
git push origin v0.3.5
```

The Windows workflow checks the version, runs tests, packages the files and creates a **draft** with the corresponding notes. It sets `support.json` in the Windows ZIP to the current GitHub repository. Once the run succeeds, open the draft, download and check the files, then select **Publish release**. If a release already exists, the workflow leaves it untouched. An ordinary push to `main` runs checks without creating a release.

## Prepare the next version

1. Choose a new numeric version such as `0.3.6` for a fix or `0.4.0` for a feature release. Never reuse a published tag for different files.
2. Update `version` in `Cargo.toml`, `browser/extension/manifest.json` and `browser/firefox/manifest.json`. Run `cargo check` once to refresh the root package version in `Cargo.lock`. Review the diff. The About dialog and Windows resource version come from Cargo.
3. Write `docs/releases/v0.3.6.md`. Include requirements, changes, known issues and any upgrade steps. Review `THIRD_PARTY_NOTICES.txt` whenever dependencies change.
4. Run the tests in the main README, then `.\package.ps1`. Run `python tests/verify_release.py` to check the packaged files. Extract to a fresh folder and test launching, pausing and resuming a file, browser handoff and disconnect.
5. Commit the reviewed source changes and release notes. Push and follow either path above with the new tag. If an upload failed, check the existing draft and logs before retrying.

## Multiple platforms

One tag can have several platform assets for the same source version. At present only **Windows x64** is supported. A Linux or macOS build first needs replacements for Win32, WebView2, WinHTTP, credential storage, the tray, browser registration and other Windows integrations. Changing a filename or runner is insufficient.

After a port exists, build and test each platform and CPU on an appropriate runner. Use distinct filenames such as `Nut-0.4.0-Windows-x64.zip`, `Nut-0.4.0-Linux-x64.tar.gz` and `Nut-0.4.0-macOS-arm64.dmg`. These are naming examples. Collect the verified artifacts, generate a single checksum list and attach them all to the same draft. Use a separate tag for each different source version.

[GitHub release documentation](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository) · [GitHub CLI release creation](https://cli.github.com/manual/gh_release_create)
