# Development builds

Use Node 24.23.0 from `.nvmrc` with bundled npm 11.21.3 and rustup with the
stable Rust 1.100.1 toolchain pinned in `rust-toolchain.toml`. Use the native
target and run commands from the workspace root. Only local test products are
approved. See [pilots](release/pilots.md).

| Machine | Prerequisites verified for setup |
| --- | --- |
| Apple Silicon macOS 27.2 | Apple Clang 21.0.0, Xcode macOS 27.3 SDK, aarch64-apple-darwin |
| Zeus Windows 11 x64 build 22631 | MSVC 19.52.37029, Windows SDK 10.0.22621.0, Edge WebView2 159 installed, x86_64-pc-windows-msvc |

Both machines compiled and ran a Rust 2024 probe. Node 24 and Rust were missing
from the original paths. For fresh setup install Xcode with command line tools
on Mac. If the CommandLineTools SDK is absent, select Xcode and set
`SDKROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk`.
On Windows install Visual Studio Desktop development with C++, a Windows SDK and
the WebView2 runtime. Use an x64 developer prompt. Install the matching Node
distribution and rustup, then run `rustup show active-toolchain` here to resolve
the pin. Confirm with `node -v`, `npm -v`, `rustc -Vv` and `cargo -V`.

This checkout has local tools. To use them in a Mac shell run

```sh
export CARGO_HOME="$PWD/.tools/cargo" RUSTUP_HOME="$PWD/.tools/rustup" npm_config_cache="$PWD/.tools/npm-cache" SDKROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk MACOSX_DEPLOYMENT_TARGET=14.0
export PATH="$PWD/.tools/node-v24.23.0-darwin-arm64/bin:$CARGO_HOME/bin:$PATH"
```

The Zeus setup used a temporary project directory with its own Cargo, rustup
and Node directories. Neither setup changes the system PATH.

## Locked checks

The Mac job runs these commands. The Windows build job uses the same pins,
`npm ci`, `npm run build` and the Cargo build line. Run the Windows steps on
Zeus for Windows 11 evidence. A hosted Windows Server build alone cannot verify
desktop behavior. The development shell embeds the frontend with
`custom-protocol`. These builds use no signing keys and publish nothing.

```sh
rustup show active-toolchain
npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
npm run check
npm test
npm run test:integration
npm run test:journey
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo build --locked --manifest-path src-tauri/Cargo.toml --workspace --features custom-protocol
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace
```

## Isolated rehearsal

Run `npm run fixtures:serve` in one terminal, then `npm run dev:fixtures` in
another with the same pinned tools. The first command prepares local pilot
packages before starting the service. Only the disposable Library and Alternate
folders in the test profile can be selected. The service accepts scenario
commands on its terminal. Stop it before running the automated journey, which
uses the same port. Run `npm run fixtures:build` before a standalone
`npm run test:journey`. The integration suite also builds the pilots.

The default shell has no production feed or trust roots. Only the debug fixture
build enables development commands. Never distribute this profile. The
development journey uses fresh profiles for every run. Interactive restarts
reuse the profile referenced by `artifacts/fixtures/session-<manifest digest>`.

Run `npm run build:fixtures` for a desktop debug build under `artifacts/desktop/`.
It uses the client assets from this checkout and the manifest under
`artifacts/fixtures/`. Run `npm run fixtures:serve` to create missing packages
and keep the loopback service open. Rebuilding the fixture packages with different
bytes selects a fresh private profile and preserves earlier profiles.
The Mac bundle is ad hoc signed. The Windows test executable is unsigned.
These binaries rely on local development files and are unsuitable for distribution.

Gain uses an adaptation of the MIT-licensed vst3-rs 0.3.0 example in the separate
`tests/fixtures/gain/` crate. The three builds have one reserved fixture processor
class. Their factory preset JSON files are test data. The standalone sample probe
runs independently. No host installation, protected helper or tested-host claim
is enabled. The ownership ledger exercises simulated principals under a temporary
root. Native protected ownership and signed helper testing remain open.
