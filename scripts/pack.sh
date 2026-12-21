#!/usr/bin/env bash
# Bungkus ke sarust-packer (build otomatis bila perlu).
# Contoh:
#   scripts/pack.sh build ./aset-game
#   scripts/pack.sh build ./aset-game --out ./aset-game
#   scripts/pack.sh verify ./modpack/aset-game/aset-game.sarust
#   scripts/pack.sh list ./modpack/aset-game/aset-game.sarust
set -euo pipefail
cd "$(dirname "$0")/.."

BIN=target/release/sarust-packer
if [[ ! -x "$BIN" ]]; then
    cargo build --release -p sarust-packer
fi
exec "$BIN" "$@"
