#!/usr/bin/env bash
# Build sarust: workspace Rust (uji) + packer release + APK Android.
# Build Android dilewati bila cargo-ndk / ANDROID_NDK_HOME tidak tersedia.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> Host: build & uji workspace"
cargo build --workspace
cargo test --workspace

echo "==> Packer (release)"
cargo build --release -p sarust-packer
echo "    -> target/release/sarust-packer"

if command -v cargo-ndk >/dev/null 2>&1 && [[ -n "${ANDROID_NDK_HOME:-}${ANDROID_NDK_ROOT:-}" ]]; then
    echo "==> Android: native lib (arm64-v8a + x86_64)"
    cargo ndk --target arm64-v8a build --release -p sarust-android-entry
    cargo ndk --target x86_64 build --release -p sarust-android-entry
    mkdir -p android/app/src/main/jniLibs/arm64-v8a android/app/src/main/jniLibs/x86_64
    cp target/aarch64-linux-android/release/libsarust.so android/app/src/main/jniLibs/arm64-v8a/
    cp target/x86_64-linux-android/release/libsarust.so android/app/src/main/jniLibs/x86_64/

    echo "==> Android: APK (debug)"
    (cd android && gradle :app:assembleDebug)
    echo "    -> android/app/build/outputs/apk/debug/app-debug.apk"
else
    echo "==> Lewati build Android (cargo-ndk / ANDROID_NDK_HOME tidak tersedia)"
fi

echo "Selesai."
