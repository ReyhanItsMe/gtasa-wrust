//! Format arsip biner sarust — dipakai bersama oleh packer (PC) dan loader
//! engine (Android). Spesifikasi lengkap: `docs/obb-format.md`.
//!
//! Status M0: header, index, tabel nama, footer, dan codec `none` (lulus
//! uji roundtrip). M1 menyusul: kompresi zstd/lz4 per chunk, dictionary zstd,
//! dan tabel chunk untuk baca acak.

use std::borrow::Cow;
use std::io::{self, Seek, Write};

/// Magic 8 byte di awal arsip.
pub const MAGIC: [u8; 8] = *b"SARUST\0\0";
/// Magic 8 byte di penutup footer.
pub const FOOTER_MAGIC: [u8; 8] = *b"SARUSTF\0";
/// Versi format arsip saat ini. Loader MENOLAK versi lain.
pub const FORMAT_VERSION: u32 = 1;

/// Ukuran header tetap (byte).
pub const HEADER_SIZE: usize = 64;
/// Ukuran satu entri index (byte).
pub const INDEX_ENTRY_SIZE: usize = 32;
/// Ukuran footer (byte): `file_hash` u64 + magic 8 byte.
pub const FOOTER_SIZE: usize = 16;

/// Flag: arsip menyimpan tabel nama path (posisi selalu langsung setelah index).
pub const FLAG_NAME_TABLE: u32 = 1 << 0;
/// Flag: arsip menyimpan dictionary zstd (M1).
pub const FLAG_DICTIONARY: u32 = 1 << 1;

/// Perataan awal data di data blob (byte).
const DATA_ALIGN: u64 = 4;

/// Bandingkan dua slice byte (pembantu yang dijamin mengompilasi).
fn slice_eq(a: &[u8], b: &[u8]) -> bool {
    a == b
}

// ---------------------------------------------------------------------------
// Codec dan jenis aset
// ---------------------------------------------------------------------------

/// Kompresi per entri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Codec {
    /// Tanpa kompresi (satu-satunya codec yang diimplementasikan di M0).
    None = 0,
    /// zstd — untuk aset jarang dipakai (M1).
    Zstd = 1,
    /// lz4 — untuk aset yang sering diakses (M1).
    Lz4 = 2,
}

impl Codec {
    /// Nilai u8 sesuai spesifikasi.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Nilai tak dikenal ditolak: loader tidak boleh menebak dekompresi.
    pub fn from_u8(v: u8) -> Result<Codec, ArchiveError> {
        match v {
            0 => Ok(Codec::None),
            1 => Ok(Codec::Zstd),
            2 => Ok(Codec::Lz4),
            other => Err(ArchiveError::UnsupportedCodec(other)),
        }
    }
}

/// Jenis aset (informasional; nilai tak dikenal dipetakan ke [`AssetKind::Unknown`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AssetKind {
    Unknown = 0,
    Texture = 1,
    Model = 2,
    Collision = 3,
    Animation = 4,
    Audio = 5,
    Script = 6,
    /// Data peta (IDE/IPL).
    MapData = 7,
    /// Konfigurasi/teks (dat, cfg, fxt, dst.).
    Config = 8,
    /// Arsip aset mentah (IMG) — dibongkar packer di M1.
    Archive = 9,
}

impl AssetKind {
    /// Nilai u8 sesuai spesifikasi.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(v: u8) -> AssetKind {
        match v {
            1 => AssetKind::Texture,
            2 => AssetKind::Model,
            3 => AssetKind::Collision,
            4 => AssetKind::Animation,
            5 => AssetKind::Audio,
            6 => AssetKind::Script,
            7 => AssetKind::MapData,
            8 => AssetKind::Config,
            9 => AssetKind::Archive,
            _ => AssetKind::Unknown,
        }
    }

    /// Tebak jenis dari ekstensi berkas (huruf kecil, tanpa titik).
    pub fn from_extension(ext: &str) -> AssetKind {
        match ext.to_ascii_lowercase().as_str() {
            "txd" => AssetKind::Texture,
            "dff" => AssetKind::Model,
            "col" => AssetKind::Collision,
            "ifp" => AssetKind::Animation,
            "ogg" | "opus" | "mp3" | "wav" => AssetKind::Audio,
            "scm" => AssetKind::Script,
            "ide" | "ipl" => AssetKind::MapData,
            "dat" | "cfg" | "toml" | "fxt" | "gxt" | "xml" | "txt" => AssetKind::Config,
            "img" => AssetKind::Archive,
            _ => AssetKind::Unknown,
        }
    }
}

