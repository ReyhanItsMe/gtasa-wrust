# Format arsip OBB sarust

Versi format: **2** · Implementasi: crate `sarust-archive` (dipakai bersama oleh
packer dan loader engine).

Arsip biner buatan packer yang dibaca engine. Semua angka **little-endian**,
bagian diratakan ke 4 byte. Arsip hanya dibuat di perangkat pengguna dari data
miliknya sendiri — **jangan pernah membagikan** berkas OBB. Nama berkas standar
hasil kompiler: **`main.<versi>.id.sarust.app.obb`** (di folder
`Android/obb/id.sarust.app/` pada perangkat). Penulisan dan pemeriksaan integritas beroperasi **streaming**
(buffer tetap ~256 KiB) supaya aman untuk aset ber-GB di HP.

Spesifikasi ini adalah sumber kebenaran. Versi 1 (entri 32 byte, tanpa
kompresi) DITOLAK oleh loader v2.

## Tata letak berkas

```
[Header 64] [Index] [Tabel nama] [Dictionary zstd] [Data blob] [Footer 24]
```

Urutan persis: header selalu di offset 0; index selalu langsung setelah
header; tabel nama selalu langsung setelah index (dan WAJIB ada); dictionary
(belum dipakai, opsional) menyusul; data blob mengikuti; footer 24 byte
terakhir. Entri index **terurut menaik menurut `name_hash`** sehingga loader
mencari lewat pencarian biner.

## Header (64 byte)

| Offset | Tipe | Field | Keterangan |
| --- | --- | --- | --- |
| 0 | u8[8] | `magic` | `"SARUST\0\0"` |
| 8 | u32 | `format_version` | Harus `2`; versi lain DITOLAK |
| 12 | u32 | `flags` | Lihat tabel flag |
| 16 | u64 | `index_offset` | Posisi index dari awal berkas |
| 24 | u64 | `index_size` | `file_count * 40` |
| 32 | u64 | `dict_offset` | `0` bila tanpa dictionary |
| 40 | u64 | `dict_size` | `0` bila tanpa dictionary |
| 48 | u32 | `file_count` | Jumlah entri |
| 52 | u32 | `header_crc` | CRC-32 (IEEE) 64 byte header dengan slot CRC diisi nol |
| 56 | u64 | `reserved` | Cadangan; harus `0` |

**Flag:**

| Bit | Nama | Keterangan |
| --- | --- | --- |
| 0 | `FLAG_NAME_TABLE` | Tabel nama path — **wajib** di v2 |
| 1 | `FLAG_DICTIONARY` | Dictionary zstd (belum dipakai) |
| 2..31 | — | Cadangan; harus `0` |

## Entri index (40 byte per entri, terurut `name_hash` menaik)

| Field | Tipe | Keterangan |
| --- | --- | --- |
| `name_hash` | u64 | Hash path ternormalisasi (xxh3-64) |
| `offset` | u64 | Posisi data (offset absolut berkas) |
| `packed_size` | u32 | Ukuran terkompres (termasuk tabel chunk bila dipecah) |
| `raw_size` | u32 | Ukuran asli |
| `name_offset` | u32 | Posisi path di tabel nama (relatif awal tabel) |
| `crc` | u32 | CRC-32 (IEEE) data **asli** (setelah dekompresi) |
| `kind` | u8 | Jenis aset (tabel di bawah) |
| `codec` | u8 | Kompresi (tabel di bawah) |
| `chunk_log2` | u8 | `0` = utuh; `16..18` = chunk 64-256 KiB |
| `flags` | u8 | Cadangan |
| `reserved` | u32 | Cadangan; harus `0` |

**Codec:** `0` none, `1` zstd, `2` lz4. Nilai lain DITOLAK — loader tidak
boleh menebak cara dekompresi.

**Kind** (informasional; nilai tak dikenal diperlakukan sebagai `0`):

| Nilai | Jenis | Nilai | Jenis |
| --- | --- | --- | --- |
| 0 | unknown | 5 | audio |
| 1 | texture | 6 | script |
| 2 | model | 7 | mapdata (IDE/IPL) |
| 3 | collision | 8 | config/teks |
| 4 | animation | 9 | archive (IMG; dibongkar pada iterasi packer berikutnya) |

