#!/bin/bash
# Run only in the provisioned local fixture checkout with both desktop sessions available.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_HOME="$PWD/.tools/cargo" RUSTUP_HOME="$PWD/.tools/rustup"
export npm_config_cache="$PWD/.tools/npm-cache" MACOSX_DEPLOYMENT_TARGET=14.0
export SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
export PATH="$PWD/.tools/node-v$(cat .nvmrc)-darwin-arm64/bin:$CARGO_HOME/bin:$PATH"
export COPYFILE_DISABLE=1
pair=$(uuidgen)
out="artifacts/overnight/$pair"
mkdir -p "$out"
mkdir artifacts/overnight/running
trap 'rmdir artifacts/overnight/running' EXIT
echo "Paired run $out"
remote() {
  ssh -o BatchMode=yes -o ConnectTimeout=15 zeus "cd /d \"%TEMP%\\mg-shell-01a29146\" && $1"
}
test -f artifacts/baselines/paired-reference/runs.json
if test -e artifacts/regression/darwin/running || lsof -nP -iTCP:1432 -sTCP:LISTEN; then
  echo "Mac fixture session busy" >&2
  exit 1
fi
remote 'powershell -NoProfile -Command "if ((Test-Path artifacts/regression/win32/running) -or (Get-NetTCPConnection -State Listen -LocalPort 1432 -ErrorAction SilentlyContinue)) {throw \"Windows busy\"}"'
# Sync only tracked test inputs and the gallery measurement source under review.
git ls-files -z -- .cargo .nvmrc package*.json rust-toolchain.toml *.config.* tsconfig.json index.html components.json src src-tauri tests distribution/templates docs/release specs/001-mg-launcher/tasks.md > "$out/inputs"
git ls-files -z --others --exclude-standard -- src-tauri/crates/catalog/examples/review_progress.rs >> "$out/inputs"
tar -cf - --null -T "$out/inputs" | remote 'tar.exe xf -'
encoded=$({ echo "\$pair='$pair'"; cat tests/fixtures/overnight.ps1; } | iconv -f UTF-8 -t UTF-16LE | base64 | tr -d '\n')
remote "powershell -NoProfile -EncodedCommand $encoded" >"$out/windows.log" 2>&1 &
win=$!
status=0
MG_FIXTURE_PAIR="$pair" npm run test:regression >"$out/mac.log" 2>&1 || status=1
wait "$win" || status=1
tail -n 16 "$out/mac.log" "$out/windows.log"
remote 'tar.exe --exclude=launcher-fixture.zip -cf - artifacts/regression/win32 artifacts/review/win32' | tar -xf - -C "$out"
test "$status" = 0 || exit 1
cp artifacts/regression/darwin/full.json "$out/mac.json"
node -e '
for (const path of process.argv.slice(2)) {
  const run = JSON.parse(require("node:fs").readFileSync(path));
  if (!run.passed || run.pairId !== process.argv[1]) throw Error("Missing fresh pass in " + path);
}' "$pair" "$out/mac.json" "$out/artifacts/regression/win32/full.json"
cp -R "$out/artifacts/" artifacts/
npm run regression:dashboard -- paired-reference
cp artifacts/comparisons/paired-reference/comparison.json "$out/"
