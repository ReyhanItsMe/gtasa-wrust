//! Pustaka aset sarust: memanggil aset dari arsip `sarust.obb` **berdasarkan
//! nama (path)**, membaca database tekstur format mobile game acuan
//! (`name.txt` + `name.x.toc` + `name.x.dat`), dan mendekode tekstur ke RGBA.
//!
//! Prinsip kerja:
//! - Setiap aset disimpan di arsip dengan path aslinya, jadi pemanggilan cukup
//!   `Pustaka::baca("texdb/xyz.dat")` — tanpa perlu menghafal urutan/posisi.
//! - Nama tekstur di dalam database dibaca saat runtime dari file `.txt` master
//!   milik user (bukan di-hardcode), jadi mod apa pun ikut terbaca.
//! - Seluruh parsing mengikuti spesifikasi format publik; implementasi
//!   independen.

pub mod pustaka;
pub mod texdb;

pub use pustaka::{Database, Pustaka, Tekstur};
pub use texdb::GalatTexdb;
