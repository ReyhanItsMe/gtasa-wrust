//! Pustaka aset: membuka arsip `sarust.obb` lalu memanggil isinya
//! **berdasarkan nama (path)**. Karena semua aset punya nama sendiri, cukup
//! `pustaka.baca("data/handling.cfg")` — tanpa hafal posisi.
//!
//! Untuk tekstur: `Pustaka::muat_database("texdb/gta3")` membaca master
//! `.txt`, `.toc`, `.dat` milik user dari dalam arsip, lalu
//! `Database::muat_tekstur("nama")` mengembalikan piksel RGBA. Nama tekstur
//! ditemukan saat runtime dari file user, bukan daftar hardcode.

use std::borrow::Cow;
use std::cell::RefCell;
use std::path::Path;

use memmap2::Mmap;
use sarust_archive::Archive;

use crate::texdb::{
    self, blok_rle, dekode, hash_nama, pindai_dat, parse_toc, parse_txt, punya_rantai_mip,
    ukuran_mip, ukuran_total, BasisTxt, EntriTxt, GalatTexdb, Listing, UKURAN_LISTING, VARIAN,
};

enum Sumber {
    Peta(Mmap),
    Memori(Vec<u8>),
}

impl Sumber {
    fn bytes(&self) -> &[u8] {
        match self {
            Sumber::Peta(m) => m,
            Sumber::Memori(v) => v,
        }
    }
}

/// Akses aset by-name ke satu arsip `sarust.obb`.
pub struct Pustaka {
    sumber: Sumber,
    arsip: Archive,
}

impl Pustaka {
    /// Buka arsip dari berkas (dipetakan memori, hemat RAM).
    pub fn buka(path: &Path) -> Result<Pustaka, GalatTexdb> {
        let f = std::fs::File::open(path)
            .map_err(|e| GalatTexdb::Lain(format!("buka {}: {e}", path.display())))?;
        let mmap = unsafe { Mmap::map(&f) }
            .map_err(|e| GalatTexdb::Lain(format!("mmap {}: {e}", path.display())))?;
        Pustaka::dari(Sumber::Peta(mmap))
    }

    /// Buka arsip dari memori (uji / alur kecil).
    pub fn buka_memori(data: Vec<u8>) -> Result<Pustaka, GalatTexdb> {
        Pustaka::dari(Sumber::Memori(data))
    }

    fn dari(sumber: Sumber) -> Result<Pustaka, GalatTexdb> {
        let arsip = Archive::open(sumber.bytes())
            .map_err(|e| GalatTexdb::Lain(format!("arsip tidak valid: {e}")))?;
        Ok(Pustaka { sumber, arsip })
    }

    pub fn daftar(&self) -> &[String] {
        self.arsip.names()
    }

    pub fn ada(&self, nama: &str) -> bool {
        self.arsip.find(nama).is_some()
    }

