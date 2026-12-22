# MG Launcher developer preview

[Download the latest preview](https://github.com/MalevolentGods/mg-launcher/releases) and follow the [verification instructions](https://github.com/MalevolentGods/mg-catalog#verifying-preview-downloads). This preview supports Apple Silicon on macOS 14 or later and Windows 11 x64 with WebView2. The Mac bundle has an ad hoc signature. Neither platform has verified publisher signing. Follow device policies if launch is blocked.

## Update the launcher

Preview 1 needs one manual upgrade. Quit the old app first. On macOS, extract the ZIP and replace MG Launcher Preview.app in Applications. Keep its original name. On Windows, use the per-user setup executable and launch the installed copy from Start. The old portable executable stays at Preview 1.

Starting with Preview 2, the launcher checks at startup, every six hours, and on demand through **Check for launcher updates**. A new release shows notes and offers **Update and restart** or **Later**. An explicit check shows a dismissed offer again. The app rechecks the signed notice and requires the exact offer the user accepted. A changed offer, old version, active game operation or invalid signature prevents activation. Automatic discovery does not enable unattended installation.

## Product availability by OS

Discover shows every registered game and VST3 plugin. The launcher selects the newest eligible version for this machine. For example, if 1.2.0 ships only for Windows, macOS can still offer 1.1.0. A compatible prerelease remains available through the existing opt-in control.

When no compatible build exists, the card turns gray and names the operating system. If the last compatible release disappears, you can still play and uninstall a verified game or remove a managed plugin through **Manage**. If the launcher cannot verify the installed files, it leaves them in place. A failed refresh keeps the last verified catalog and shows a warning.

## Try the catalog

1. In Discover, select the earlier Heavy Ordnance version. Choose Install and review the unsigned build prompt. Open Library and choose Play. Quit the game before switching versions.
2. Choose Update. After it finishes, select the older version and choose Roll back. Both actions require network access. Back up saves first. Older versions may be unable to read newer saves.
3. Enable prereleases for Aegean Cities. The preference persists for that game alone. Approve each unsigned build separately. Star Smuggler initially has one version.
4. Restart the launcher offline. Check that Library still offers Play. Uninstall removes the managed game folder. A changed or extra file blocks removal, so keep personal files outside this folder.

## Manage VST3 plugins in Preview 4

In **Discover → Plugins**, choose a compatible version and review **Installation details**. Close hosts and scanners before changing a plugin. Installations use `~/Library/Audio/Plug-Ins/VST3` or `%LOCALAPPDATA%\Programs\Common\VST3`. Restart or rescan the host after a change. In Ableton Live, enable the VST3 custom folder in Settings → Plug-Ins if needed and select that per-user folder.

**Adopt** gives the launcher permission to manage a matching copy in place, including future removal. Review the path and version. If a local build differs or a second copy conflicts, preserve your files and resolve the conflict before retrying. System copies stay unmanaged.

Use **Library → Plugins → Manage** to pin a version, opt into automatic updates, restore the previous version offline or uninstall. Rollback pins the restored version. Back up your projects and presets before switching versions. Prerelease visibility is a separate choice per plugin. Automatic updates require a stable, compatible package with a maintainer-reviewed full pass in OpenStudio on Mac or Ableton Live on Windows for that exact platform and archive hash. Smoke tests and pending results never qualify.

The [signed plugin feed](https://malevolentgods.github.io/mg-catalog/plugins.json) has its own cache and sequence. Keep the game and launcher feeds independent. Each release workflow pins the [VST3 action](https://github.com/MalevolentGods/mg-catalog/tree/main/vst3) and uses a dedicated repository signing key. Record reviewed results in `host-results.json` in mg-catalog. Keep private host logs and projects out of the repository. Use `holds.json` to block a specific package without interrupting the other platform.

Run the live plugin test with hosts closed or dispatch [Check live VST3 packages](../../.github/workflows/live-plugins.yml) on a clean Apple Silicon runner. It downloads signed packages into a disposable profile, checks adoption, modified and duplicate copies, recovery, removal, version switching and pinned offline restore.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib live_plugins -- --ignored --nocapture
```

## Publish a preview

Use a clean, up-to-date main checkout on the release Mac. Follow [development setup](../development.md), run `npm ci`, and install Commitizen 4 (tested with 4.19.3), Python 3.12+, the GitHub CLI and OpenSSL 3+. Authenticate Git and the CLI with write access to both repositories and read access to launcher Actions. Keep the signing keys on the Mac.

```sh
export KEY_DIRECTORY=/absolute/path/to/preview-keys
cz bump --increment PATCH --dry-run --yes
python3 distribution/preview/release.py --notes "What changed in this preview"
```

Commitizen uses the patch field of its internal counter as the preview number. For example, counter 0.1.3 maps to v0.1.0-preview.3. The pre-bump hook stages the matching Tauri version and rejects an inconsistent counter. The base package and development versions stay unchanged.

The command bumps with Commitizen and atomically pushes main and its new tag. A tag push alone runs **Build developer preview** on GitHub and stores the two unsigned build artifacts for seven days. The command waits for that exact tag and commit, then signs on the Mac, tests the update from the currently advertised version, publishes a public mg-launcher prerelease, compares all seven downloads byte for byte and updates the signed Pages notice last.

Use `--stage-only` to pause after signing and testing. Run the same command with `--resume` and the same notes to publish from the tagged checkout without bumping again. The staging directory is `artifacts/v<VERSION>`. Preserve it for retries. If a build fails, inspect the workflow and retry transient failures before resuming. For code changes issue a new tag.

## Manual build and verification

Retain the app identifier, bundle name and public keys.

1. Run `npm run build:preview` on the Mac. Run `npm run build:preview:windows` in a Windows x64 MSVC developer shell.
2. Copy the new NSIS setup file from the Windows release bundle directory to a fresh release folder on the Mac. Name it `MG-Launcher-Windows-x64-Setup.exe` and compare its hash with the original.
3. Use the release key directory containing `launcher.pem`, `preview-updater.key` and `preview-updater.key.pub`. The first key signs notices and checksum lists. The other pair signs and verifies version-bound Tauri update packages. Back them up securely outside the checkout. Keep private keys off GitHub.
4. With OpenSSL 3 or later and the pinned Node tools on PATH, run the commands below. The script ad hoc signs and verifies the Mac app, creates a ZIP for manual installation and a tarball for updates, signs both platform updates and emits the signed notices and checksum list.

```sh
python3 distribution/preview/package.py "$MG_PREVIEW_RELEASE" "$KEY_DIRECTORY" "$RELEASE_NOTES"
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib release_pair -- --ignored --nocapture
```

Export MG_PREVIEW_RELEASE as the absolute staging directory for the test. Run the release test on Zeus too with launcher-v2.json and the Windows installer. It checks corrupt content, version mismatch, equivalent releases and downgrades. The Mac test also replaces a temporary app and verifies its bundle.

Run `npm run check`, `npm test` and the workspace Rust tests. The following opt-in test downloads and runs the current pilot games. Use a native desktop account. It creates a temporary library, checks consent and prerelease selection, reopens the library, verifies installed files, runs each game's startup checks, and removes the packages. It uses a disposable save marker. It cannot prove cross-version game save compatibility.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib live_lifecycle -- --ignored --nocapture
```

## Publish and recover

The preview channel uses a separate database under the local app data directory for `com.malevolentgods.launcher.preview/developer-v1`. The default and fixture builds retain their existing boundaries. The updater replaces the application independently of the library.

Publish the three binaries, their two updater signatures, SHA256SUMS and SHA256SUMS.sig on the mg-launcher prerelease for the exact source tag. Verify anonymous downloads before updating [the signed notice](https://malevolentgods.github.io/mg-catalog/launcher-v2.json) on mg-catalog Pages. Never replace a published binary. To stop a rollout restore the last good signed notice and issue a higher version for affected installations.

### Moving downloads to mg-launcher

Preview 2 through Preview 4 only accept update URLs under mg-catalog. The release script mirrors the Mac updater tarball and Windows installer for Previews 4 and 5. It signs the [legacy notice](https://malevolentgods.github.io/mg-catalog/launcher.json) separately with these URLs. Each version uses the same payload bytes and Tauri signatures on both repositories.

Preview 5 is the transition release. Leave the legacy notice and its Preview 5 assets available indefinitely for older installations. Preview 5 and newer read launcher-v2.json and accept only mg-launcher release URLs. Preview 6 onward publishes the seven assets solely to mg-launcher. Users upgrading from an older release may need two checks and restarts.

### Preview 4 verification

[The tagged builds](https://github.com/MalevolentGods/mg-launcher/actions/runs/50962371839) passed. We verified all seven [release downloads](https://github.com/MalevolentGods/mg-launcher/releases/tag/v0.1.0-preview.4) and both compatibility payloads. The in-app upgrade from Preview 3 on Mac and Windows preserved all three game installations, file hashes, signed receipts and prerelease preferences. Both launchers loaded the plugin catalog and reported that they were current after restart.

### Preview 3 verification

[The tagged builds](https://github.com/MalevolentGods/mg-launcher/actions/runs/50949291109) passed on both platforms. The release-pair test used Preview 2 as the installed version on the Mac and Zeus. It verified the signed notice and payloads and exercised temporary app replacement on macOS. The seven [public files](https://github.com/MalevolentGods/mg-catalog/releases/tag/v0.1.0-preview.3) and live Pages notice matched the staged bytes.

To test the complete upgrade, launch Preview 2 with a populated library, note the game prerelease settings, choose **Check for launcher updates**, then **Update and restart**. Verify that the version is 0.1.0-preview.3, the library and preferences remain intact and checking again offers no duplicate update.

### Preview 2 verification

Playtesters confirmed that they could install and uninstall Aegean Cities, Heavy Ordnance and Star Smuggler on both macOS and Windows.

In a disposable Mac build with the updater enabled, the live offer upgraded the app to Preview 2 and restarted with the Aegean Cities preference preserved. On Zeus the signed Windows payload passed the verifier and the installer ran in update mode in a temporary folder, replaced the old executable and restarted Preview 2. The Windows test invoked the installer directly. The next release can exercise the complete in-app Windows flow.

The public [catalog repository](https://github.com/MalevolentGods/mg-catalog) owns the game registry, packaging action and Pages deployment. Each game workflow pins a reviewed action commit and supplies its own MG_PREVIEW_SIGNING_KEY via GitHub Actions secrets. The catalog has a separate signing key. Register the matching public keys in mg-catalog. The launcher pins the raw catalog public key in src-tauri/src/preview.pub. Keep the separate release checksum signing key offline. Never publish private keys.

The publisher checks releases hourly and on manual dispatch. Check [workflow history](https://github.com/MalevolentGods/mg-catalog/actions/workflows/catalog.yml) after a release. A missing descriptor skips the release. An invalid signature or changed package on a listed tag stops publication and retains the previous snapshot. Publish corrected binaries on a new tag. Removing a release removes its offer on reconciliation. A cached installation keeps its signed receipt.

Preview 1 used Aegean Cities v1.1.1 and v1.1.2, Heavy Ordnance v0.2.0 and v0.2.1, and Star Smuggler v1.0.1. The Windows portable export came from the Star Smuggler v1.0.1 tag. The first packages used the packaging module locally. The next tagged game release will exercise the new composite action inside its own repository.
