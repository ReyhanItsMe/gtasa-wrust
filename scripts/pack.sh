#!/usr/bin/env bash
# Bungkus ke sarust-packer (build otomatis bila perlu).
# Contoh:
#   scripts/pack.sh pack ./modpack ./out/main.obb
#   scripts/pack.sh verify ./out/main.obb
#   scripts/pack.sh list ./out/main.obb
set -euo pipefail
cd "$(dirname "$0")/.."

BIN=target/release/sarust-packer
if [[ ! -x "$BIN" ]]; then
    cargo build --release -p sarust-packer
fi
exec "$BIN" "$@"
