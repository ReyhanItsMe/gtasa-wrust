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
# Folder asal = isi data modpack (mis. salinan Android/data/<paket>/files)
scripts/pack.sh build ./aset-game
# -> data/aset-game/sarust.obb + build-report.txt (salin ke perangkat)

# Mode satu-folder (arsip ditulis di folder asal itu sendiri):
scripts/pack.sh build ./aset-game --out ./aset-game

# Primitif kemas mentah tanpa seleksi / verifikasi / inspeksi / ekstrak
scripts/pack.sh pack ./aset-game ./out/sarust.obb
scripts/pack.sh verify ./data/aset-game/sarust.obb
scripts/pack.sh list ./data/aset-game/sarust.obb
scripts/pack.sh extract ./data/aset-game/sarust.obb ./out/ekstrak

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
| `sarust-packer-aarch64-linux-android` | Android (Termux) | `.tar.gz` (biner Bionic) |

Paket `.deb` memasang `sarust-packer` ke `/usr/bin` + dokumentasi di
`/usr/share/doc/sarust-packer`; tarball memakai layout `bin/` + `docs/`.

## Kompiler di dalam aplikasi

APK sarust sudah membawa kompiler asetnya sendiri — **tanpa PC, tanpa Termux**.
Di menu utama: tekan **Pilih** pada baris *Asal* (folder **data modpack** — isi
`Android/data/<paket>/files`) dan *Output* (default: `sarust/data/sarust/`),
lalu tekan **Mulai compile**. Tersedia progress bar + status per berkas;
hasilnya **`sarust.obb`** + `build-report.txt`, aturan seleksi varian GPU sama
persis dengan CLI. Jika aplikasi crash, catatannya ditulis ke `sarust/logs/`.

## Memanggil aset by-name

Semua aset punya **nama (path) sendiri** di dalam `sarust.obb`, jadi cukup:

```rust
let pustaka = Pustaka::buka("sarust/data/sarust/sarust.obb")?;
let data = pustaka.baca("data/handling.cfg")?;      // aset apa pun, by-name
let db = pustaka.muat_database("texdb/gta3")?;      // database tekstur
let t = db.muat_tekstur("nama_tekstur")?;           // -> piksel RGBA
```

- Nama tekstur dibaca **saat runtime** dari master `.txt` milik user (bukan
  daftar hardcode) — mod apa pun otomatis kebaca.
- Dekode: RGBA8888/4444/5551/565/LA8, DXT1/5, ETC1, PVRTC 2/4bpp (+RLE).
- Menu engine memakai sumber tampilan **hybrid**: tekstur user dipakai bila
  ada, fallback desain sendiri bila tidak. Pratinjau:
  `cargo run -p sarust-engine --example menu_preview -- menu-preview.png`

Lihat `crates/assets` (pustaka + format database tekstur) dan
`crates/engine/src/menu.rs` (komposisi menu independen).

## Alternatif: packer dari Termux atau PC

Packer juga tersedia sebagai biner Android (`aarch64-linux-android`) yang bisa
dijalankan langsung dari Termux di HP.

```bash
# 1. Siapkan Termux + izin storage
pkg install tar unzip
termux-setup-storage

# 2. Ambil artefak sarust-packer-aarch64-linux-android dari halaman Actions
#    (unduh lewat browser HP), lalu ekstrak ke HOME — jangan di /sdcard
#    (partisi noexec, biner tidak bisa dieksekusi):
cd ~ && mkdir -p bin
tar -xzf ~/storage/download/sarust-packer-*-aarch64-linux-android.tar.gz
cp sarust-packer-*-aarch64-linux-android/bin/sarust-packer ~/bin/
chmod +x ~/bin/sarust-packer

# 3. Siapkan folder asal (isi OBB + modpack) di folder yang bisa dibaca.
#    Android/data tidak bisa diakses langsung di Android 11+ (PRD 7.1) —
#    salin/ekstrak isinya lebih dulu. OBB = arsip zip:
mkdir -p ~/kerja && cd ~/kerja
unzip -q ~/storage/shared/Android/obb/<paket>/main.*.obb  -d <folder-asal>
unzip -q ~/storage/shared/Android/obb/<paket>/patch.*.obb -d <folder-asal>
# lalu timpa dengan isi modpack milikmu bila ada

# 4. Build arsip langsung ke folder perangkat:
~/bin/sarust-packer build <folder-asal> \
    --out ~/storage/shared/sarust/data/sarust
```

Biner CI di-link terhadap Bionic Android (API 24+) sehingga langsung jalan di
Termux. Alternatif tanpa unduh artefak — compile dari sumber di HP:

```bash
pkg install git rust clang make
git clone https://github.com/reyhanitsme/gtasa-wrust && cd gtasa-wrust
cargo build --release -p sarust-packer
# hasil: target/release/sarust-packer
```

## Penyimpanan di perangkat

```
/storage/emulated/0/sarust/
├── data/     <nama>/sarust.obb + build-report.txt — hasil kompiler (data modpack)
├── logs/     crash-*.txt dan panic-*.txt (diisi otomatis bila ada crash)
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