## Tabel nama (wajib)

Selalu langsung setelah index. Isinya urutan string UTF-8 yang masing-masing
diakhiri byte `NUL`, satu string per entri, urut sama dengan entri index.
`name_offset` entri = posisi byte string tersebut relatif terhadap awal tabel.
Tabel dibulatkan ke kelipatan 4 byte di akhir.

Path lengkap **selalu** disimpan: dibutuhkan untuk penimpaan `patch`, daftar
isi, plugin, dan deteksi tabrakan hash. Loader memverifikasi
`xxh3_64(nama) == name_hash` untuk tiap entri saat membuka arsip.

## Data blob

- Data tiap entri diletakkan pada offset yang diratakan ke kelipatan **4**;
  padding berisi nol dan tidak dihitung di `packed_size`.
- **`chunk_log2 == 0` (utuh):** payload = satu blob terkompresi (atau mentah
  bila codec `none`) berukuran `packed_size` yang menghasilkan `raw_size` byte.
- **`chunk_log2 > 0` (chunk):** payload = `[tabel chunk] [chunk0] [chunk1] ...`
  dengan `n = ceil(raw_size / 2^chunk_log2)`; tabel = `n` × `u32` LE berisi
  ukuran terkompres tiap chunk; tiap chunk dikompresi mandiri sesuai `codec`
  dan menghasilkan tepat `2^chunk_log2` byte (chunk terakhir: sisa).
  `packed_size` mencakup tabel chunk.
- Kebijakan packer: audio `mp3`/`ogg`/`opus` disimpan utuh (codec `none`,
  sudah terkompresi); selain itu zstd; aset di atas 512 KiB dipecah chunk
  256 KiB. WAV dikompresi zstd (tanpa konversi ulang).

## Dictionary zstd (belum dipakai)

Dictionary kompresi bersama untuk entri zstd kecil. Posisi dan ukuran dibaca
dari `dict_offset`/`dict_size`; flag bit 1 menandai keberadaannya.

## Footer (24 byte terakhir)

| Tipe | Field | Keterangan |
| --- | --- | --- |
| u64 | `index_hash` | xxh3-64 murni region **index** (`index_size` byte di `index_offset`) |
| u64 | `file_hash` | xxh3-64 **seluruh** berkas sebelum footer |
| u8[8] | `magic` | `"SARUSTF\0"` |

## Hash path

`name_hash = xxh3_64(normalize_path(path))` dengan normalisasi:

1. ganti `\` menjadi `/`,
2. buang awalan `./` (boleh berulang),
3. huruf kecil semua.

Contoh: `Models\Infernus.DFF` ≡ `./models/infernus.dff` → hash sama.
Engine dan plugin meminta aset dengan nama path virtual yang sama seperti
data asli, sehingga mod yang menimpa `models/infernus.dff` tetap bekerja.

Dua path berbeda dengan `name_hash` sama = **galat saat menulis** dengan pesan
tabrakan hash; ganti salah satu nama path.

## Aturan kompatibilitas dan integritas

- `format_version` berbeda → loader **menolak** dengan pesan jelas.
- `header_crc` melindungi header; `crc` entri melindungi tiap aset;
  `index_hash` + `file_hash` footer melindungi index dan seluruh berkas.
  Semuanya diverifikasi sebelum data dipakai; kegagalan = berkas rusak,
  jangan dimainkan.
- Arsip rusak tidak boleh membuat crash: tolak dengan pesan yang bisa
  ditindaklanjuti pengguna.

## Pembagian arsip (FAT32)

Kartu SD berformat FAT32 membatasi 4 GB per berkas. Rencana: packer memecah
keluaran otomatis (belum diimplementasikan; packer memberi peringatan bila
arsip mendekati batas).

## Keamanan dan distribusi

Arsip berisi data game milik pengguna (hasil seleksi + mod miliknya). Arsip
**hanya** dibuat dan disimpan di perangkat pengguna. Dilarang mengunggahnya ke
repo, rilis, artifact CI, atau mana pun. Saat mengekstrak, packer menolak
path berbahaya (`..`, awalan `/`).