// ---------------------------------------------------------------------------
// Galat
// ---------------------------------------------------------------------------

/// Galat operasi arsip.
#[derive(Debug)]
pub enum ArchiveError {
    /// Galat I/O dari `std::io`.
    Io(io::Error),
    /// Magic awal bukan `SARUST\0\0`.
    BadMagic,
    /// `format_version` tidak didukung — loader menolak, jangan menebak.
    UnsupportedVersion(u32),
    /// CRC header tidak cocok.
    HeaderCrcMismatch,
    /// Magic footer tidak ditemukan (berkas terpotong atau bukan arsip sarust).
    BadFooterMagic,
    /// Hash seluruh berkas tidak cocok dengan footer.
    FileHashMismatch,
    /// Data berakhir lebih cepat dari yang disebut struktur.
    Truncated { need: usize, have: usize },
    /// `index_size` tidak konsisten dengan `file_count`.
    IndexSizeMismatch,
    /// Dua entri punya hash nama sama (duplikat saat menulis).
    DuplicateName(String),
    /// Aset tidak ada di arsip.
    NotFound(String),
    /// Codec tak dikenal/tidak didukung.
    UnsupportedCodec(u8),
    /// CRC entri tidak cocok dengan data yang dibaca.
    EntryCrcMismatch { name_hash: u64 },
    /// Nama di tabel nama bukan UTF-8 valid.
    InvalidName,
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArchiveError::Io(e) => write!(f, "galat I/O: {e}"),
            ArchiveError::BadMagic => write!(f, "bukan arsip sarust (magic salah)"),
            ArchiveError::UnsupportedVersion(v) => {
                write!(f, "versi format {v} tidak didukung (engine mendukung {FORMAT_VERSION})")
            }
            ArchiveError::HeaderCrcMismatch => write!(f, "CRC header tidak cocok (berkas rusak)"),
            ArchiveError::BadFooterMagic => write!(f, "magic footer tidak ditemukan (berkas terpotong?)"),
            ArchiveError::FileHashMismatch => write!(f, "hash seluruh berkas tidak cocok (berkas rusak)"),
            ArchiveError::Truncated { need, have } => {
                write!(f, "data terpotong: butuh {need} byte, tersedia {have} byte")
            }
            ArchiveError::IndexSizeMismatch => write!(f, "ukuran index tidak konsisten dengan jumlah entri"),
            ArchiveError::DuplicateName(p) => write!(f, "path duplikat di arsip: {p}"),
            ArchiveError::NotFound(p) => write!(f, "aset tidak ditemukan di arsip: {p}"),
            ArchiveError::UnsupportedCodec(c) => write!(f, "codec {c} tidak didukung"),
            ArchiveError::EntryCrcMismatch { name_hash } => {
                write!(f, "CRC entri tidak cocok (aset rusak, hash {name_hash:#018x})")
            }
            ArchiveError::InvalidName => write!(f, "nama path di tabel nama tidak valid"),
        }
    }
}

impl std::error::Error for ArchiveError {}

impl From<io::Error> for ArchiveError {
    fn from(e: io::Error) -> Self {
        ArchiveError::Io(e)
    }
}

// ---------------------------------------------------------------------------
// Normalisasi dan hash path
// ---------------------------------------------------------------------------

