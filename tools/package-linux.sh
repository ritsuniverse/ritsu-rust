#!/usr/bin/env bash
set -euo pipefail
if [[ -n "${2:-}" && "$2" != "-" ]]; then
  work=$2
  export HOME="$work" CARGO_HOME="$work/cargo" RUSTUP_HOME="$work/rust" DOTNET_ROOT="$work/dotnet" CARGO_TARGET_DIR="$work/target"
  export PATH="$work/cargo/bin:$work/dotnet:$work/vpk:$PATH"
  export PKG_CONFIG_PATH="$work/audio/usr/lib/x86_64-linux-gnu/pkgconfig" LIBRARY_PATH="$work/audio/usr/lib/x86_64-linux-gnu"
fi
export DOTNET_CLI_TELEMETRY_OPTOUT=1
python3 tools/package-native.py "$1" "${@:3}"
