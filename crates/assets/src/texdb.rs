//! Format database tekstur mobile (game acuan): `name.txt` (master metadata),
//! `name.x.toc` (tabel offset), `name.x.dat` (listing + data piksel).
//! `x` = varian format (`etc`, `dxt`, `pvr`, `360`, `unc`).
//!
//! Seluruh tata letak byte mengikuti spesifikasi format publik. Nilai konstanta
//! `ENC_*` adalah enum GL standar industri. Implementasi independen.

use std::fmt;

// ---------------------------------------------------------------- encoding --
// Nilai enum OpenGL standar untuk tipe encoding per tekstur.

pub const ENC_RGBA8888: u16 = 0x1401;
pub const ENC_RGBA4444: u16 = 0x8033;
pub const ENC_RGB565: u16 = 0x8363;
pub const ENC_RGBA5551: u16 = 0x8034; // GL_UNSIGNED_SHORT_5_5_5_1
pub const ENC_LA8: u16 = 0x190A; // GL_LUMINANCE_ALPHA (1 byte L + 1 byte A)
pub const ENC_DXT1: u16 = 0x83F0;
pub const ENC_DXT5: u16 = 0x83F3;
pub const ENC_ETC1: u16 = 0x8D64; // GL_ETC1_RGB8_OES (8 byte per blok 4x4)
pub const ENC_PVRTC2_RGB: u16 = 0x8C01;
pub const ENC_PVRTC4_RGBA: u16 = 0x8C02;

/// Nama varian file yang dikenal, urutan preferensi untuk pemakaian umum.
pub const VARIAN: &[&str] = &["etc", "unc", "dxt", "pvr", "360"];

// ------------------------------------------------------------------- galat --