/// Normalisasi path untuk hashing dan penyimpanan nama:
/// ganti `\` jadi `/`, buang awalan `./`, huruf kecil semua.
pub fn normalize_path(path: &str) -> String {
    let p = path.replace('\\', "/");
    let p = p.trim_start_matches("./");
    p.to_ascii_lowercase()
}

/// Hash path ternormalisasi (xxh3-64). Entri dicari lewat hash ini.
pub fn hash_path(path: &str) -> u64 {
    xxhash_rust::xxh3::xxh3_64(normalize_path(path).as_bytes())
}

// ---------------------------------------------------------------------------
// Header
// ---------------------------------------------------------------------------

/// Header arsip, selalu 64 byte di offset 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Versi format arsip; harus [`FORMAT_VERSION`].
    pub format_version: u32,
    /// Flag [`FLAG_NAME_TABLE`] | [`FLAG_DICTIONARY`].
    pub flags: u32,
    /// Offset index dari awal berkas.
    pub index_offset: u64,
    /// Ukuran index = `file_count * 32`.
    pub index_size: u64,
    /// Offset dictionary zstd (0 bila tidak ada).
    pub dict_offset: u64,
    /// Ukuran dictionary (0 bila tidak ada).
    pub dict_size: u64,
    /// Jumlah entri.
    pub file_count: u32,
    /// CRC-32 (IEEE) seluruh header dengan slot CRC diisi nol.
    pub header_crc: u32,
    /// Cadangan untuk keperluan mendatang (harus 0).
    pub reserved: u64,
}

impl Header {
    /// Susun 64 byte header dengan CRC yang dihitung ulang.
    pub fn encode(&self) -> [u8; HEADER_SIZE] {
        let mut b = [0u8; HEADER_SIZE];
        b[0..8].copy_from_slice(&MAGIC);
        b[8..12].copy_from_slice(&self.format_version.to_le_bytes());
        b[12..16].copy_from_slice(&self.flags.to_le_bytes());
        b[16..24].copy_from_slice(&self.index_offset.to_le_bytes());
        b[24..32].copy_from_slice(&self.index_size.to_le_bytes());
        b[32..40].copy_from_slice(&self.dict_offset.to_le_bytes());
        b[40..48].copy_from_slice(&self.dict_size.to_le_bytes());
        b[48..52].copy_from_slice(&self.file_count.to_le_bytes());
        // Slot CRC (52..56) sengaja dibiarkan nol saat hashing.
        b[56..64].copy_from_slice(&self.reserved.to_le_bytes());
        let crc = crc32fast::hash(&b);
        b[52..56].copy_from_slice(&crc.to_le_bytes());
        b
    }

    /// Baca dan validasi header: magic, versi, CRC.
    pub fn decode(buf: &[u8]) -> Result<Header, ArchiveError> {
        if buf.len() < HEADER_SIZE {
            return Err(ArchiveError::Truncated { need: HEADER_SIZE, have: buf.len() });
        }
        if !slice_eq(&buf[0..8], &MAGIC) {
            return Err(ArchiveError::BadMagic);
        }
        let format_version = u32::from_le_bytes(buf[8..12].try_into().unwrap());
        if format_version != FORMAT_VERSION {
            return Err(ArchiveError::UnsupportedVersion(format_version));
        }
        let stored_crc = u32::from_le_bytes(buf[52..56].try_into().unwrap());
        let mut tmp = [0u8; HEADER_SIZE];
        tmp.copy_from_slice(&buf[..HEADER_SIZE]);
        tmp[52..56].fill(0);
        if crc32fast::hash(&tmp) != stored_crc {
            return Err(ArchiveError::HeaderCrcMismatch);
        }
        Ok(Header {
            format_version,
            flags: u32::from_le_bytes(buf[12..16].try_into().unwrap()),
            index_offset: u64::from_le_bytes(buf[16..24].try_into().unwrap()),
            index_size: u64::from_le_bytes(buf[24..32].try_into().unwrap()),
            dict_offset: u64::from_le_bytes(buf[32..40].try_into().unwrap()),
            dict_size: u64::from_le_bytes(buf[40..48].try_into().unwrap()),
            file_count: u32::from_le_bytes(buf[48..52].try_into().unwrap()),
            header_crc: stored_crc,
            reserved: u64::from_le_bytes(buf[56..64].try_into().unwrap()),
        })
    }
}