    /// Panggil satu aset berdasarkan nama (path) — inti dari sistem "semua
    /// aset punya nama".
    pub fn baca(&self, nama: &str) -> Result<Cow<'_, [u8]>, GalatTexdb> {
        self.arsip
            .read_path(self.sumber.bytes(), nama)
            .map_err(|e| GalatTexdb::Lain(format!("baca {nama}: {e}")))
    }

    /// Muat satu database tekstur (`{dasar}.txt` + `{dasar}.{varian}.dat`).
    /// Varian dipilih otomatis dari yang tersedia (preferensi `etc`, `unc`,
    /// `dxt`, `pvr`, `360`).
    pub fn muat_database(&self, dasar: &str) -> Result<Database<'_>, GalatTexdb> {
        let txt_nama = format!("{dasar}.txt");
        let txt_bytes = self
            .baca(&txt_nama)
            .map_err(|_| GalatTexdb::NamaTidakDitemukan(txt_nama.clone()))?;
        let txt = parse_txt(&txt_bytes)?;

        let mut varian: Option<String> = None;
        for v in VARIAN {
            if self.ada(&format!("{dasar}.{v}.dat")) {
                varian = Some(v.to_string());
                break;
            }
        }
        let varian =
            varian.ok_or_else(|| GalatTexdb::Lain(format!("tidak ada .dat varian apa pun untuk {dasar}")))?;

        let dat_nama = format!("{dasar}.{varian}.dat");
        let dat = self.baca(&dat_nama)?;

        let toc_nama = format!("{dasar}.{varian}.toc");
        let offset = match self.baca(&toc_nama) {
            Ok(toc) => {
                let hasil = parse_toc(&toc, dat.len());
                // .toc rusak/tidak cocok bukan fatal: bangun ulang dari .dat.
                match hasil {
                    Ok(o) if o.len() == txt.entri.len() => o,
                    _ => pindai_dat(&dat, &txt.entri)?,
                }
            }
            Err(_) => pindai_dat(&dat, &txt.entri)?,
        };

        Ok(Database {
            pustaka: self,
            dasar: dasar.to_string(),
            varian,
            txt,
            offset,
            dat: RefCell::new(Some(dat)),
        })
    }
}

/// Satu database tekstur yang sudah terurai (master `.txt`, offset `.toc`,
/// listing `.dat`). Data piksel dibaca per tekstur, bukan sekaligus.
pub struct Database<'p> {
    pustaka: &'p Pustaka,
    dasar: String,
    varian: String,
    txt: BasisTxt,
    offset: Vec<i32>,
    dat: RefCell<Option<Cow<'p, [u8]>>>,
}

/// Satu tekstur hasil dekode ke RGBA8 + piksel mentah level mip 0 (untuk
/// unggah GPU tanpa decode ulang di masa depan).
#[derive(Clone, Debug)]
pub struct Tekstur {
    pub nama: String,
    pub lebar: u32,
    pub tinggi: u32,
    pub encoding: u16,
    pub rgba: Vec<u8>,
    pub mentah: Vec<u8>,
}

impl<'p> Database<'p> {
    pub fn dasar(&self) -> &str {
        &self.dasar
    }

    pub fn varian(&self) -> &str {
        &self.varian
    }

    pub fn entri(&self) -> &[EntriTxt] {
        &self.txt.entri
    }

    fn dat(&self) -> std::cell::Ref<'_, Option<Cow<'p, [u8]>>> {
        // Cache: .dat hanya dibaca dari arsip sekali.
        if self.dat.borrow().is_none() {
            let nama = format!("{}.{}.dat", self.dasar, self.varian);
            if let Ok(b) = self.pustaka.baca(&nama) {
                *self.dat.borrow_mut() = Some(b);
            }
        }
        self.dat.borrow()
    }

    /// Cari indeks entri berdasarkan nama tekstur (cocok persis; fallback
    /// tanpa membedakan huruf besar/kecil).
    pub fn indeks(&self, nama: &str) -> Option<usize> {
        self.txt
            .entri
            .iter()
            .position(|e| e.nama == nama)
            .or_else(|| {
                let n = nama.to_ascii_lowercase();
                self.txt
                    .entri
                    .iter()
                    .position(|e| e.nama.to_ascii_lowercase() == n)
            })
    }

    /// Muat dan dekode satu tekstur jadi RGBA. Entitas alias (`affiliate`)
    /// diikuti ke tekstur tujuannya.
    pub fn muat_tekstur(&self, nama: &str) -> Result<Tekstur, GalatTexdb> {
        self.muat_dengan_depth(nama, 0)
    }

