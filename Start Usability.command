#!/bin/zsh
set -eu
cd "${0:A:h}"
export CARGO_HOME="$PWD/.tools/cargo" RUSTUP_HOME="$PWD/.tools/rustup" npm_config_cache="$PWD/.tools/npm-cache" SDKROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk MACOSX_DEPLOYMENT_TARGET=14.0
export PATH="$PWD/.tools/node-v24.23.0-darwin-arm64/bin:$CARGO_HOME/bin:$PATH"
export CARGO_NET_OFFLINE=true npm_config_offline=true
case "${1:-}" in
  --rehearse) exec npm run test:usability:rehearse ;;
  "") exec npm run test:usability ;;
  *) exit 2 ;;
esac
