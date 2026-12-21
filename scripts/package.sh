#!/usr/bin/env bash
# Kemas biner sarust-packer untuk satu target Rust:
#   - semua platform : .tar.gz (bin/ + docs/ + LICENSE + README)
#   - Windows        : .zip (isi sama)
#   - Linux          : .deb (usr/bin + usr/share/doc)
#   - Android/Termux : .tar.gz saja (biner Bionic; jangan jadikan deb)
# Pakai: scripts/package.sh <rust-triple>   (setelah cargo build --target)
set -euo pipefail
cd "$(dirname "$0")/.."

TRIPLE="${1:?pakai: scripts/package.sh <triple>}"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BIN="target/$TRIPLE/release/sarust-packer"
case "$TRIPLE" in
  *windows*) BIN="$BIN.exe" ;;
esac
if [[ ! -f "$BIN" ]]; then
    echo "biner tidak ditemukan: $BIN (build dulu dengan --target $TRIPLE)" >&2
    exit 1
fi

DIST=dist
NAME="sarust-packer-$VERSION-$TRIPLE"
STAGE="$DIST/$NAME"
rm -rf "$STAGE" && mkdir -p "$STAGE/bin" "$STAGE/docs"
cp "$BIN" "$STAGE/bin/"
cp README.md LICENSE "$STAGE/"
cp docs/obb-format.md docs/plugin-api.md docs/signing.md docs/independent-implementation.md "$STAGE/docs/"

# --- tar.gz: layout standar (bin/, docs/, LICENSE, README) ---
tar -C "$DIST" -czf "$DIST/$NAME.tar.gz" "$NAME"
echo "dibuat: $DIST/$NAME.tar.gz"

# --- zip untuk Windows ---
if [[ "$TRIPLE" == *windows* ]]; then
    python3 - "$DIST" "$NAME" <<'PYEOF'
import os, sys, zipfile
dist, name = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(f"{dist}/{name}.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for root, _, files in os.walk(f"{dist}/{name}"):
        for f in files:
            p = os.path.join(root, f)
            z.write(p, os.path.relpath(p, dist))
print(f"dibuat: {dist}/{name}.zip")
PYEOF
fi

# --- .deb untuk Linux desktop (folder FHS: /usr/bin + /usr/share/doc) ---
# (sengaja tidak untuk *android*: biner Bionic untuk Termux, cukup tar.gz)
if [[ "$TRIPLE" == *linux* && "$TRIPLE" != *android* ]]; then
    case "$TRIPLE" in
        aarch64*) DEBARCH=arm64 ;;
        x86_64*)  DEBARCH=amd64 ;;
        *)        DEBARCH=all ;;
    esac
    PKG="$DIST/sarust-packer_${VERSION}_${DEBARCH}"
    rm -rf "$PKG"
    mkdir -p "$PKG/DEBIAN" "$PKG/usr/bin" "$PKG/usr/share/doc/sarust-packer"
    cp "$BIN" "$PKG/usr/bin/"
    cp README.md LICENSE "$PKG/usr/share/doc/sarust-packer/"
    cat > "$PKG/DEBIAN/control" <<EOF
Package: sarust-packer
Version: $VERSION
Section: utils
Priority: optional
Architecture: $DEBARCH
Maintainer: Prixma Studio <dev@sarust.invalid>
Depends: libc6
Description: Packer CLI untuk arsip OBB sarust
 Mengemas folder aset milik pengguna menjadi arsip OBB biner sarust.
 Proyek penggemar tidak resmi — lihat README untuk disclaimer.
EOF
    dpkg-deb --build --root-owner-group "$PKG" "$PKG.deb"
    echo "dibuat: $PKG.deb"
    rm -rf "$PKG"
fi

rm -rf "$STAGE"
ls -la "$DIST"