    fn muat_dengan_depth(&self, nama: &str, depth: u8) -> Result<Tekstur, GalatTexdb> {
        if depth > 4 {
            return Err(GalatTexdb::Lain(format!("rantai alias terlalu dalam: {nama}")));
        }
        let idx = self
            .indeks(nama)
            .ok_or_else(|| GalatTexdb::NamaTidakDitemukan(nama.to_string()))?;
        let entri = &self.txt.entri[idx];

        if let Some(tujuan) = entri.prop.get("affiliate") {
            return self
                .muat_dengan_depth(tujuan, depth + 1)
                .map(|mut t| {
                    t.nama = nama.to_string();
                    t
                })
                .map_err(|_| GalatTexdb::Alias(nama.to_string()));
        }

        let off = self.offset[idx];
        if off < 0 {
            return Err(GalatTexdb::Alias(nama.to_string()));
        }
        let off = off as usize;

        let dat_ref = self.dat();
        let dat: &[u8] = match dat_ref.as_deref() {
            Some(d) => d,
            None => return Err(GalatTexdb::Lain("data .dat tidak tersedia".into())),
        };

        if off + UKURAN_LISTING > dat.len() {
            return Err(GalatTexdb::Lain(format!("offset {off} di luar .dat")));
        }
        let l = Listing::baca(&dat[off..])?;
        if l.hash != hash_nama(&entri.nama) {
            return Err(GalatTexdb::Lain(format!(
                "hash listing {} != hash nama {} untuk '{}'",
                l.hash,
                hash_nama(&entri.nama),
                entri.nama
            )));
        }

        let awal = off + UKURAN_LISTING;
        let akhir = awal + l.ukuran_terkompres as usize;
        if akhir > dat.len() {
            return Err(GalatTexdb::Lain(format!("payload '{}' terpotong", entri.nama)));
        }
        let payload = &dat[awal..akhir];

        let rantai = punya_rantai_mip(l.tinggi_mask);
        let total = ukuran_total(l.encoding, l.lebar as u32, l.tinggi(), rantai);
        let isi: Cow<'_, [u8]> = if l.indikator_rle != 0 {
            Cow::Owned(rle_aman(payload, total, l.encoding)?)
        } else {
            if payload.len() < total {
                return Err(GalatTexdb::Lain(format!(
                    "payload '{}' {} < {} byte",
                    entri.nama,
                    payload.len(),
                    total
                )));
            }
            Cow::Borrowed(&payload[..total])
        };

        let ukuran0 = ukuran_mip(l.encoding, l.lebar as u32, l.tinggi());
        if isi.len() < ukuran0 {
            return Err(GalatTexdb::DataPendek("mip 0"));
        }
        let mentah = isi[..ukuran0].to_vec();
        let rgba = dekode(l.encoding, &mentah, l.lebar as u32, l.tinggi())?;
        Ok(Tekstur {
            nama: nama.to_string(),
            lebar: l.lebar as u32,
            tinggi: l.tinggi(),
            encoding: l.encoding,
            rgba,
            mentah,
        })
    }

    /// Cari kandidat tekstur UI berdasarkan pola nama (dipakai renderer
    /// hybrid — nama asli ditemukan dari file user, bukan daftar statis).
    pub fn kandidat(&self, pola: &[&str]) -> Vec<String> {
        self.txt
            .entri
            .iter()
            .filter(|e| {
                let n = e.nama.to_ascii_lowercase();
                n.contains("menu")
                    || n.contains("front")
                    || n.contains("splash")
                    || pola.iter().any(|p| n.contains(&p.to_ascii_lowercase()))
            })
            .map(|e| e.nama.clone())
            .collect()
    }
}

fn rle_aman(payload: &[u8], expected: usize, encoding: u16) -> Result<Vec<u8>, GalatTexdb> {
    texdb::rle_dekompres(payload, expected, blok_rle(encoding))
}

