# Plugin API sarust

Status: **M0 — kerangka**. ABI ekspor final (deskriptor `#[repr(C)]`) disahkan
dan ditandai stabil sebelum milestone plugin. Versi API saat ini: **1**
(const `sarust_plugin_api::API_VERSION`).

Plugin adalah modul `cdylib` Rust (`*.so`) yang mengubah perilaku game tanpa
membongkar engine: menambah item menu, mengubah perilaku, atau mengakses data
aset lewat path virtual.

## Membangun plugin

```bash
cargo build --release -p contoh-mod
# hasil: target/release/libcontoh_mod.so
```

Salin ke `/storage/emulated/0/sarust/plugins/` di perangkat. Plugin dibangun
melawan crate `sarust-plugin-api` — versinya harus sama persis dengan versi
crate yang dipakai engine.

## Simbol ekspor wajib

| Simbol | Fungsi | Keterangan |
| --- | --- | --- |
| `sarust_plugin_api_version` | `extern "C" fn() -> u32` | Nilai `API_VERSION` saat plugin dibangun |
| `sarust_plugin_create` | *(M7 — deskriptor `#[repr(C)]` + vtable)* | Pembuat instance plugin |

Engine memanggil `sarust_plugin_api_version` lebih dulu; selisih versi →
plugin **ditolak** dengan pesan jelas (`LoadError::VersionMismatch`), bukan
crash atau perilaku aneh.

## Pemuatan (aturan keamanan)

1. Plugin ditemukan di `/storage/emulated/0/sarust/plugins/*.so`.
2. Disalin ke `filesDir` aplikasi, lalu diatur **read-only**.
3. Hash berkas diverifikasi terhadap manifest di `sarust/data/`.
4. Baru kemudian dimuat (`dlopen`) dan versinya diperiksa.
5. Kegagalan di langkah mana pun → plugin ditolak dengan pesan di UI.

Plugin yang meng-hook offset binary pihak ketiga **tidak kompatibel** dengan
sarust dan tidak akan didukung. Fungsinya ditulis ulang sebagai plugin sarust
berdasarkan kebutuhan yang terlihat (lihat `docs/independent-implementation.md`).

## Event yang tersedia (hook)

| Event | Keterangan |
| --- | --- |
| `Tick { dt }` | Tiap tick logika — jangan memblokir |
| `WorldLoaded` | Dunia selesai dimuat |
| `MenuExtend { menu }` | Sisipkan item menu |
| `AssetRequested { path }` | Engine meminta aset (path virtual) |

Akses data aset memakai **path virtual yang sama** dengan data asli
(lihat `docs/obb-format.md`), sehingga mod yang menimpa file per path tetap
terasa wajar bagi modder.

## Kestabilan API

- Versi API dinaikkan setiap perubahan ABI yang merusak kompatibilitas.
- Fungsi/trait internal engine di luar `sarust-plugin-api` bisa berubah
  kapan saja dan bukan bagian kontrak.
- Sebelum stabil (M7), plugin pihak ketiga sebaiknya dianggap pratinjau.
