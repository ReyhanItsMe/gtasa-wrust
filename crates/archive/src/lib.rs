//! Format arsip biner sarust (v2) — dipakai bersama oleh packer (PC) dan
//! loader engine (Android). Spesifikasi lengkap: `docs/obb-format.md`.
//!
//! Status: header 64 B, entri index 40 B terurut `name_hash` (pencarian
//! biner), tabel nama wajib (string NUL via `name_offset`), kompresi
//! zstd/lz4 utuh atau per chunk (tabel chunk), footer dua hash (index +
//! seluruh berkas).

use std::borrow::Cow;
use std::io::{self, Write};

/// Magic 8 byte di awal arsip.
pub const MAGIC: [u8; 8] = *b"SARUST\0\0";
/// Magic 8 byte di penutup footer.
pub const FOOTER_MAGIC: [u8; 8] = *b"SARUSTF\0";
/// Versi format arsip saat ini. Loader MENOLAK versi lain.
pub const FORMAT_VERSION: u32 = 2;

/// Ukuran header tetap (byte).
pub const HEADER_SIZE: usize = 64;
/// Ukuran satu entri index (byte).
pub const INDEX_ENTRY_SIZE: usize = 40;
/// Ukuran footer (byte): `index_hash` u64 + `file_hash` u64 + magic 8 byte.
pub const FOOTER_SIZE: usize = 24;

/// Flag: arsip menyimpan tabel nama path (WAJIB di v2).
pub const FLAG_NAME_TABLE: u32 = 1 << 0;
/// Flag: arsip menyimpan dictionary zstd (belum dipakai).
pub const FLAG_DICTIONARY: u32 = 1 << 1;

/// Perataan awal data entri di data blob (byte).
const DATA_ALIGN: u64 = 4;

/// Aset di atas ukuran ini dipecah menjadi chunk oleh kebijakan default.
pub const CHUNK_THRESHOLD: usize = 512 * 1024;
/// `chunk_log2` default (2^18 = 256 KiB).
pub const DEFAULT_CHUNK_LOG2: u8 = 18;
/// Level kompresi zstd.
pub const ZSTD_LEVEL: i32 = 3;

// ---------------------------------------------------------------------------
// Codec dan jenis aset
// ---------------------------------------------------------------------------

/// Kompresi per entri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Codec {
    /// Tanpa kompresi (dipakai untuk audio yang sudah terkompresi).
    None = 0,
    /// zstd.
    Zstd = 1,
    /// lz4 — untuk aset yang sering diakses.
    Lz4 = 2,
}

impl Codec {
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
    /// Arsip aset mentah (IMG) — dibongkar packer pada iterasi berikutnya.
    Archive = 9,
}