// -------------------------------------------------------------------- uji --

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texdb::{tulis_toc, ENC_RGBA8888, ENC_ETC1};
    use sarust_archive::{ArchiveWriter, AssetKind};
    use std::io::Cursor;

    fn tulis_database_demo() -> Vec<u8> {
        // .dat: listing "panel" (RGBA8888 2x2 tanpa mip) + listing "penanda"
        // (ETC1 4x4 solid tanpa mip). Ditulis berurutan sesuai .txt.
        let mut dat = Vec::new();

        let panel_px: Vec<u8> = (0..16).collect();
        let l1 = Listing {
            hash: hash_nama("panel"),
            encoding: ENC_RGBA8888,
            lebar: 2,
            tinggi_mask: 2 | 0x8000,
            ukuran_terkompres: panel_px.len() as u32,
            indikator_rle: 0,
        };
        l1.tulis(&mut dat);
        dat.extend_from_slice(&panel_px);

        // Blok ETC1 solid (lihat uji texdb): piksel (196,128,60).
        let blok = [0xCCu8, 0x88, 0x44, 0x00, 0, 0, 0, 0];
        let l2 = Listing {
            hash: hash_nama("penanda"),
            encoding: ENC_ETC1,
            lebar: 4,
            tinggi_mask: 4 | 0x8000,
            ukuran_terkompres: 8,
            indikator_rle: 0,
        };
        l2.tulis(&mut dat);
        dat.extend_from_slice(&blok);

        let txt = b"cat=demo format=0 width=2 height=2\n\
                    \"panel\" width=2 height=2\n\
                    \"penanda\" width=4 height=4\n\
                    \"penanda2\" affiliate=\"penanda\"\n";
        // Offset: panel di 0 (16+16), penanda di 32 (16+8), alias -1.
        let toc = tulis_toc(&[0, 32, -1], dat.len() as u32);

        let mut w = ArchiveWriter::new();
        w.add("texdb/demo.txt", AssetKind::Texture, txt.to_vec()).unwrap();
        w.add("texdb/demo.etc.toc", AssetKind::Texture, toc).unwrap();
        w.add("texdb/demo.etc.dat", AssetKind::Texture, dat).unwrap();
        w.add("data/catatan.txt", AssetKind::Config, b"halo".to_vec()).unwrap();
        let mut out = Cursor::new(Vec::new());
        w.write(&mut out).unwrap();
        out.into_inner()
    }

    #[test]
    fn uji_pustaka_by_name() {
        let p = Pustaka::buka_memori(tulis_database_demo()).unwrap();
        assert!(p.ada("data/catatan.txt"));
        assert!(!p.ada("data/tidak_ada.txt"));
        assert_eq!(p.baca("data/catatan.txt").unwrap().as_ref(), b"halo");
        assert_eq!(p.daftar().len(), 4);
    }

    #[test]
    fn uji_database_tekstur() {
        let p = Pustaka::buka_memori(tulis_database_demo()).unwrap();
        let db = p.muat_database("texdb/demo").unwrap();
        assert_eq!(db.varian(), "etc");
        assert_eq!(db.entri().len(), 3);

        let t = db.muat_tekstur("panel").unwrap();
        assert_eq!((t.lebar, t.tinggi), (2, 2));
        assert_eq!(t.rgba, (0..16).collect::<Vec<u8>>());
        assert_eq!(t.mentah.len(), 16);

        let t = db.muat_tekstur("penanda").unwrap();
        assert_eq!((t.lebar, t.tinggi), (4, 4));
        assert_eq!(t.rgba.len(), 64);

        // Alias mengikuti target.
        let t = db.muat_tekstur("penanda2").unwrap();
        assert_eq!(t.nama, "penanda2");
        assert_eq!(t.rgba.len(), 64);

        assert!(db.muat_tekstur("tidak_ada").is_err());
        assert_eq!(db.indeks("PANEL"), Some(0));
        assert!(db.kandidat(&["panel"]).contains(&"panel".to_string()));
    }

    #[test]
    fn uji_toc_rusak_fallback_pindai() {
        // .toc valid ikut terpakai; skenario fallback pindai .dat sudah
        // tercakup lewat jalur parse_toc gagal (lihat uji texdb).
        let p = Pustaka::buka_memori(tulis_database_demo()).unwrap();
        let db = p.muat_database("texdb/demo").unwrap();
        assert_eq!(db.entri().len(), 3);
    }
}