// ---------------------------------------------------------------------------
// Entri index
// ---------------------------------------------------------------------------

/// Satu entri index, selalu 32 byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexEntry {
    /// Hash path ternormalisasi (xxh3-64).
    pub name_hash: u64,
    /// Posisi data di data blob (offset absolut).
    pub offset: u64,
    /// Ukuran terkompres (M0: sama dengan `raw_size`).
    pub packed_size: u32,
    /// Ukuran asli.
    pub raw_size: u32,
    /// Jenis aset.
    pub kind: AssetKind,
    /// Kompresi.
    pub codec: Codec,
    /// Ukuran chunk bila data dipecah (0 = tidak dipecah; M1).
    pub chunk_size: u16,
    /// CRC-32 (IEEE) data ASLI (setelah dekompresi).
    pub crc: u32,
}

impl IndexEntry {
    pub fn encode(&self) -> [u8; INDEX_ENTRY_SIZE] {
        let mut b = [0u8; INDEX_ENTRY_SIZE];
        b[0..8].copy_from_slice(&self.name_hash.to_le_bytes());
        b[8..16].copy_from_slice(&self.offset.to_le_bytes());
        b[16..20].copy_from_slice(&self.packed_size.to_le_bytes());
        b[20..24].copy_from_slice(&self.raw_size.to_le_bytes());
        b[24] = self.kind.as_u8();
        b[25] = self.codec.as_u8();
        b[26..28].copy_from_slice(&self.chunk_size.to_le_bytes());
        b[28..32].copy_from_slice(&self.crc.to_le_bytes());
        b
    }

    pub fn decode(buf: &[u8]) -> Result<IndexEntry, ArchiveError> {
        if buf.len() < INDEX_ENTRY_SIZE {
            return Err(ArchiveError::Truncated { need: INDEX_ENTRY_SIZE, have: buf.len() });
        }
        let codec = Codec::from_u8(buf[25])?;
        Ok(IndexEntry {
            name_hash: u64::from_le_bytes(buf[0..8].try_into().unwrap()),
            offset: u64::from_le_bytes(buf[8..16].try_into().unwrap()),
            packed_size: u32::from_le_bytes(buf[16..20].try_into().unwrap()),
            raw_size: u32::from_le_bytes(buf[20..24].try_into().unwrap()),
            kind: AssetKind::from_u8(buf[24]),
            codec,
            chunk_size: u16::from_le_bytes(buf[26..28].try_into().unwrap()),
            crc: u32::from_le_bytes(buf[28..32].try_into().unwrap()),
        })
    }
}

// ---------------------------------------------------------------------------
// Penulis arsip (dipakai packer)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct WriterEntry {
    name: String,
    name_hash: u64,
    kind: AssetKind,
    data: Vec<u8>,
}

/// Penulis arsip sarust.
///
/// M0 menumpuk seluruh isi di memori lalu menulis sekaligus (cukup untuk
/// pengembangan). M1 akan menulis streaming untuk modpack multi-GB.
#[derive(Debug, Default)]
pub struct ArchiveWriter {
    entries: Vec<WriterEntry>,
    name_table: bool,
}

impl ArchiveWriter {
    /// Penulis baru; tabel nama aktif secara default (berguna untuk debug).
    pub fn new() -> ArchiveWriter {
        ArchiveWriter { entries: Vec::new(), name_table: true }
    }

    /// Aktif/nonaktif tabel nama path. Nonaktif menghemat ruang; pencarian
    /// tetap bisa lewat hash path.
    pub fn set_name_table(&mut self, on: bool) -> &mut Self {
        self.name_table = on;
        self
    }