#[derive(Debug)]
pub enum GalatTexdb {
    DataPendek(&'static str),
    TocTidakCocok { dinyatakan: u32, aktual: usize },
    RleRusak(String),
    EncodingTidakDikenal(u16),
    NamaTidakDitemukan(String),
    Alias(String),
    Lain(String),
}

impl fmt::Display for GalatTexdb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GalatTexdb::DataPendek(a) => write!(f, "data {a} terlalu pendek"),
            GalatTexdb::TocTidakCocok { dinyatakan, aktual } => {
                write!(f, "ukuran .dat di .toc ({dinyatakan}) != aktual ({aktual})")
            }
            GalatTexdb::RleRusak(s) => write!(f, "payload RLE rusak: {s}"),
            GalatTexdb::EncodingTidakDikenal(e) => write!(f, "encoding tidak dikenal: 0x{e:04X}"),
            GalatTexdb::NamaTidakDitemukan(n) => write!(f, "tekstur tidak ada: {n}"),
            GalatTexdb::Alias(n) => write!(f, "{n} adalah alias (tanpa data piksel)"),
            GalatTexdb::Lain(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for GalatTexdb {}

type Hasil<T> = Result<T, GalatTexdb>;

// ------------------------------------------------------------------- hash --
// Hash 16-bit nama tekstur (dipakai untuk mencocokkan listing .dat dengan
// entri .txt). Algoritma dari spesifikasi format publik.

pub fn hash_nama(name: &str) -> u16 {
    let mut h: u32 = 0;
    for &b in name.as_bytes() {
        let x = h.wrapping_shl(5).wrapping_add(b as u32);
        h = h.wrapping_add(x);
    }
    h.wrapping_add(h >> 5) as u16
}

// ------------------------------------------------------------- ukuran mip --

/// Ukuran data ter-encoding satu level mip.
pub fn ukuran_mip(encoding: u16, w: u32, h: u32) -> usize {
    let (wu, hu) = (w as usize, h as usize);
    let blok = ((wu + 3) / 4).max(1) * ((hu + 3) / 4).max(1);
    match encoding {
        ENC_RGBA8888 => wu * hu * 4,
        ENC_RGB565 | ENC_RGBA4444 | ENC_RGBA5551 | ENC_LA8 => wu * hu * 2,
        ENC_DXT1 | ENC_ETC1 => blok * 8,
        ENC_DXT5 => blok * 16,
        ENC_PVRTC4_RGBA => wu.max(8) * hu.max(8) / 2,
        ENC_PVRTC2_RGB => wu.max(16) * hu.max(8) / 4,
        _ => 0,
    }
}

pub fn tinggi_dari_mask(mask: u16) -> u32 {
    (mask & 0x7FFF) as u32
}

/// Bit teratas mask tinggi = 1 berarti rantai mip dimatikan (hanya level 0).
pub fn punya_rantai_mip(tinggi_mask: u16) -> bool {
    tinggi_mask & 0x8000 == 0
}

/// Total seluruh rantai mip ter-encoding (level 0 + turunannya).
///
/// Pengecualian empiris: untuk DXT non-PS3 rantai berhenti di 4x4 (blok
/// minimum), sementara ETC1/PVRTC menyimpan blok tunggal sampai 1x1.
pub fn ukuran_total(encoding: u16, mut w: u32, mut h: u32, rantai: bool) -> usize {
    let mut total = ukuran_mip(encoding, w, h);
    if !rantai {
        return total;
    }
    let stop_4 = encoding == ENC_DXT1 || encoding == ENC_DXT5;
    while w > 1 || h > 1 {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
        total += ukuran_mip(encoding, w, h);
        if stop_4 && w <= 4 && h <= 4 {
            break;
        }
    }
    total
}

// -------------------------------------------------------------------- RLE --
// Kompresi RLE lossless tambahan pada banyak tekstur. Stream diawali 4 byte
// "kata RLE"; byte kontrol = byte paling tidak signifikan. Grup berikutnya
// berulang: [kontrol][jumlah][blok] untuk pengulangan, atau [blok] literal.

/// Ukuran blok (segmen) RLE per encoding, dengan lantai empiris 4 byte.
pub fn blok_rle(encoding: u16) -> usize {
    let b = match encoding {
        ENC_DXT1 | ENC_ETC1 => 8,
        ENC_DXT5 => 16,
        ENC_PVRTC2_RGB => 32,
        ENC_PVRTC4_RGBA => 16,
        ENC_RGB565 | ENC_RGBA4444 | ENC_RGBA5551 => 2,
        _ => 4,
    };
    b.max(4)
}

pub fn rle_dekompres(stored: &[u8], expected: usize, blok: usize) -> Hasil<Vec<u8>> {
    if stored.len() < 4 {
        return Err(GalatTexdb::RleRusak("payload < 4 byte".into()));
    }
    let kontrol = stored[0]; // little-endian: LSB kata RLE
    let blok = blok.max(4);
    let mut out = Vec::with_capacity(expected.min(1 << 24));
    let mut pos = 4;
    while pos < stored.len() && out.len() < expected {
        if stored[pos] != kontrol {
            let salin = blok.min(expected - out.len());
            if pos + salin > stored.len() {
                return Err(GalatTexdb::RleRusak("stream literal terpotong".into()));
            }
            out.extend_from_slice(&stored[pos..pos + salin]);
            pos += blok;
        } else {
            if pos + 2 + blok > stored.len() {
                return Err(GalatTexdb::RleRusak("stream ulang terpotong".into()));
            }
            let jumlah = stored[pos + 1];
            pos += 2;
            for _ in 0..jumlah {
                if out.len() >= expected {
                    break;
                }
                let salin = blok.min(expected - out.len());
                out.extend_from_slice(&stored[pos..pos + salin]);
            }
            pos += blok;
        }
    }
    if out.len() < expected {
        return Err(GalatTexdb::RleRusak(format!(
            "hasil {} byte, diharapkan {}",
            out.len(),
            expected
        )));
    }
    out.truncate(expected);
    Ok(out)
}

// ---------------------------------------------------------------- listing --
// Header 16 byte per tekstur di .dat, berurutan sesuai entri .txt.

pub const UKURAN_LISTING: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listing {
    pub hash: u16,
    pub encoding: u16,
    pub lebar: u16,
    pub tinggi_mask: u16,
    pub ukuran_terkompres: u32,
    pub indikator_rle: u32,
}

impl Listing {
    pub fn baca(b: &[u8]) -> Hasil<Listing> {
        if b.len() < UKURAN_LISTING {
            return Err(GalatTexdb::DataPendek("listing"));
        }
        Ok(Listing {
            hash: u16::from_le_bytes([b[0], b[1]]),
            encoding: u16::from_le_bytes([b[2], b[3]]),
            lebar: u16::from_le_bytes([b[4], b[5]]),
            tinggi_mask: u16::from_le_bytes([b[6], b[7]]),
            ukuran_terkompres: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            indikator_rle: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        })
    }

    pub fn tulis(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.hash.to_le_bytes());
        out.extend_from_slice(&self.encoding.to_le_bytes());
        out.extend_from_slice(&self.lebar.to_le_bytes());
        out.extend_from_slice(&self.tinggi_mask.to_le_bytes());
        out.extend_from_slice(&self.ukuran_terkompres.to_le_bytes());
        out.extend_from_slice(&self.indikator_rle.to_le_bytes());
    }

    pub fn tinggi(&self) -> u32 {
        tinggi_dari_mask(self.tinggi_mask)
    }

    pub fn punya_rantai_mip(&self) -> bool {
        punya_rantai_mip(self.tinggi_mask)
    }
}

// -------------------------------------------------------------------- .toc --
// u32 ukuran .dat (verifikasi) + int32 offset absolut per entri .txt.
// Offset -1 = entri alias (tanpa data).

pub fn parse_toc(b: &[u8], ukuran_dat: usize) -> Hasil<Vec<i32>> {
    if b.len() < 4 {
        return Err(GalatTexdb::DataPendek("toc"));
    }
    let dinyatakan = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    if dinyatakan as usize != ukuran_dat {
        return Err(GalatTexdb::TocTidakCocok {
            dinyatakan,
            aktual: ukuran_dat,
        });
    }
    if (b.len() - 4) % 4 != 0 {
        return Err(GalatTexdb::DataPendek("toc (ekor bukan kelipatan 4)"));
    }
    Ok(b[4..]
        .chunks_exact(4)
        .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

pub fn tulis_toc(offset: &[i32], ukuran_dat: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + offset.len() * 4);
    out.extend_from_slice(&ukuran_dat.to_le_bytes());
    for &o in offset {
        out.extend_from_slice(&o.to_le_bytes());
    }
    out
}

/// Membangun ulang tabel offset dengan memindai .dat (fallback saat .toc
/// tidak ada / tidak cocok). Listing berurutan back-to-back sesuai .txt.
pub fn pindai_dat(dat: &[u8], entri: &[EntriTxt]) -> Hasil<Vec<i32>> {
    let mut offset = Vec::with_capacity(entri.len());
    let mut pos = 0usize;
    for e in entri {
        if e.prop.contains_key("affiliate") {
            offset.push(-1);
            continue;
        }
        if pos + UKURAN_LISTING > dat.len() {
            return Err(GalatTexdb::Lain(format!(
                ".dat berakhir sebelum listing '{}'",
                e.nama
            )));
        }
        let l = Listing::baca(&dat[pos..])?;
        offset.push(pos as i32);
        pos += UKURAN_LISTING + l.ukuran_terkompres as usize;
    }
    Ok(offset)
}

// -------------------------------------------------------------------- .txt --
// Master metadata. Baris kategori (`cat=...`) memuat default + info database;
// baris tekstur diawali nama dalam tanda kutik, diikuti properti `kunci=nilai`.
// Properti `affiliate="lain"` = alias ke tekstur lain (tanpa data).

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntriTxt {
    pub nama: String,
    pub prop: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BasisTxt {
    pub kategori: std::collections::BTreeMap<String, String>,
    pub entri: Vec<EntriTxt>,
}

/// Lepas tanda kutip pada nilai properti (`affiliate="x"` -> `x`).
fn tanpa_kutip(v: &str) -> String {
    v.strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .unwrap_or(v)
        .to_string()
}

fn tokenisasi(baris: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut s = baris.trim();
    while !s.is_empty() {
        if let Some(rest) = s.strip_prefix('"') {
            match rest.find('"') {
                Some(i) => {
                    out.push(rest[..i].to_string());
                    s = rest[i + 1..].trim_start();
                }
                None => {
                    out.push(rest.to_string());
                    s = "";
                }
            }
        } else {
            let i = s.find(char::is_whitespace).unwrap_or(s.len());
            out.push(s[..i].to_string());
            s = s[i..].trim_start();
        }
    }
    out
}

pub fn parse_txt(data: &[u8]) -> Hasil<BasisTxt> {
    let teks = String::from_utf8_lossy(data);
    let mut basis = BasisTxt::default();
    for baris in teks.lines() {
        let baris = baris.trim();
        if baris.is_empty() || baris.starts_with('#') {
            continue;
        }
        let token = tokenisasi(baris);
        if token.is_empty() {
            continue;
        }
        let pertama = &token[0];
        // Baris diawali nama dalam kutik = entri tekstur baru.
        if baris.starts_with('"') {
            basis.entri.push(EntriTxt {
                nama: pertama.clone(),
                prop: token[1..]
                    .iter()
                    .filter_map(|t| t.split_once('='))
                    .map(|(k, v)| (k.to_string(), tanpa_kutip(v)))
                    .collect(),
            });
        } else {
            // Baris properti: kategori bila belum ada entri, else milik entri
            // terakhir (format yang menempatkan properti di baris terpisah).
            let pasangan: std::collections::BTreeMap<String, String> = token
                .iter()
                .filter_map(|t| t.split_once('='))
                .map(|(k, v)| (k.to_string(), tanpa_kutip(v)))
                .collect();
            if pasangan.contains_key("cat") || basis.entri.is_empty() {
                basis.kategori.extend(pasangan);
            } else if let Some(e) = basis.entri.last_mut() {
                e.prop.extend(pasangan);
            }
        }
    }
    Ok(basis)
}

// ------------------------------------------------------------------ dekode --
// Mendekode data piksel level mip 0 ke RGBA8 baris-demi-baris.
// Format sederhana didekode langsung; format terkompres memakai decoder
// pure-Rust (MIT/Apache).

fn u32_ke_rgba(v: u32) -> [u8; 4] {
    // Konvensi crate decoder: tiap u32 memuat ARGB (0xAARRGGBB).
    // Dipastikan empiris lewat uji blok ETC1 solid.
    [
        (v >> 16) as u8,
        (v >> 8) as u8,
        v as u8,
        (v >> 24) as u8,
    ]
}

pub fn dekode(encoding: u16, data: &[u8], w: u32, h: u32) -> Hasil<Vec<u8>> {
    let (w_us, h_us) = (w as usize, h as usize);
    let px = w_us * h_us;
    let mut out = vec![0u8; px * 4];
    match encoding {
        ENC_RGBA8888 => {
            if data.len() < px * 4 {
                return Err(GalatTexdb::DataPendek("rgba8888"));
            }
            out.copy_from_slice(&data[..px * 4]);
        }
        ENC_LA8 => {
            if data.len() < px * 2 {
                return Err(GalatTexdb::DataPendek("la8"));
            }
            for i in 0..px {
                let (l, a) = (data[i * 2], data[i * 2 + 1]);
                out[i * 4..i * 4 + 4].copy_from_slice(&[l, l, l, a]);
            }
        }
        ENC_RGB565 => {
            if data.len() < px * 2 {
                return Err(GalatTexdb::DataPendek("rgb565"));
            }
            for i in 0..px {
                let v = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
                let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
                out[i * 4..i * 4 + 4].copy_from_slice(&[
                    ((r << 3) | (r >> 2)) as u8,
                    ((g << 2) | (g >> 4)) as u8,
                    ((b << 3) | (b >> 2)) as u8,
                    255,
                ]);
            }
        }
        ENC_RGBA4444 => {
            if data.len() < px * 2 {
                return Err(GalatTexdb::DataPendek("rgba4444"));
            }
            for i in 0..px {
                let v = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
                let mut kanal = [0u8; 4];
                for (j, geser) in [12u32, 8, 4, 0].iter().enumerate() {
                    let n = ((v >> geser) & 15) as u8;
                    kanal[j] = (n << 4) | n;
                }
                out[i * 4..i * 4 + 4].copy_from_slice(&kanal);
            }
        }
        ENC_RGBA5551 => {
            if data.len() < px * 2 {
                return Err(GalatTexdb::DataPendek("rgba5551"));
            }
            for i in 0..px {
                let v = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
                let (r, g, b, a) = ((v >> 11) & 31, (v >> 6) & 31, (v >> 1) & 31, v & 1);
                out[i * 4..i * 4 + 4].copy_from_slice(&[
                    ((r << 3) | (r >> 2)) as u8,
                    ((g << 3) | (g >> 2)) as u8,
                    ((b << 3) | (b >> 2)) as u8,
                    if a == 1 { 255 } else { 0 },
                ]);
            }
        }
        ENC_ETC1 | ENC_DXT1 | ENC_DXT5 | ENC_PVRTC2_RGB | ENC_PVRTC4_RGBA => {
            let mut buf = vec![0u32; px];
            let galat = match encoding {
                ENC_ETC1 => texture2ddecoder::decode_etc1(data, w_us, h_us, &mut buf),
                ENC_DXT1 => texture2ddecoder::decode_bc1(data, w_us, h_us, &mut buf),
                ENC_DXT5 => texture2ddecoder::decode_bc3(data, w_us, h_us, &mut buf),
                ENC_PVRTC2_RGB => {
                    texture2ddecoder::decode_pvrtc_2bpp(data, w_us, h_us, &mut buf)
                }
                _ => texture2ddecoder::decode_pvrtc_4bpp(data, w_us, h_us, &mut buf),
            };
            if let Err(e) = galat {
                return Err(GalatTexdb::Lain(format!("gagal dekode: {e}")));
            }
            for (i, &v) in buf.iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&u32_ke_rgba(v));
            }
        }
        e => return Err(GalatTexdb::EncodingTidakDikenal(e)),
    }
    Ok(out)
}

// -------------------------------------------------------------------- uji --

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_hash_nama() {
        // Algoritma spesifikasi: pola deterministik, terpinning nilai.
        assert_eq!(hash_nama("a"), 100);
        assert_eq!(hash_nama("ab"), 3402);
        assert_eq!(hash_nama("kayu"), hash_nama("kayu"));
        assert_ne!(hash_nama("kayu"), hash_nama("batu"));
    }