impl AssetKind {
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
            "txd" | "toc" | "tmb" => AssetKind::Texture,
            "dff" => AssetKind::Model,
            "col" => AssetKind::Collision,
            "ifp" => AssetKind::Animation,
            "ogg" | "opus" | "mp3" | "wav" | "osw" | "idx" => AssetKind::Audio,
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
    /// Hash index tidak cocok dengan footer.
    IndexHashMismatch,
    /// Data berakhir lebih cepat dari yang disebut struktur.
    Truncated { need: usize, have: usize },
    /// `index_size` tidak konsisten dengan `file_count`.
    IndexSizeMismatch,
    /// Entri index tidak terurut menaik menurut `name_hash`.
    BadIndexOrder,
    /// Tabel nama wajib di v2 tetapi tidak ada.
    NamesRequired,
    /// Nama di tabel nama bukan UTF-8 valid.
    InvalidName,
    /// `name_hash` entri tidak cocok dengan nama di tabel nama.
    NameHashMismatch { name_hash: u64 },
    /// Dua entri punya nama sama (duplikat saat menulis).
    DuplicateName(String),
    /// Dua path BERBEDA menghasilkan `name_hash` sama (tabrakan hash).
    NameHashCollision { a: String, b: String },
    /// Aset tidak ada di arsip.
    NotFound(String),
    /// Codec tak dikenal/tidak didukung.
    UnsupportedCodec(u8),
    /// `chunk_log2` di luar izin spek (0 atau 16..=18).
    BadChunkLog2(u8),
    /// Tabel chunk rusak atau tidak konsisten dengan `packed_size`.
    BadChunkTable { name_hash: u64 },
    /// Dekompresi entri gagal.
    DecompressFailed { name_hash: u64 },
    /// CRC entri tidak cocok dengan data yang dibaca.
    EntryCrcMismatch { name_hash: u64 },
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
            ArchiveError::IndexHashMismatch => write!(f, "hash index tidak cocok (index rusak)"),
            ArchiveError::Truncated { need, have } => {
                write!(f, "data terpotong: butuh {need} byte, tersedia {have} byte")
            }
            ArchiveError::IndexSizeMismatch => write!(f, "ukuran index tidak konsisten dengan jumlah entri"),
            ArchiveError::BadIndexOrder => write!(f, "index tidak terurut menaik menurut name_hash"),
            ArchiveError::NamesRequired => write!(f, "tabel nama wajib ada di format v2"),
            ArchiveError::InvalidName => write!(f, "nama path di tabel nama tidak valid"),
            ArchiveError::NameHashMismatch { name_hash } => {
                write!(f, "name_hash tidak cocok dengan nama di tabel (entri {name_hash:#018x})")
            }
            ArchiveError::DuplicateName(p) => write!(f, "path duplikat di arsip: {p}"),
            ArchiveError::NameHashCollision { a, b } => {
                write!(f, "tabrakan name_hash antara dua path berbeda: {a} dan {b} — ganti salah satu nama")
            }
            ArchiveError::NotFound(p) => write!(f, "aset tidak ditemukan di arsip: {p}"),
            ArchiveError::UnsupportedCodec(c) => write!(f, "codec {c} tidak didukung"),
            ArchiveError::BadChunkLog2(v) => write!(f, "chunk_log2 {v} tidak sah (boleh 0 atau 16..=18)"),
            ArchiveError::BadChunkTable { name_hash } => {
                write!(f, "tabel chunk tidak konsisten (entri {name_hash:#018x})")
            }
            ArchiveError::DecompressFailed { name_hash } => {
                write!(f, "dekompresi gagal (entri {name_hash:#018x})")
            }
            ArchiveError::EntryCrcMismatch { name_hash } => {
                write!(f, "CRC entri tidak cocok (aset rusak, hash {name_hash:#018x})")
            }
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
    /// Ukuran index = `file_count * 40`.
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
        if buf[0..8] != MAGIC {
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

/// Satu entri index, selalu 40 byte, terurut menaik menurut `name_hash`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexEntry {
    /// Hash path ternormalisasi (xxh3-64).
    pub name_hash: u64,
    /// Posisi data (offset absolut dari awal berkas).
    pub offset: u64,
    /// Ukuran terkompres (termasuk tabel chunk bila dipecah).
    pub packed_size: u32,
    /// Ukuran asli.
    pub raw_size: u32,
    /// Posisi path di tabel nama (relatif terhadap awal tabel nama).
    pub name_offset: u32,
    /// CRC-32 (IEEE) data ASLI (setelah dekompresi).
    pub crc: u32,
    /// Jenis aset.
    pub kind: AssetKind,
    /// Kompresi.
    pub codec: Codec,
    /// `0` = utuh; `16..=18` = chunk 64-256 KiB.
    pub chunk_log2: u8,
    /// Cadangan.
    pub flags: u8,
    /// Cadangan (harus 0).
    pub reserved: u32,
}

impl IndexEntry {
    pub fn encode(&self) -> [u8; INDEX_ENTRY_SIZE] {
        let mut b = [0u8; INDEX_ENTRY_SIZE];
        b[0..8].copy_from_slice(&self.name_hash.to_le_bytes());
        b[8..16].copy_from_slice(&self.offset.to_le_bytes());
        b[16..20].copy_from_slice(&self.packed_size.to_le_bytes());
        b[20..24].copy_from_slice(&self.raw_size.to_le_bytes());
        b[24..28].copy_from_slice(&self.name_offset.to_le_bytes());
        b[28..32].copy_from_slice(&self.crc.to_le_bytes());
        b[32] = self.kind.as_u8();
        b[33] = self.codec.as_u8();
        b[34] = self.chunk_log2;
        b[35] = self.flags;
        b[36..40].copy_from_slice(&self.reserved.to_le_bytes());
        b
    }