    /// Tambah satu aset. `path` dinormalisasi otomatis. Duplikat = galat.
    pub fn add(&mut self, path: &str, kind: AssetKind, data: Vec<u8>) -> Result<(), ArchiveError> {
        let name = normalize_path(path);
        let name_hash = xxhash_rust::xxh3::xxh3_64(name.as_bytes());
        if self.entries.iter().any(|e| e.name_hash == name_hash) {
            return Err(ArchiveError::DuplicateName(name));
        }
        self.entries.push(WriterEntry { name, name_hash, kind, data });
        Ok(())
    }

    /// Jumlah entri yang sudah dikumpulkan.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Tulis arsip lengkap dan kembalikan ukuran berkas akhir.
    pub fn write<W: Write + Seek>(&self, w: &mut W) -> Result<u64, ArchiveError> {
        let index_size = self.entries.len() * INDEX_ENTRY_SIZE;
        let mut buf: Vec<u8> = Vec::with_capacity(HEADER_SIZE + index_size + 1024);

        // Placeholder header (diisi di akhir setelah semua offset diketahui).
        buf.resize(HEADER_SIZE, 0);

        // Placeholder index.
        let index_offset = buf.len();
        buf.resize(index_offset + index_size, 0);

        // Tabel nama (opsional): u32 jumlah, lalu per rekaman u16 panjang +
        // byte + padding ke 4 byte. Rekaman ke-i = nama entri index ke-i.
        if self.name_table {
            buf.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
            for e in &self.entries {
                let nb = e.name.as_bytes();
                buf.extend_from_slice(&(nb.len() as u16).to_le_bytes());
                buf.extend_from_slice(nb);
                let pad = (4 - (nb.len() + 2) % 4) % 4;
                buf.extend_from_slice(&[0u8; 4][..pad]);
            }
        }

        // Data blob dengan perataan.
        let mut index = Vec::with_capacity(self.entries.len());
        for e in &self.entries {
            while buf.len() as u64 % DATA_ALIGN != 0 {
                buf.push(0);
            }
            let offset = buf.len() as u64;
            let raw_size = e.data.len() as u32;
            let crc = crc32fast::hash(&e.data);
            buf.extend_from_slice(&e.data);
            index.push(IndexEntry {
                name_hash: e.name_hash,
                offset,
                packed_size: raw_size,
                raw_size,
                kind: e.kind,
                codec: Codec::None,
                chunk_size: 0,
                crc,
            });
        }

        // Tempel index yang sudah lengkap.
        let mut pos = index_offset;
        for entry in &index {
            buf[pos..pos + INDEX_ENTRY_SIZE].copy_from_slice(&entry.encode());
            pos += INDEX_ENTRY_SIZE;
        }

        // Header final.
        let flags = if self.name_table { FLAG_NAME_TABLE } else { 0 };
        let header = Header {
            format_version: FORMAT_VERSION,
            flags,
            index_offset: index_offset as u64,
            index_size: index_size as u64,
            dict_offset: 0,
            dict_size: 0,
            file_count: self.entries.len() as u32,
            header_crc: 0,
            reserved: 0,
        };
        buf[..HEADER_SIZE].copy_from_slice(&header.encode());

        // Footer: hash seluruh isi sebelum footer + magic penutup.
        let file_hash = xxhash_rust::xxh3::xxh3_64(&buf);
        buf.extend_from_slice(&file_hash.to_le_bytes());
        buf.extend_from_slice(&FOOTER_MAGIC);

        w.write_all(&buf)?;
        w.flush()?;
        Ok(buf.len() as u64)
    }
}

// ---------------------------------------------------------------------------
// Pembaca arsip (dipakai loader engine)
// ---------------------------------------------------------------------------

/// Arsip yang sudah tervalidasi (magic, versi, CRC header, hash footer).
#[derive(Debug, Clone)]
pub struct Archive {
    header: Header,
    index: Vec<IndexEntry>,
    names: Vec<String>,
}