    #[test]
    fn uji_ukuran_mip_dan_total() {
        assert_eq!(ukuran_mip(ENC_RGBA8888, 4, 4), 64);
        assert_eq!(ukuran_mip(ENC_ETC1, 8, 8), 32);
        assert_eq!(ukuran_mip(ENC_ETC1, 2, 2), 8); // blok minimum 4x4
        assert_eq!(ukuran_mip(ENC_DXT5, 4, 4), 16);
        assert_eq!(ukuran_mip(ENC_PVRTC4_RGBA, 4, 4), 32); // min 8x8 / 2
        assert_eq!(ukuran_mip(ENC_PVRTC2_RGB, 4, 4), 32); // min 16x8 / 4

        // Tanpa rantai = level 0 saja.
        assert_eq!(ukuran_total(ENC_ETC1, 8, 8, false), 32);
        // ETC1 8x8 rantai: 32 + 8(4x4) + 8(2x2) + 8(1x1).
        assert_eq!(ukuran_total(ENC_ETC1, 8, 8, true), 56);
        // DXT1 8x8 rantai berhenti di 4x4: 32 + 8.
        assert_eq!(ukuran_total(ENC_DXT1, 8, 8, true), 40);
    }

    #[test]
    fn uji_rle() {
        // Blok 8: literal [8B] + ulang [kontrol][2][8B] + literal [8B].
        let kontrol = 0xAAu8;
        let mut s = vec![0u8; 4];
        s[0] = kontrol;
        let lit1: Vec<u8> = (1..=8).collect();
        let rep: Vec<u8> = (9..=16).collect();
        let lit2: Vec<u8> = (17..=24).collect();
        s.extend_from_slice(&lit1);
        s.push(kontrol);
        s.push(2);
        s.extend_from_slice(&rep);
        s.extend_from_slice(&lit2);
        let out = rle_dekompres(&s, 8 * 4, 8).unwrap();
        let mut harap = Vec::new();
        harap.extend_from_slice(&lit1);
        harap.extend_from_slice(&rep);
        harap.extend_from_slice(&rep);
        harap.extend_from_slice(&lit2);
        assert_eq!(out, harap);

        assert!(rle_dekompres(&[0u8; 2], 4, 4).is_err());
    }

