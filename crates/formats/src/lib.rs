//! Parser format data game yang dikenal komunitas modding:
//! DFF (model), TXD (tekstur), COL (tabrakan), IMG (arsip aset),
//! IDE/IPL (definisi & instans peta), IFP (animasi).
//!
//! Status M0: kerangka modul dan tipe galat. Parser nyata menyusul di M2,
//! ditulis dari dokumentasi format publik dan observasi kotak hitam
//! (lihat `docs/independent-implementation.md`).

pub mod col {
    //! COL — data tabrakan (model tabrakan, bounding box, material).
    //! TODO(M2): parser header COL versi 1-3.
}

pub mod dff {
    //! DFF — model 3D (geometri, skin, material).
    //! TODO(M2): parser section-based (Clump/Geometry/Material).
}

pub mod ifp {
    //! IFP — animasi skeletal (hierarki bone, keyframe).
    //! TODO(M2): parser blok ANP3/CPAN.
}

pub mod img {
    //! IMG — arsip aset (direktori + entri).
    //! TODO(M1): bongkar menjadi aset satuan; grup kecil yang selalu dimuat
    //! bersama (mis. `player.img`) boleh tetap satu grup.
}

pub mod ide {
    //! IDE — definisi objek peta (tipe, model, tekstur, jarak spawn).
    //! TODO(M2): parser baris-per-baris.
}

pub mod ipl {
    //! IPL — instans objek peta (posisi, rotasi, zona).
    //! TODO(M2): parser baris-per-baris.
}

pub mod txd {
    //! TXD — tekstur (platform raster, format, mipmap).
    //! TODO(M2): parser; sumber konversi ke ASTC di packer.
}

/// Galat parsing format.
#[derive(Debug)]
pub enum ParseError {
    /// Magic/jenis berkas tidak dikenal.
    UnexpectedMagic { expected: &'static str, found: u32 },
    /// Data berakhir sebelum struktur lengkap.
    Truncated { needed: usize, available: usize },
    /// Nilai field di luar rentang wajar.
    InvalidField { field: &'static str, value: u64 },
    /// Teks yang seharusnya UTF-8/ASCII tidak valid.
    InvalidText,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::UnexpectedMagic { expected, found } => {
                write!(f, "magic tidak dikenal: mengharapkan {expected}, menemukan {found:#010x}")
            }
            ParseError::Truncated { needed, available } => {
                write!(f, "data terpotong: butuh {needed} byte, tersedia {available} byte")
            }
            ParseError::InvalidField { field, value } => {
                write!(f, "field `{field}` tidak valid: {value}")
            }
            ParseError::InvalidText => write!(f, "teks tidak valid"),
        }
    }
}

impl std::error::Error for ParseError {}

#[cfg(test)]
mod tests {
    use super::ParseError;

    #[test]
    fn galat_tampil_baik() {
        let e = ParseError::Truncated { needed: 16, available: 4 };
        assert!(e.to_string().contains("terpotong"));
    }
}