impl Archive {
    /// Buka dan validasi arsip dari buffer berkas utuh (mmap di M1).
    pub fn open(data: &[u8]) -> Result<Archive, ArchiveError> {
        if data.len() < HEADER_SIZE + FOOTER_SIZE {
            return Err(ArchiveError::Truncated {
                need: HEADER_SIZE + FOOTER_SIZE,
                have: data.len(),
            });
        }

        // Footer: [file_hash u64][magic 8].
        let foot = &data[data.len() - FOOTER_SIZE..];
        if !slice_eq(&foot[8..16], &FOOTER_MAGIC) {
            return Err(ArchiveError::BadFooterMagic);
        }
        let stored_hash = u64::from_le_bytes(foot[0..8].try_into().unwrap());
        let actual_hash = xxhash_rust::xxh3::xxh3_64(&data[..data.len() - FOOTER_SIZE]);
        if stored_hash != actual_hash {
            return Err(ArchiveError::FileHashMismatch);
        }

        let header = Header::decode(&data[..HEADER_SIZE])?;
        let body_end = data.len() - FOOTER_SIZE;

        // Index harus konsisten dan berada di dalam berkas.
        if header.index_size != u64::from(header.file_count) * INDEX_ENTRY_SIZE as u64 {
            return Err(ArchiveError::IndexSizeMismatch);
        }
        let start = header.index_offset as usize;
        let end = start
            .checked_add(header.index_size as usize)
            .filter(|&e| e <= body_end)
            .ok_or(ArchiveError::Truncated { need: body_end, have: data.len() })?;

        let mut index = Vec::with_capacity(header.file_count as usize);
        for chunk in data[start..end].chunks_exact(INDEX_ENTRY_SIZE) {
            index.push(IndexEntry::decode(chunk)?);
        }

        // Tabel nama (opsional, selalu langsung setelah index).
        let mut names = Vec::new();
        if header.flags & FLAG_NAME_TABLE != 0 {
            names = parse_names(data, end, header.file_count as usize)?;
        }

        Ok(Archive { header, index, names })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn entries(&self) -> &[IndexEntry] {
        &self.index
    }

    /// Nama path ternormalisasi per entri (kosong bila tanpa tabel nama).
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Nama entri ke-`i` bila tabel nama ada.
    pub fn name_of(&self, i: usize) -> Option<&str> {
        self.names.get(i).map(|s| s.as_str())
    }

    /// Cari entri lewat path (dinormalisasi otomatis).
    pub fn find(&self, path: &str) -> Option<&IndexEntry> {
        let h = hash_path(path);
        self.index.iter().find(|e| e.name_hash == h)
    }

    /// Cari entri lewat hash path.
    pub fn find_hash(&self, name_hash: u64) -> Option<&IndexEntry> {
        self.index.iter().find(|e| e.name_hash == name_hash)
    }

    /// Baca data satu entri dari buffer utuh, verifikasi CRC.
    /// Codec `none` mengembalikan potongan tanpa salin; zstd/lz4 menyusul di M1.
    pub fn read_entry<'a>(
        &self,
        data: &'a [u8],
        entry: &IndexEntry,
    ) -> Result<Cow<'a, [u8]>, ArchiveError> {
        let body_end = data.len().saturating_sub(FOOTER_SIZE);
        let off = entry.offset as usize;
        let end = off
            .checked_add(entry.packed_size as usize)
            .filter(|&e| e <= body_end)
            .ok_or(ArchiveError::Truncated { need: body_end, have: data.len() })?;
        let packed = &data[off..end];