    #[test]
    fn uji_listing_toc() {
        let l = Listing {
            hash: hash_nama("uji"),
            encoding: ENC_ETC1,
            lebar: 8,
            tinggi_mask: 8 | 0x8000,
            ukuran_terkompres: 32,
            indikator_rle: 0,
        };
        let mut b = Vec::new();
        l.tulis(&mut b);
        assert_eq!(Listing::baca(&b).unwrap(), l);
        assert_eq!(l.tinggi(), 8);
        assert!(!l.punya_rantai_mip());

        let toc = tulis_toc(&[0, 48, -1], 96);
        assert_eq!(parse_toc(&toc, 96).unwrap(), vec![0, 48, -1]);
        assert!(matches!(
            parse_toc(&toc, 100),
            Err(GalatTexdb::TocTidakCocok { .. })
        ));
    }

    #[test]
    fn uji_parse_txt() {
        let s = b"cat=game format=0 width=64 height=64 mipmode=1\n\
                   \"kayu_batu\" width=32 height=32 format=1\n\
                   \"kayu_batu2\" affiliate=\"kayu_batu\"\n\
                   \"kaca\" width=16 height=16 alphamode=2\n";
        let b = parse_txt(s).unwrap();
        assert_eq!(b.kategori.get("cat").unwrap(), "game");
        assert_eq!(b.kategori.get("width").unwrap(), "64");
        assert_eq!(b.entri.len(), 3);
        assert_eq!(b.entri[0].nama, "kayu_batu");
        assert_eq!(b.entri[0].prop.get("width").unwrap(), "32");
        assert_eq!(b.entri[1].prop.get("affiliate").unwrap(), "kayu_batu");
    }

