# MG Launcher developer preview

[Download Preview 2](https://github.com/MalevolentGods/mg-catalog/releases/tag/v0.1.0-preview.2) and follow the [verification instructions](https://github.com/MalevolentGods/mg-catalog#verifying-preview-downloads). This preview supports Apple Silicon on macOS 14 or later and Windows 11 x64 with WebView2. The Mac bundle has an ad hoc signature. Neither platform has verified publisher signing. Follow device policies if launch is blocked.

## Update the launcher

Preview 1 needs one manual upgrade. Quit the old app first. On macOS, extract the ZIP and replace MG Launcher Preview.app in Applications. Keep its original name. On Windows, use the per-user setup executable and launch the installed copy from Start. The old portable executable stays at Preview 1.

Preview 2 checks at startup, every six hours, and on demand through **Check for launcher updates**. A new release shows notes and offers **Update and restart** or **Later**. An explicit check shows a dismissed offer again. The app rechecks the signed notice and requires the exact offer the user accepted. A changed offer, old version, active game operation or invalid signature prevents activation. Automatic discovery does not enable unattended installation.

## Try the catalog

1. In Discover, select the earlier Heavy Ordnance version. Choose Install and review the unsigned build prompt. Open Library and choose Play. Quit the game before switching versions.
2. Choose Update. After it finishes, select the older version and choose Roll back. Both actions require network access. Back up saves first. Older versions may be unable to read newer saves.
3. Enable prereleases for Aegean Cities. The preference persists for that game alone. Approve each unsigned build separately. Star Smuggler initially has one version.
4. Restart the launcher offline. Check that Library still offers Play. Uninstall removes the managed game folder. A changed or extra file blocks removal, so keep personal files outside this folder.

## Build and test

Follow [development setup](../development.md). Install locked dependencies with `npm ci`. The private repository builds the launcher. Set the new version in `src-tauri/tauri.preview.conf.json` before building both targets. Retain the app identifier, bundle name and public keys.

1. Run `npm run build:preview` on the Mac. Run `npm run build:preview:windows` in a Windows x64 MSVC developer shell.
2. Copy the new NSIS setup file from the Windows release bundle directory to a fresh release folder on the Mac. Name it `MG-Launcher-Windows-x64-Setup.exe` and compare its hash with the original.
3. Use the release key directory containing `launcher.pem`, `preview-updater.key` and `preview-updater.key.pub`. The first key signs notices and checksum lists. The other pair signs and verifies version-bound Tauri update packages. Back them up securely outside the checkout. Keep private keys off GitHub.
4. With OpenSSL 3 or later and the pinned Node tools on PATH, run the commands below. The script ad hoc signs and verifies the Mac app, creates a ZIP for manual installation and a tarball for updates, signs both platform updates and emits the notice and signed checksum list.

```sh
python3 distribution/preview/package.py "$MG_PREVIEW_RELEASE" "$KEY_DIRECTORY" "$RELEASE_NOTES"
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib release_pair -- --ignored --nocapture
```

Export MG_PREVIEW_RELEASE as the absolute staging directory for the test. Run the release test on Zeus too with the same notice and Windows installer. It checks corrupt content, version mismatch, equivalent releases and downgrades. The Mac test also replaces a temporary app and verifies its bundle.

Run `npm run check`, `npm test` and the workspace Rust tests. The following opt-in test downloads and runs the current pilot games. Use a native desktop account. It creates a temporary library, checks consent and prerelease selection, reopens the library, verifies installed files, runs each game's startup checks, and removes the packages. It uses a disposable save marker. It cannot prove cross-version game save compatibility.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib live_lifecycle -- --ignored --nocapture
```

## Publish and recover

The preview channel uses a separate database under the local app data directory for `com.malevolentgods.launcher.preview/developer-v1`. The default and fixture builds retain their existing boundaries. The updater replaces the application independently of the library.

Publish the three binaries, their two updater signatures, SHA256SUMS and SHA256SUMS.sig on the public mg-catalog prerelease tagged `v<VERSION>`. Verify anonymous downloads before copying the staged launcher.json to `docs/launcher.json` in mg-catalog and pushing it. Confirm that [the deployed notice](https://malevolentgods.github.io/mg-catalog/launcher.json) matches the signed file. Do not replace a published version in place. To stop a rollout restore the last good signed notice and issue a higher version for affected installations.

### Preview 2 verification

Mac playtesters reported successful installation and removal of all three games on Preview 1. Windows playtester feedback remains pending. In a disposable Mac build with the updater enabled, the live offer upgraded the app to Preview 2 and restarted with the Aegean Cities preference preserved. On Zeus the signed Windows payload passed the verifier and the installer ran in update mode in a temporary folder, replaced the old executable and restarted Preview 2. The Windows test invoked the installer directly. The next release can exercise the complete in-app Windows flow.

The public [catalog repository](https://github.com/MalevolentGods/mg-catalog) owns the game registry, packaging action and Pages deployment. Each game workflow pins a reviewed action commit and supplies its own MG_PREVIEW_SIGNING_KEY via GitHub Actions secrets. The catalog has a separate signing key. Register the matching public keys in mg-catalog. The launcher pins the raw catalog public key in src-tauri/src/preview.pub. Keep the separate release checksum signing key offline. Never publish private keys.

The publisher checks releases hourly and on manual dispatch. Check [workflow history](https://github.com/MalevolentGods/mg-catalog/actions/workflows/catalog.yml) after a release. A missing descriptor skips the release. An invalid signature or changed package on a listed tag stops publication and retains the previous snapshot. Publish corrected binaries on a new tag. Removing a release removes its offer on reconciliation. A cached installation keeps its signed receipt.

Preview 1 used Aegean Cities v1.1.1 and v1.1.2, Heavy Ordnance v0.2.0 and v0.2.1, and Star Smuggler v1.0.1. The Windows portable export came from the Star Smuggler v1.0.1 tag. The first packages used the packaging module locally. The next tagged game release will exercise the new composite action inside its own repository.