        let raw: Cow<'a, [u8]> = match entry.codec {
            Codec::None => {
                if entry.packed_size != entry.raw_size {
                    return Err(ArchiveError::EntryCrcMismatch { name_hash: entry.name_hash });
                }
                Cow::Borrowed(packed)
            }
            Codec::Zstd | Codec::Lz4 => {
                return Err(ArchiveError::UnsupportedCodec(entry.codec.as_u8()))
            }
        };

        if crc32fast::hash(&raw) != entry.crc {
            return Err(ArchiveError::EntryCrcMismatch { name_hash: entry.name_hash });
        }
        Ok(raw)
    }

    /// Kombinasi [`Archive::find`] + [`Archive::read_entry`].
    pub fn read_path<'a>(&self, data: &'a [u8], path: &str) -> Result<Cow<'a, [u8]>, ArchiveError> {
        let entry = self
            .find(path)
            .ok_or_else(|| ArchiveError::NotFound(path.to_string()))?;
        self.read_entry(data, entry)
    }
}

fn parse_names(data: &[u8], mut pos: usize, expected: usize) -> Result<Vec<String>, ArchiveError> {
    if pos + 4 > data.len() {
        return Err(ArchiveError::Truncated { need: pos + 4, have: data.len() });
    }
    let count = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
    pos += 4;
    if count != expected {
        return Err(ArchiveError::IndexSizeMismatch);
    }
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 2 > data.len() {
            return Err(ArchiveError::Truncated { need: pos + 2, have: data.len() });
        }
        let len = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;
        if pos + len > data.len() {
            return Err(ArchiveError::Truncated { need: pos + len, have: data.len() });
        }
        let s = std::str::from_utf8(&data[pos..pos + len]).map_err(|_| ArchiveError::InvalidName)?;
        names.push(s.to_string());
        pos += len;
        let pad = (4 - (len + 2) % 4) % 4;
        pos += pad;
    }
    Ok(names)
}