    #[test]
    fn uji_pindai_dat() {
        // 2 listing back-to-back + entri alias di tengah.
        let l = Listing {
            hash: 1,
            encoding: ENC_RGBA8888,
            lebar: 2,
            tinggi_mask: 2 | 0x8000,
            ukuran_terkompres: 16,
            indikator_rle: 0,
        };
        let mut dat = Vec::new();
        for _ in 0..2 {
            l.tulis(&mut dat);
            dat.extend_from_slice(&[7u8; 16]);
        }
        let entri = vec![
            EntriTxt {
                nama: "a".into(),
                prop: Default::default(),
            },
            EntriTxt {
                nama: "b".into(),
                prop: [("affiliate".to_string(), "a".to_string())].into(),
            },
            EntriTxt {
                nama: "c".into(),
                prop: Default::default(),
            },
        ];
        assert_eq!(pindai_dat(&dat, &entri).unwrap(), vec![0, -1, 32]);
    }

    #[test]
    fn uji_dekode_sederhana() {
        // RGBA8888 2x1.
        let px = [10, 20, 30, 40, 50, 60, 70, 80];
        let out = dekode(ENC_RGBA8888, &px, 2, 1).unwrap();
        assert_eq!(out, px);

        // LA8 1x1.
        let out = dekode(ENC_LA8, &[9, 77], 1, 1).unwrap();
        assert_eq!(out, vec![9, 9, 9, 77]);

        // RGB565 1x1 merah pekat (0xF800).
        let out = dekode(ENC_RGB565, &0xF800u16.to_le_bytes(), 1, 1).unwrap();
        assert_eq!(&out[..3], &[255, 0, 0]);
    }

    /// Blok ETC1 solid buatan tangan (mode individual, selector 0) untuk
    /// memverifikasi dekoder + pemetaan kanal u32.
    #[test]
    fn uji_dekode_etc1_blok_solid() {
        // Basis 4-bit per kanal: R=0xC, G=0x8, B=0x4 (direplikasi ke
        // 0xCC/0x88/0x44), tabel modifier 0, selector 00 = +2
        // => piksel (206, 138, 70).
        let mut blok = [0u8; 8];
        blok[0] = 0xCC; // R1=0xC, R2=0xC
        blok[1] = 0x88; // G1=0x8, G2=0x8
        blok[2] = 0x44; // B1=0x4, B2=0x4
        blok[3] = 0x00; // tabel 0/0, diff=0, flip=0
        // blok[4..8] = selector 0 semua.
        let out = dekode(ENC_ETC1, &blok, 4, 4).unwrap();
        assert_eq!(out.len(), 64);
        for px in out.chunks_exact(4) {
            assert_eq!(px, &[206u8, 138, 70, 255], "piksel tidak cocok: {px:?}");
        }
    }
}
