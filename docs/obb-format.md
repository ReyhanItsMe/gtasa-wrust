# Format arsip OBB sarust

Versi format: **1** · Status: M0 (codec `none`; kompresi dan dictionary M1)

Arsip biner buatan packer yang dibaca engine. Semua angka **little-endian**,
bagian diratakan ke 4 atau 16 byte. Arsip hanya dibuat di perangkat pengguna
dari data miliknya sendiri — **jangan pernah membagikan** berkas OBB.

Spesifikasi ini adalah sumber kebenaran; implementasi ada di crate
`sarust-archive` (dipakai bersama oleh packer dan loader).

## Tata letak berkas

```
[Header 64] [Index] [Tabel nama] [Dictionary zstd] [Data blob] [Footer 16]
```

Urutan persis: header selalu di offset 0; index selalu langsung setelah
header; tabel nama (bila ada) selalu langsung setelah index; dictionary
(M1, opsional) menyusul; data blob mengikuti; footer 16 byte terakhir.

## Header (64 byte)

| Offset | Tipe | Field | Keterangan |
| --- | --- | --- | --- |
| 0 | u8[8] | `magic` | `"SARUST\0\0"` |
| 8 | u32 | `format_version` | Harus `1`; versi lain DITOLAK |
| 12 | u32 | `flags` | Lihat tabel flag |
| 16 | u64 | `index_offset` | Posisi index dari awal berkas |
| 24 | u64 | `index_size` | `file_count * 32` |
| 32 | u64 | `dict_offset` | `0` bila tanpa dictionary |
| 40 | u64 | `dict_size` | `0` bila tanpa dictionary |
| 48 | u32 | `file_count` | Jumlah entri |
| 52 | u32 | `header_crc` | CRC-32 (IEEE) 64 byte header dengan slot CRC diisi nol |
| 56 | u64 | `reserved` | Cadangan; harus `0` |

**Flag:**

| Bit | Nama | Keterangan |
| --- | --- | --- |
| 0 | `FLAG_NAME_TABLE` | Arsip menyimpan tabel nama path |
| 1 | `FLAG_DICTIONARY` | Arsip menyimpan dictionary zstd (M1) |
| 2..31 | — | Cadangan; harus `0` |

## Entri index (32 byte per entri)

| Field | Tipe | Keterangan |
| --- | --- | --- |
| `name_hash` | u64 | Hash path ternormalisasi (xxh3-64) |
| `offset` | u64 | Posisi data di data blob (offset absolut berkas) |
| `packed_size` | u32 | Ukuran terkompres (codec `none`: = `raw_size`) |
| `raw_size` | u32 | Ukuran asli |
| `kind` | u8 | Jenis aset (tabel di bawah) |
| `codec` | u8 | Kompresi (tabel di bawah) |
| `chunk_size` | u16 | `0` bila tidak dipecah; >0 = tabel chunk di awal data (M1) |
| `crc` | u32 | CRC-32 (IEEE) data **asli** (setelah dekompresi) |

**Codec:** `0` none, `1` zstd (aset jarang dipakai), `2` lz4 (sering diakses).
Nilai lain DITOLAK — loader tidak boleh menebak cara dekompresi.

**Kind** (informasional; nilai tak dikenal diperlakukan sebagai `0`):

| Nilai | Jenis | Nilai | Jenis |
| --- | --- | --- | --- |
| 0 | unknown | 5 | audio |
| 1 | texture | 6 | script |
| 2 | model | 7 | mapdata (IDE/IPL) |
| 3 | collision | 8 | config/teks |
| 4 | animation | 9 | archive (IMG, dibongkar di M1) |

## Tabel nama (opsional, flag bit 0)

Selalu langsung setelah index. Format:

```
u32 count                        (= file_count)
count kali:
    u16 len
    u8[len] byte nama (UTF-8)    // path ternormalisasi
    padding ke kelipatan 4 byte  // termasuk 2 byte len dalam perataan
```

Rekaman ke-*i* adalah nama entri index ke-*i*. Tabel ini hanya untuk
kemudahan debug/inspeksi; pencarian resmi selalu lewat `name_hash`.

## Dictionary zstd (opsional, M1)

Dictionary kompresi bersama untuk entri zstd. Posisi dan ukuran dibaca dari
`dict_offset`/`dict_size`. Flag bit 1 menandai keberadaannya.

## Data blob

- Data tiap entri diletakkan pada offset yang diratakan ke kelipatan **4**
  (16 untuk tekstur di M1); padding berisi nol dan tidak dihitung di
  `packed_size`.
- Aset besar dapat dipecah menjadi chunk (`chunk_size` > 0) dengan tabel
  offset di awal data entri untuk baca acak (M1).

## Footer (16 byte terakhir)

| Tipe | Field | Keterangan |
| --- | --- | --- |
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

## Aturan kompatibilitas dan integritas

- `format_version` berbeda → loader **menolak** dengan pesan jelas.
- `header_crc` melindungi header; `crc` entri melindungi tiap aset;
  `file_hash` footer melindungi seluruh berkas. Ketiganya diverifikasi
  sebelum data dipakai; kegagalan = berkas rusak, jangan dimainkan.
- OBB rusak tidak boleh membuat crash: tolak dengan pesan yang bisa
  ditindaklanjuti pengguna.

## Pembagian arsip (FAT32)

Kartu SD berformat FAT32 membatasi 4 GB per berkas. Packer memecah keluaran
menjadi `main.obb`, `patch.obb`, dst. (M1: pemecahan otomatis dan merata).

## Keamanan dan distribusi

Arsip berisi data game milik pengguna (hasil konversi + mod miliknya).
Arsip **hanya** dibuat dan disimpan di perangkat pengguna. Dilarang
mengunggahnya ke repo, rilis, artifact CI, atau mana pun.
