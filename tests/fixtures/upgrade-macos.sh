#!/bin/bash
# Offline Preview 7 compatibility rehearsal. No launcher processes or release keys.
set -euo pipefail
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]]
prior=artifacts/v0.1.0-preview.7/MG-Launcher-macOS-arm64.zip
test -f "$prior"
dir=$(mktemp -d "${TMPDIR:-/tmp}/mg-chain.XXXXXXXX")
trap 'rm -rf "$dir"' EXIT
app="MG Launcher Preview.app"
signer=node_modules/.bin/tauri
npm run build
"$signer" signer generate --ci --password '' --write-keys "$dir/mock.key" >/dev/null
for version in 0.2.0 0.2.1; do
  ditto -x -k "$prior" "$dir/$version"
  dst="$dir/$version/$app"
  codesign --verify --deep --strict "$dst"
  config=$(node -p "JSON.stringify({...require('./src-tauri/tauri.preview.conf.json'),version:'$version'})")
  TAURI_CONFIG="$config" cargo build --locked --manifest-path src-tauri/Cargo.toml --release --features preview,custom-protocol -p mg-launcher
  bin="$dst/Contents/MacOS/mg-launcher"
  cp src-tauri/target/release/mg-launcher "$bin"
  for k in CFBundleShortVersionString CFBundleVersion; do
    plutil -replace "$k" -string "$version" "$dst/Contents/Info.plist"
  done
  codesign --force --sign - "$dst"
  codesign --verify --deep --strict "$dst"
  node tests/fixtures/audit-launcher.ts "$bin" "$version"
  COPYFILE_DISABLE=1 tar -czf "$dir/$version.tar.gz" -C "$dir/$version" "$app"
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD='' "$signer" signer sign --private-key-path "$dir/mock.key" --app-version "$version" "$dir/$version.tar.gz" >/dev/null
done
MG_TEST_CHAIN="$dir" cargo test --manifest-path src-tauri/Cargo.toml --locked -p mg-launcher --lib --features preview candidate_chain -- --ignored