    pub fn decode(buf: &[u8]) -> Result<IndexEntry, ArchiveError> {
        if buf.len() < INDEX_ENTRY_SIZE {
            return Err(ArchiveError::Truncated { need: INDEX_ENTRY_SIZE, have: buf.len() });
        }
        let codec = Codec::from_u8(buf[33])?;
        let chunk_log2 = buf[34];
        if chunk_log2 != 0 && !(16..=18).contains(&chunk_log2) {
            return Err(ArchiveError::BadChunkLog2(chunk_log2));
        }
        Ok(IndexEntry {
            name_hash: u64::from_le_bytes(buf[0..8].try_into().unwrap()),
            offset: u64::from_le_bytes(buf[8..16].try_into().unwrap()),
            packed_size: u32::from_le_bytes(buf[16..20].try_into().unwrap()),
            raw_size: u32::from_le_bytes(buf[20..24].try_into().unwrap()),
            name_offset: u32::from_le_bytes(buf[24..28].try_into().unwrap()),
            crc: u32::from_le_bytes(buf[28..32].try_into().unwrap()),
            kind: AssetKind::from_u8(buf[32]),
            codec,
            chunk_log2,
            flags: buf[35],
            reserved: u32::from_le_bytes(buf[36..40].try_into().unwrap()),
        })
    }
}

// ---------------------------------------------------------------------------
// Kompresi per entri
// ---------------------------------------------------------------------------

fn encode_blob(data: &[u8], codec: Codec) -> Result<Vec<u8>, ArchiveError> {
    Ok(match codec {
        Codec::None => data.to_vec(),
        Codec::Zstd => zstd::stream::encode_all(data, ZSTD_LEVEL)?,
        Codec::Lz4 => lz4_flex::compress(data),
    })
}

fn decode_blob(data: &[u8], codec: Codec, raw_len: usize, name_hash: u64) -> Result<Vec<u8>, ArchiveError> {
    let fail = || ArchiveError::DecompressFailed { name_hash };
    match codec {
        Codec::None => {
            if data.len() != raw_len {
                return Err(fail());
            }
            Ok(data.to_vec())
        }
        Codec::Zstd => zstd::stream::decode_all(data).map_err(|_| fail()),
        Codec::Lz4 => lz4_flex::decompress(data, raw_len).map_err(|_| fail()),
    }
}

/// Kemas isi satu entri: utuh, atau [tabel chunk u32] + chunk terkompresi.
fn pack_entry(data: &[u8], codec: Codec, chunk_log2: u8) -> Result<Vec<u8>, ArchiveError> {
    if chunk_log2 == 0 {
        return encode_blob(data, codec);
    }
    if !(16..=18).contains(&chunk_log2) {
        return Err(ArchiveError::BadChunkLog2(chunk_log2));
    }
    let chunk_size = 1usize << chunk_log2;
    let count = data.len().div_ceil(chunk_size);
    let mut out = vec![0u8; count * 4];
    let mut lens = Vec::with_capacity(count);
    for chunk in data.chunks(chunk_size) {
        let packed = encode_blob(chunk, codec)?;
        lens.push(packed.len() as u32);
        out.extend_from_slice(&packed);
    }
    for (i, len) in lens.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&len.to_le_bytes());
    }
    Ok(out)
}

