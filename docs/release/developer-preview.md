# MG Launcher developer preview

[Download Preview 1](https://github.com/MalevolentGods/mg-catalog/releases/tag/v0.1.0-preview.1) and follow the [verification instructions](https://github.com/MalevolentGods/mg-catalog#verifying-preview-downloads). This preview supports Apple Silicon on macOS 14 or later and Windows 11 x64 with WebView2. The Mac bundle has an ad hoc signature. Neither platform has verified publisher signing. Follow device policies if launch is blocked.

## Try the catalog

1. In Discover, select the earlier Heavy Ordnance version. Choose Install and review the unsigned build prompt. Open Library and choose Play. Quit the game before switching versions.
2. Choose Update. After it finishes, select the older version and choose Roll back. Both actions require network access. Back up saves first. Older versions may be unable to read newer saves.
3. Enable prereleases for Aegean Cities. The preference persists for that game alone. Approve each unsigned build separately. Star Smuggler initially has one version.
4. Restart the launcher offline. Check that Library still offers Play. Uninstall removes the managed game folder. A changed or extra file blocks removal, so keep personal files outside this folder.

## Build and test

Follow [development setup](../development.md). Install locked dependencies with `npm ci`. The private repository builds the launcher. Only the platform archives, their checksums and the detached checksum signature belong on [mg-catalog](https://github.com/MalevolentGods/mg-catalog) releases.

On a Mac run `npm run build:preview`. Before archiving, apply an ad hoc signature and verify the bundle.

```sh
app="src-tauri/target/release/bundle/macos/MG Launcher Preview.app"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent --norsrc "$app" MG-Launcher-macOS-arm64.zip
```

On Windows, run the following from a Developer PowerShell with the MSVC x64 environment.

```powershell
npm run build
$env:TAURI_CONFIG='{"identifier":"com.malevolentgods.launcher.preview","productName":"MG Launcher Preview","version":"0.1.0-preview.1"}'
cargo build --locked --release --manifest-path src-tauri/Cargo.toml --features preview,custom-protocol
Copy-Item src-tauri/target/release/mg-launcher.exe 'MG Launcher Preview.exe'
Compress-Archive -Path 'MG Launcher Preview.exe' -DestinationPath MG-Launcher-Windows-x64.zip
```

Run `npm run check`, `npm test` and the workspace Rust tests. The following opt-in test downloads and runs the current pilot games. Use a native desktop account. It creates a temporary library, checks consent and prerelease selection, reopens the library, verifies installed files, runs each game's startup checks, and removes the packages. It uses a disposable save marker. It cannot prove cross-version game save compatibility.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib live_lifecycle -- --ignored --nocapture
```

## Publish and recover

The preview channel uses a separate database under the local app data directory for `com.malevolentgods.launcher.preview/developer-v1`. The default and fixture builds retain their existing boundaries. The preview has manual launcher replacement only. Never install an unsigned launcher update through the fixture updater.

The public [catalog repository](https://github.com/MalevolentGods/mg-catalog) owns the game registry, packaging action and Pages deployment. Each game workflow pins a reviewed action commit and supplies its own MG_PREVIEW_SIGNING_KEY via GitHub Actions secrets. The catalog has a separate signing key. Register the matching public keys in mg-catalog. The launcher pins the raw catalog public key in src-tauri/src/preview.pub. Keep the separate release checksum signing key offline. Never publish private keys.

The publisher checks releases hourly and on manual dispatch. Check [workflow history](https://github.com/MalevolentGods/mg-catalog/actions/workflows/catalog.yml) after a release. A missing descriptor skips the release. An invalid signature or changed package on a listed tag stops publication and retains the previous snapshot. Publish corrected binaries on a new tag. Removing a release removes its offer on reconciliation. A cached installation keeps its signed receipt.

Preview 1 used Aegean Cities v1.1.1 and v1.1.2, Heavy Ordnance v0.2.0 and v0.2.1, and Star Smuggler v1.0.1. The Windows portable export came from the Star Smuggler v1.0.1 tag. The first packages used the packaging module locally. The next tagged game release will exercise the new composite action inside its own repository.
