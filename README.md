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

Kompiler tidak lagi dirilis sebagai biner terpisah — fungsinya sudah ada di
dalam APK.

## Menu & kompiler di dalam aplikasi

Alur masuk setelah loading:

- **OBB belum ada** → halaman **Kompiler data modpack** (nyatu dengan tombol
  *MUAT ULANG (RELOG)* — tekan setelah compile selesai).
- **OBB terdeteksi** → **menu game** bergaya game acuan: tombol **TERUSKAN** /
  **MULAI BARU** (loading data → halaman gameplay), **MUAT PERMAINAN**
  (deteksi data save), **SETELAN**, dan **MOD** (menyusul). Latar & tombol
  diambil **dari aset di OBB milik user** (nama tekstur ditemukan saat
  runtime); bila tidak ada, fallback ke desain sendiri.

Kompiler: pilih **folder asal** (isi data modpack, mis. salinan
`Android/data/<paket>/files`) saja — **tanpa pilihan output**. Hasil selalu:

- nama: **`main.<versi>.id.sarust.app.obb`** (penamaan OBB standar Android,
  `<versi>` = versionCode; folder dibuat otomatis)
- lokasi: **`Android/obb/id.sarust.app/`**
- bonus: `build-report.txt`

Bila OBB belum ada, halaman kompiler menampilkan pemberitahuan; tekan
**MUAT ULANG (RELOG)** untuk masuk menu setelah compile. Jika aplikasi crash,
catatannya ditulis ke `sarust/logs/` (crash-*.txt / panic-*.txt).

**Struktur di perangkat:**

```
/storage/emulated/0/Android/obb/id.sarust.app/
└── main.<versi>.id.sarust.app.obb        hasil kompiler (arsip sarust)
/storage/emulated/0/Android/data/id.sarust.app/files/
├── mods/     mod biasa (.so, .cfg, .dff, .txd, .dll, .zip, ...) — di-scan otomatis
└── saves/    data save — dideteksi halaman MUAT PERMAINAN
/storage/emulated/0/sarust/
└── logs/     crash-*.txt dan panic-*.txt (otomatis bila ada crash)
```

Loader + engine sudah termuat dari APK — folder data cukup berisi mod.

## Memanggil aset by-name

Semua aset punya **nama (path) sendiri** di dalam arsip OBB, jadi cukup:

```rust
let pustaka = Pustaka::buka("Android/obb/id.sarust.app/main.1.id.sarust.app.obb")?;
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

## CLI sarust-packer (opsional, dari sumber)

Untuk keperluan pengembangan di PC, CLI `sarust-packer` masih ada di repo
(`cargo run -p sarust-packer -- build <folder-asal>`), tetapi tidak lagi
dirilis lewat CI — kompile di perangkat lewat aplikasi.

## Penyimpanan di perangkat

```
Android/obb/id.sarust.app/main.<versi>.id.sarust.app.obb   hasil kompiler
Android/data/id.sarust.app/files/{mods, saves}             mod & data save
/sarust/logs/                                              crash & panic log
```

Lihat "Menu & kompiler di dalam aplikasi" di atas untuk detail.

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