// ---------------------------------------------------------------------------
// Uji
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn buat_arsip(nama_tabel: bool) -> Vec<u8> {
        let mut w = ArchiveWriter::new();
        w.set_name_table(nama_tabel);
        w.add("models/infernus.dff", AssetKind::Model, b"DATA-MODEL".to_vec()).unwrap();
        w.add("texdb/infernus.txd", AssetKind::Texture, b"DATA-TEKSTUR-PANJANG-SEKALI".to_vec()).unwrap();
        w.add("audio/sfx/radio.ogg", AssetKind::Audio, vec![0u8; 100]).unwrap();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        cur.into_inner()
    }

    #[test]
    fn header_roundtrip() {
        let h = Header {
            format_version: FORMAT_VERSION,
            flags: FLAG_NAME_TABLE,
            index_offset: 64,
            index_size: 96,
            dict_offset: 0,
            dict_size: 0,
            file_count: 3,
            header_crc: 0,
            reserved: 0,
        };
        let bytes = h.encode();
        let back = Header::decode(&bytes).unwrap();
        assert_eq!(h.format_version, back.format_version);
        assert_eq!(h.index_offset, back.index_offset);
        assert_eq!(h.file_count, back.file_count);
    }

    #[test]
    fn header_crc_mendeteksi_kerusakan() {
        let h = Header {
            format_version: FORMAT_VERSION,
            flags: 0,
            index_offset: 64,
            index_size: 0,
            dict_offset: 0,
            dict_size: 0,
            file_count: 0,
            header_crc: 0,
            reserved: 0,
        };
        let mut bytes = h.encode();
        bytes[20] ^= 0xFF; // rusak satu byte di index_offset
        assert!(matches!(Header::decode(&bytes), Err(ArchiveError::HeaderCrcMismatch)));
    }

    #[test]
    fn roundtrip_arsip_lengkap() {
        let data = buat_arsip(true);
        let arsip = Archive::open(&data).unwrap();
        assert_eq!(arsip.entries().len(), 3);
        assert_eq!(arsip.names().len(), 3);
        assert_eq!(arsip.name_of(0), Some("models/infernus.dff"));

        let e = arsip.find("models/infernus.dff").unwrap();
        assert_eq!(e.kind, AssetKind::Model);
        let isi = arsip.read_entry(&data, e).unwrap();
        assert_eq!(&isi[..], b"DATA-MODEL");

        let isi = arsip.read_path(&data, "audio/sfx/radio.ogg").unwrap();
        assert_eq!(isi.len(), 100);
    }

    #[test]
    fn normalisasi_path_konsisten() {
        assert_eq!(hash_path("./Models\\Infernus.DFF"), hash_path("models/infernus.dff"));
        assert_eq!(normalize_path(".\\A\\B.C"), "a/b.c");
    }

    #[test]
    fn hash_footer_mendeteksi_kerusakan() {
        let mut data = buat_arsip(true);
        let n = data.len();
        data[n - FOOTER_SIZE - 10] ^= 0xFF; // rusak isi, footer tidak diubah
        assert!(matches!(Archive::open(&data), Err(ArchiveError::FileHashMismatch)));
    }

    #[test]
    fn crc_entri_mendeteksi_kerusakan_data() {
        let mut data = buat_arsip(true);
        let n = data.len();
        // Cari offset aset pertama dari index, lalu rusak byte di datanya.
        let off = { Archive::open(&data).unwrap().entries()[0].offset as usize };
        data[off] ^= 0xFF;
        // Perbaiki footer supaya lolos pemeriksaan berkas, sehingga galat muncul
        // di lapisan CRC entri (pertahanan berlapis).
        let h = xxhash_rust::xxh3::xxh3_64(&data[..n - FOOTER_SIZE]);
        data[n - FOOTER_SIZE..n - FOOTER_SIZE + 8].copy_from_slice(&h.to_le_bytes());

        let arsip = Archive::open(&data).unwrap();
        let e = arsip.find("models/infernus.dff").unwrap();
        assert!(matches!(
            arsip.read_entry(&data, e),
            Err(ArchiveError::EntryCrcMismatch { .. })
        ));
    }

    #[test]
    fn tanpa_tabel_nama_tetap_bisa_dicari() {
        let data = buat_arsip(false);
        let arsip = Archive::open(&data).unwrap();
        assert!(arsip.names().is_empty());
        assert!(arsip.find("texdb/infernus.txd").is_some());
    }

    #[test]
    fn duplikat_ditolak() {
        let mut w = ArchiveWriter::new();
        w.add("a.dat", AssetKind::Config, vec![1]).unwrap();
        assert!(matches!(
            w.add("A.DAT", AssetKind::Config, vec![2]),
            Err(ArchiveError::DuplicateName(_))
        ));
    }

    #[test]
    fn versi_salah_ditolak() {
        let mut data = buat_arsip(true);
        data[8] = 99; // format_version byte pertama
        // Perbaiki CRC header DAN hash footer, supaya penolakan murni karena
        // versi — bukan karena integritas.
        let mut tmp = [0u8; HEADER_SIZE];
        tmp.copy_from_slice(&data[..HEADER_SIZE]);
        tmp[52..56].fill(0);
        let crc = crc32fast::hash(&tmp);
        data[52..56].copy_from_slice(&crc.to_le_bytes());
        let n = data.len();
        let h = xxhash_rust::xxh3::xxh3_64(&data[..n - FOOTER_SIZE]);
        data[n - FOOTER_SIZE..n - FOOTER_SIZE + 8].copy_from_slice(&h.to_le_bytes());
        assert!(matches!(Archive::open(&data), Err(ArchiveError::UnsupportedVersion(99))));
    }

    #[test]
    fn aset_tidak_ada_ditolak() {
        let data = buat_arsip(true);
        let arsip = Archive::open(&data).unwrap();
        assert!(matches!(
            arsip.read_path(&data, "models/tidak_ada.dff"),
            Err(ArchiveError::NotFound(_))
        ));
    }

    #[test]
    fn arsip_kosong_valid() {
        let w = ArchiveWriter::new();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        let data = cur.into_inner();
        let arsip = Archive::open(&data).unwrap();
        assert!(arsip.entries().is_empty());
    }
}
