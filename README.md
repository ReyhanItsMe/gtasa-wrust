# sarust

Engine open-world untuk Android (arm64-v8a) yang ditulis dari nol dengan Rust,
lengkap dengan tool packing aset dan API plugin. Engine membaca **data milik
pengguna sendiri** yang telah dikonversi ke format sarust lewat packer — sarust
tidak menyertakan kode maupun aset pihak ketiga.

> **Disclaimer — proyek penggemar tidak resmi.**
> sarust tidak berafiliasi dengan, didukung, atau disponsori oleh pemilik hak
> game yang datanya digunakan. Tidak ada kode atau aset pihak ketiga yang
> didistribusikan bersama proyek ini. Untuk memakai sarust kamu harus memiliki
> salinan game yang sah.

## Status

Pra-alfa. Milestone berjalan: **M0 — fondasi repo dan CI**. Target v1.0: satu
kota yang bisa dijelajahi dengan karakter dan satu kendaraan, stabil di HP
kelas menengah.

## Komponen

| Komponen | Lokasi | Fungsi |
| --- | --- | --- |
| Engine (APK) | `crates/engine`, `crates/android-entry`, `android/` | Render, fisika, audio, streaming, skrip, menu |
| Packer (CLI, PC) | `crates/packer` | Mengemas folder aset mentah milik pengguna menjadi arsip OBB sarust |
| Plugin API | `crates/plugin-api`, `plugins/contoh-mod` | Modul `.so` Rust untuk mengubah perilaku game |
| Format | `crates/formats`, `crates/archive` | Parser format data dan spesifikasi arsip OBB |

APK, OBB, dan folder data terpisah. Tidak satu pun berisi aset pihak ketiga
saat didistribusikan.

## Persyaratan

**Pemain**

- Android 8.0 (API 26) atau lebih baru, arm64-v8a
- Salinan game yang sah + paket mod milik sendiri
- Ruang kosong sesuai ukuran paket aset

**Pengembang**

- Rust stable 1.85+
- Android NDK r26 + `cargo-ndk` (untuk build APK)
- JDK 17 + Gradle 8.5 (untuk proyek `android/`)

## Membangun

```bash
# Build & uji seluruh workspace + APK (Android dilewati bila NDK tidak ada)
scripts/build.sh

# Kompiler aset: seleksi varian GPU + inventory + kemas arsip (docs/obb-format.md)
# Folder asal = isi bebas (hasil ekstrak OBB dan/atau racikan modpack)
scripts/pack.sh build ./aset-game
# -> modpack/aset-game/aset-game.sarust + build-report.txt (salin ke perangkat)

# Mode satu-folder (arsip ditulis di folder asal itu sendiri):
scripts/pack.sh build ./aset-game --out ./aset-game

# Primitif kemas mentah tanpa seleksi / verifikasi / inspeksi / ekstrak
scripts/pack.sh pack ./aset-game ./out/aset.sarust
scripts/pack.sh verify ./modpack/aset-game/aset-game.sarust
scripts/pack.sh list ./modpack/aset-game/aset-game.sarust
scripts/pack.sh extract ./modpack/aset-game/aset-game.sarust ./out/ekstrak

# Instal APK debug ke perangkat via adb
scripts/install.sh
```

**Artefak rilis dari CI** (halaman Actions → run terbaru → Artifacts):

| Artefak | Platform | Isi |
| --- | --- | --- |
| `sarust-release-apk` / `sarust-debug-apk` | Android 8+ | APK arm64-v8a + x86_64 (emulator) |
| `sarust-packer-x86_64-pc-windows-msvc` | Windows | `.zip` (exe) + `.tar.gz` |
| `sarust-packer-x86_64-unknown-linux-gnu` | Linux x86_64 | `.tar.gz` (bin/docs) + `.deb` (amd64) |
| `sarust-packer-aarch64-unknown-linux-gnu` | Linux ARM64 | `.tar.gz` + `.deb` (arm64) |
| `sarust-packer-aarch64-apple-darwin` | macOS Apple Silicon | `.tar.gz` |
| `sarust-packer-x86_64-apple-darwin` | macOS Intel | `.tar.gz` |

Paket `.deb` memasang `sarust-packer` ke `/usr/bin` + dokumentasi di
`/usr/share/doc/sarust-packer`; tarball memakai layout `bin/` + `docs/`.

## Penyimpanan di perangkat

```
/storage/emulated/0/sarust/
├── modpack/  <nama-folder>/<nama-folder>.sarust — hasil `sarust-packer build`
├── obb/      arsip (peta lama; kompatibilitas)
├── data/     config.toml, daftar mod
└── plugins/  plugin *.so
```

## Dokumentasi

- [`docs/obb-format.md`](docs/obb-format.md) — spesifikasi format arsip OBB
- [`docs/plugin-api.md`](docs/plugin-api.md) — kontrak plugin
- [`docs/independent-implementation.md`](docs/independent-implementation.md) — aturan proses
  implementasi independen
  (**wajib dibaca kontributor**)

## Kontribusi

Kontribusi diterima dengan satu aturan keras: **proses implementasi independen**. Jangan
menyalin atau menerjemahkan kode dari hasil decompile binary pihak ketiga mana
pun, termasuk proyek reverse engineering — maupun lewat asisten AI. Perilaku game
diimplementasikan dari dokumentasi format publik dan observasi kotak hitam. Detail
lengkap di [`docs/independent-implementation.md`](docs/independent-implementation.md).

## Lisensi

MIT — lihat [`LICENSE`](LICENSE).
