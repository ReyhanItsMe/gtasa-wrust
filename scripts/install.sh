#!/usr/bin/env bash
# Instal APK debug ke perangkat via adb.
# Contoh: scripts/install.sh [path/ke/apk]
set -euo pipefail
cd "$(dirname "$0")/.."

APK=${1:-android/app/build/outputs/apk/debug/app-debug.apk}
if [[ ! -f "$APK" ]]; then
    echo "APK tidak ditemukan: $APK (jalankan scripts/build.sh lebih dulu)" >&2
    exit 1
fi
adb install -r "$APK"