/// Bongkar isi satu entri (kebalikan [`pack_entry`]).
fn unpack_entry(packed: &[u8], entry: &IndexEntry) -> Result<Vec<u8>, ArchiveError> {
    let name_hash = entry.name_hash;
    let raw_len = entry.raw_size as usize;
    if entry.chunk_log2 == 0 {
        return decode_blob(packed, entry.codec, raw_len, name_hash);
    }
    let chunk_size = 1usize << entry.chunk_log2;
    let count = raw_len.div_ceil(chunk_size);
    let table_len = count * 4;
    if packed.len() < table_len {
        return Err(ArchiveError::BadChunkTable { name_hash });
    }
    let mut out = Vec::with_capacity(raw_len);
    let mut pos = table_len;
    for i in 0..count {
        let len = u32::from_le_bytes(packed[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        let end = pos.checked_add(len).filter(|&e| e <= packed.len())
            .ok_or(ArchiveError::BadChunkTable { name_hash })?;
        let expect = chunk_size.min(raw_len - i * chunk_size);
        out.extend_from_slice(&decode_blob(&packed[pos..end], entry.codec, expect, name_hash)?);
        pos = end;
    }
    if pos != packed.len() {
        return Err(ArchiveError::BadChunkTable { name_hash });
    }
    Ok(out)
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
    codec: Codec,
    chunk_log2: u8,
}

/// Penulis arsip sarust.
///
/// Menumpuk isi di memori lalu menulis sekaligus (cukup untuk v1; penulisan
/// streaming untuk modpack multi-GB menyusul).
#[derive(Debug, Default)]
pub struct ArchiveWriter {
    entries: Vec<WriterEntry>,
}

impl ArchiveWriter {
    /// Penulis baru.
    pub fn new() -> ArchiveWriter {
        ArchiveWriter { entries: Vec::new() }
    }

    /// Tambah satu aset dengan kebijakan default:
    /// audio `mp3`/`ogg`/`opus` disimpan utuh (sudah terkompresi); selain itu
    /// zstd, dipecah chunk 256 KiB bila lebih dari [`CHUNK_THRESHOLD`].
    pub fn add(&mut self, path: &str, kind: AssetKind, data: Vec<u8>) -> Result<(), ArchiveError> {
        let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let (codec, chunk_log2) = match ext.as_str() {
            "mp3" | "ogg" | "opus" => (Codec::None, 0),
            _ if data.len() > CHUNK_THRESHOLD => (Codec::Zstd, DEFAULT_CHUNK_LOG2),
            _ => (Codec::Zstd, 0),
        };
        self.add_with(path, kind, data, codec, chunk_log2)
    }

    /// Tambah satu aset dengan codec dan pembagian chunk eksplisit.
    pub fn add_with(
        &mut self,
        path: &str,
        kind: AssetKind,
        data: Vec<u8>,
        codec: Codec,
        chunk_log2: u8,
    ) -> Result<(), ArchiveError> {
        if chunk_log2 != 0 && !(16..=18).contains(&chunk_log2) {
            return Err(ArchiveError::BadChunkLog2(chunk_log2));
        }
        let name = normalize_path(path);
        let name_hash = xxhash_rust::xxh3::xxh3_64(name.as_bytes());
        if let Some(lama) = self.entries.iter().find(|e| e.name_hash == name_hash) {
            return if lama.name == name {
                Err(ArchiveError::DuplicateName(name))
            } else {
                Err(ArchiveError::NameHashCollision { a: lama.name.clone(), b: name })
            };
        }
        self.entries.push(WriterEntry { name, name_hash, kind, data, codec, chunk_log2 });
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
    ///
    /// Tata letak: `[Header][Index][Tabel nama][Data][Footer]`, entri index
    /// terurut menaik menurut `name_hash`.
    pub fn write<W: Write>(&self, w: &mut W) -> Result<u64, ArchiveError> {
        // Urutkan: wajib menaik menurut name_hash untuk pencarian biner.
        let mut sorted: Vec<&WriterEntry> = self.entries.iter().collect();
        sorted.sort_by(|a, b| a.name_hash.cmp(&b.name_hash).then_with(|| a.name.cmp(&b.name)));

        let count = sorted.len();
        let index_size = count * INDEX_ENTRY_SIZE;

        // Susun buffer: header + placeholder index.
        let mut buf: Vec<u8> = Vec::with_capacity(HEADER_SIZE + index_size + 1024);
        buf.resize(HEADER_SIZE, 0);
        let index_offset = buf.len();
        buf.resize(index_offset + index_size, 0);

        // Tabel nama (wajib): string UTF-8 diakhiri NUL, urut entri.
        let names_start = buf.len();
        let mut name_offsets = Vec::with_capacity(count);
        for e in &sorted {
            name_offsets.push((buf.len() - names_start) as u32);
            buf.extend_from_slice(e.name.as_bytes());
            buf.push(0);
        }
        while buf.len() % 4 != 0 {
            buf.push(0);
        }

        // Data blob: tiap entri mulai pada offset rata 4.
        let mut index = Vec::with_capacity(count);
        for (e, name_offset) in sorted.iter().zip(&name_offsets) {
            while buf.len() as u64 % DATA_ALIGN != 0 {
                buf.push(0);
            }
            let offset = buf.len() as u64;
            let packed = pack_entry(&e.data, e.codec, e.chunk_log2)?;
            let raw_size = e.data.len() as u32;
            let crc = crc32fast::hash(&e.data);
            buf.extend_from_slice(&packed);
            index.push(IndexEntry {
                name_hash: e.name_hash,
                offset,
                packed_size: packed.len() as u32,
                raw_size,
                name_offset: *name_offset,
                crc,
                kind: e.kind,
                codec: e.codec,
                chunk_log2: e.chunk_log2,
                flags: 0,
                reserved: 0,
            });
        }

        // Tempel index final.
        let mut pos = index_offset;
        for entry in &index {
            buf[pos..pos + INDEX_ENTRY_SIZE].copy_from_slice(&entry.encode());
            pos += INDEX_ENTRY_SIZE;
        }

        // Header final.
        let header = Header {
            format_version: FORMAT_VERSION,
            flags: FLAG_NAME_TABLE,
            index_offset: index_offset as u64,
            index_size: index_size as u64,
            dict_offset: 0,
            dict_size: 0,
            file_count: count as u32,
            header_crc: 0,
            reserved: 0,
        };
        buf[..HEADER_SIZE].copy_from_slice(&header.encode());

        // Footer: hash index + hash seluruh berkas + magic.
        let index_end = index_offset + index_size;
        let index_hash = xxhash_rust::xxh3::xxh3_64(&buf[index_offset..index_end]);
        let file_hash = xxhash_rust::xxh3::xxh3_64(&buf);
        buf.extend_from_slice(&index_hash.to_le_bytes());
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

/// Arsip yang sudah tervalidasi (magic, versi, CRC header, kedua hash footer,
/// urutan index, dan konsistensi tabel nama).
#[derive(Debug, Clone)]
pub struct Archive {
    header: Header,
    index: Vec<IndexEntry>,
    names: Vec<String>,
}

impl Archive {
    /// Buka dan validasi arsip dari buffer berkas utuh (mmap menyusul).
    pub fn open(data: &[u8]) -> Result<Archive, ArchiveError> {
        if data.len() < HEADER_SIZE + FOOTER_SIZE {
            return Err(ArchiveError::Truncated {
                need: HEADER_SIZE + FOOTER_SIZE,
                have: data.len(),
            });
        }

        // Footer: [index_hash u64][file_hash u64][magic 8].
        let body_end = data.len() - FOOTER_SIZE;
        let foot = &data[body_end..];
        if foot[16..24] != FOOTER_MAGIC {
            return Err(ArchiveError::BadFooterMagic);
        }
        let stored_index_hash = u64::from_le_bytes(foot[0..8].try_into().unwrap());
        let stored_file_hash = u64::from_le_bytes(foot[8..16].try_into().unwrap());
        if stored_file_hash != xxhash_rust::xxh3::xxh3_64(&data[..body_end]) {
            return Err(ArchiveError::FileHashMismatch);
        }

        let header = Header::decode(&data[..HEADER_SIZE])?;

        // Index harus konsisten dan berada di dalam berkas.
        if header.index_size != u64::from(header.file_count) * INDEX_ENTRY_SIZE as u64 {
            return Err(ArchiveError::IndexSizeMismatch);
        }
        let start = header.index_offset as usize;
        let end = start
            .checked_add(header.index_size as usize)
            .filter(|&e| e <= body_end)
            .ok_or(ArchiveError::Truncated { need: body_end, have: data.len() })?;

        if stored_index_hash != xxhash_rust::xxh3::xxh3_64(&data[start..end]) {
            return Err(ArchiveError::IndexHashMismatch);
        }

        let mut index = Vec::with_capacity(header.file_count as usize);
        for chunk in data[start..end].chunks_exact(INDEX_ENTRY_SIZE) {
            index.push(IndexEntry::decode(chunk)?);
        }
        if index.windows(2).any(|w| w[0].name_hash >= w[1].name_hash) {
            return Err(ArchiveError::BadIndexOrder);
        }

        // Tabel nama WAJIB di v2.
        if header.flags & FLAG_NAME_TABLE == 0 {
            return Err(ArchiveError::NamesRequired);
        }
        let names_start = end;
        let mut names = Vec::with_capacity(index.len());
        for e in &index {
            let pos = names_start
                .checked_add(e.name_offset as usize)
                .filter(|&p| p < body_end)
                .ok_or(ArchiveError::InvalidName)?;
            let akhir = data[pos..body_end]
                .iter()
                .position(|&b| b == 0)
                .ok_or(ArchiveError::InvalidName)?;
            let s = std::str::from_utf8(&data[pos..pos + akhir]).map_err(|_| ArchiveError::InvalidName)?;
            if xxhash_rust::xxh3::xxh3_64(s.as_bytes()) != e.name_hash {
                return Err(ArchiveError::NameHashMismatch { name_hash: e.name_hash });
            }
            names.push(s.to_string());
        }

        Ok(Archive { header, index, names })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn entries(&self) -> &[IndexEntry] {
        &self.index
    }

    /// Nama path ternormalisasi per entri (urut sama dengan `entries()`).
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Nama entri ke-`i`.
    pub fn name_of(&self, i: usize) -> Option<&str> {
        self.names.get(i).map(|s| s.as_str())
    }

    /// Cari entri lewat path (dinormalisasi otomatis, pencarian biner).
    pub fn find(&self, path: &str) -> Option<&IndexEntry> {
        self.find_hash(hash_path(path))
    }

    /// Cari entri lewat hash path (pencarian biner).
    pub fn find_hash(&self, name_hash: u64) -> Option<&IndexEntry> {
        self.index
            .binary_search_by_key(&name_hash, |e| e.name_hash)
            .ok()
            .map(|i| &self.index[i])
    }

    /// Baca data satu entri dari buffer utuh, verifikasi CRC.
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

        let raw: Cow<'a, [u8]> = match (entry.codec, entry.chunk_log2) {
            (Codec::None, 0) => {
                if entry.packed_size != entry.raw_size {
                    return Err(ArchiveError::EntryCrcMismatch { name_hash: entry.name_hash });
                }
                Cow::Borrowed(packed)
            }
            _ => Cow::Owned(unpack_entry(packed, entry)?),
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

// ---------------------------------------------------------------------------
// Uji
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn data_pola(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i.wrapping_mul(31).wrapping_add(7)) as u8).collect()
    }

    fn buat_arsip() -> Vec<u8> {
        let mut w = ArchiveWriter::new();
        w.add("models/infernus.dff", AssetKind::Model, b"DATA-MODEL".to_vec()).unwrap();
        w.add("texdb/infernus.txd", AssetKind::Texture, b"DATA-TEKSTUR-PANJANG-SEKALI".to_vec()).unwrap();
        w.add("audio/sfx/radio.ogg", AssetKind::Audio, vec![0u8; 100]).unwrap();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        cur.into_inner()
    }

    /// Perbaiki `file_hash` di footer (tanpa menyentuh `index_hash`).
    fn perbaiki_file_hash(data: &mut [u8]) {
        let n = data.len();
        let fh = xxhash_rust::xxh3::xxh3_64(&data[..n - FOOTER_SIZE]);
        data[n - FOOTER_SIZE + 8..n - FOOTER_SIZE + 16].copy_from_slice(&fh.to_le_bytes());
    }

    /// Perbaiki `index_hash` lalu `file_hash` (urutan penting).
    fn perbaiki_kedua_hash(data: &mut [u8]) {
        let n = data.len();
        let ioff = u64::from_le_bytes(data[16..24].try_into().unwrap()) as usize;
        let isize = u64::from_le_bytes(data[24..32].try_into().unwrap()) as usize;
        let ih = xxhash_rust::xxh3::xxh3_64(&data[ioff..ioff + isize]);
        data[n - FOOTER_SIZE..n - FOOTER_SIZE + 8].copy_from_slice(&ih.to_le_bytes());
        perbaiki_file_hash(data);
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
        let data = buat_arsip();
        let arsip = Archive::open(&data).unwrap();
        assert_eq!(arsip.entries().len(), 3);

        let e = arsip.find("models/infernus.dff").unwrap();
        assert_eq!(e.kind, AssetKind::Model);
        let isi = arsip.read_entry(&data, e).unwrap();
        assert_eq!(&isi[..], b"DATA-MODEL");

        let isi = arsip.read_path(&data, "audio/sfx/radio.ogg").unwrap();
        assert_eq!(isi.len(), 100);

        // Nama tabel konsisten dengan entri.
        let idx = arsip.entries().iter().position(|x| x.name_hash == e.name_hash).unwrap();
        assert_eq!(arsip.name_of(idx), Some("models/infernus.dff"));
    }

    #[test]
    fn entri_terurut_dan_cari_biner_banyak() {
        let mut w = ArchiveWriter::new();
        for i in 0..200 {
            w.add(&format!("data/file_{i:03}.dat"), AssetKind::Config, vec![i as u8]).unwrap();
        }
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        let data = cur.into_inner();
        let arsip = Archive::open(&data).unwrap();
        for i in 0..200 {
            let e = arsip.find(&format!("data/file_{i:03}.dat")).unwrap();
            assert_eq!(e.raw_size, 1);
        }
    }

    #[test]
    fn normalisasi_path_konsisten() {
        assert_eq!(hash_path("./Models\\Infernus.DFF"), hash_path("models/infernus.dff"));
        assert_eq!(normalize_path(".\\A\\B.C"), "a/b.c");
    }

    #[test]
    fn hash_footer_mendeteksi_kerusakan() {
        let mut data = buat_arsip();
        let n = data.len();
        data[n - FOOTER_SIZE - 10] ^= 0xFF; // rusak isi, footer tidak diubah
        assert!(matches!(Archive::open(&data), Err(ArchiveError::FileHashMismatch)));
    }

    #[test]
    fn index_hash_mendeteksi_kerusakan_index() {
        let mut data = buat_arsip();
        data[HEADER_SIZE] ^= 0xFF; // rusak byte pertama index
        perbaiki_file_hash(&mut data); // file_hash sengaja dibiarkan valid
        assert!(matches!(Archive::open(&data), Err(ArchiveError::IndexHashMismatch)));
    }

    #[test]
    fn crc_entri_mendeteksi_kerusakan_data() {
        let mut data = buat_arsip();
        let off = { Archive::open(&data).unwrap().entries()[0].offset as usize };
        data[off] ^= 0xFF; // rusak isi aset
        perbaiki_kedua_hash(&mut data); // lapisan footer diperbaiki agar galat entri yang muncul

        let arsip = Archive::open(&data).unwrap();
        let e = &arsip.entries()[0];
        assert!(matches!(
            arsip.read_entry(&data, e),
            Err(ArchiveError::EntryCrcMismatch { .. })
        ));
    }

    #[test]
    fn nama_tabel_dijaga_hashnya() {
        let mut data = buat_arsip();
        // Cari 'i' pertama di tabel nama dan rusak (tetap ASCII, tetap NUL-terminated).
        let ioff = u64::from_le_bytes(data[16..24].try_into().unwrap()) as usize;
        let isize = u64::from_le_bytes(data[24..32].try_into().unwrap()) as usize;
        let names_start = ioff + isize;
        let pos = data[names_start..].iter().position(|&b| b == b'i').unwrap() + names_start;
        data[pos] = b'j';
        perbaiki_kedua_hash(&mut data);
        assert!(matches!(Archive::open(&data), Err(ArchiveError::NameHashMismatch { .. })));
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
    fn chunk_log2_tidak_sah_ditolak() {
        let mut w = ArchiveWriter::new();
        assert!(matches!(
            w.add_with("a.dat", AssetKind::Config, vec![1], Codec::Zstd, 12),
            Err(ArchiveError::BadChunkLog2(12))
        ));
    }

    #[test]
    fn versi_salah_ditolak() {
        let mut data = buat_arsip();
        data[8] = 99; // format_version byte pertama
        // Perbaiki CRC header DAN kedua hash footer, supaya penolakan murni
        // karena versi — bukan karena integritas.
        let mut tmp = [0u8; HEADER_SIZE];
        tmp.copy_from_slice(&data[..HEADER_SIZE]);
        tmp[52..56].fill(0);
        let crc = crc32fast::hash(&tmp);
        data[52..56].copy_from_slice(&crc.to_le_bytes());
        perbaiki_kedua_hash(&mut data);
        assert!(matches!(Archive::open(&data), Err(ArchiveError::UnsupportedVersion(99))));
    }

    #[test]
    fn aset_tidak_ada_ditolak() {
        let data = buat_arsip();
        let arsip = Archive::open(&data).unwrap();
        assert!(matches!(
            arsip.read_path(&data, "models/tidak_ada.dff"),
            Err(ArchiveError::NotFound(_))
        ));
    }

    #[test]
    fn roundtrip_zstd_utuh() {
        let isi = b"teks konfigurasi yang cukup panjang untuk dikompresi zstd".repeat(20);
        let mut w = ArchiveWriter::new();
        w.add("data/config.dat", AssetKind::Config, isi.clone()).unwrap();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        let data = cur.into_inner();
        let arsip = Archive::open(&data).unwrap();
        let e = arsip.find("data/config.dat").unwrap();
        assert_eq!(e.codec, Codec::Zstd);
        assert_eq!(e.chunk_log2, 0);
        assert!(e.packed_size < e.raw_size);
        assert_eq!(&arsip.read_entry(&data, e).unwrap()[..], &isi[..]);
    }

    #[test]
    fn roundtrip_chunk_besar() {
        let isi = data_pola(1024 * 1024); // 1 MiB -> dipecah chunk
        let mut w = ArchiveWriter::new();
        w.add("models/besar.dff", AssetKind::Model, isi.clone()).unwrap();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        let data = cur.into_inner();
        let arsip = Archive::open(&data).unwrap();
        let e = arsip.find("models/besar.dff").unwrap();
        assert_eq!(e.chunk_log2, DEFAULT_CHUNK_LOG2);
        assert_eq!(e.raw_size, isi.len() as u32);
        assert_eq!(&arsip.read_entry(&data, e).unwrap()[..], &isi[..]);
    }

    #[test]
    fn roundtrip_lz4() {
        let isi = data_pola(4096);
        let mut w = ArchiveWriter::new();
        w.add_with("data/a.bin", AssetKind::Unknown, isi.clone(), Codec::Lz4, 0).unwrap();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        let data = cur.into_inner();
        let arsip = Archive::open(&data).unwrap();
        let e = arsip.find("data/a.bin").unwrap();
        assert_eq!(e.codec, Codec::Lz4);
        assert_eq!(&arsip.read_entry(&data, e).unwrap()[..], &isi[..]);
    }

    #[test]
    fn audio_disimpan_utuh() {
        let isi = data_pola(2048);
        let mut w = ArchiveWriter::new();
        w.add("audio/bank/track.mp3", AssetKind::Audio, isi.clone()).unwrap();
        let mut cur = Cursor::new(Vec::new());
        w.write(&mut cur).unwrap();
        let data = cur.into_inner();
        let arsip = Archive::open(&data).unwrap();
        let e = arsip.find("audio/bank/track.mp3").unwrap();
        assert_eq!(e.codec, Codec::None);
        assert_eq!(e.packed_size, e.raw_size);
        assert_eq!(&arsip.read_entry(&data, e).unwrap()[..], &isi[..]);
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
