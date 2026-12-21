//! sarust-packer — CLI PC untuk mengemas folder aset mentah milik pengguna
//! menjadi arsip OBB sarust. Spesifikasi arsip: `docs/obb-format.md`.
//!
//! Perintah utama `build`: seleksi varian GPU texdb (buang dxt/pvr/360 bila
//! ada padanan etc), inventory per jenis aset, lalu kemas ke arsip `.sarust`.
//! Konversi isi (IMG, OSW, PVR) menyusul pada iterasi berikutnya.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sarust_archive::{Archive, ArchiveError, ArchiveWriter, AssetKind};

#[derive(Parser)]
#[command(
    name = "sarust-packer",
    version,
    about = "Kompiler aset: seleksi + kemas folder aset menjadi arsip OBB sarust",
    long_about = "Mengemas folder aset mentah milik pengguna (hasil ekstrak OBB \\\n                  dan/atau racikan modpack) menjadi arsip OBB biner sarust, \\\n                  lengkap dengan seleksi varian GPU dan laporan inventory. \\\n                  Packer tidak pernah mengunggah atau membagikan data; \\\n                  keluaran hanya untuk perangkatmu sendiri. \\\n                  Spesifikasi format: docs/obb-format.md"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Kompiler aset: seleksi varian + inventory + kemas folder asal
    ///
    /// Keluaran default: modpack/<nama-folder-asal>/<nama-folder-asal>.sarust
    /// + build-report.txt. Lewati --out untuk memilih folder keluaran lain
    /// (mis. folder asal itu sendiri untuk mode satu-folder).
    Build {
        /// Folder asal (isi bebas: hasil OBB ori, racikan modpack, dst.)
        #[arg(value_name = "FOLDER_ASAL")]
        input: PathBuf,
        /// Folder keluaran (default: modpack/<nama-folder-asal>)
        #[arg(long, value_name = "FOLDER")]
        out: Option<PathBuf>,
    },
    /// Kemas folder input menjadi satu arsip (tanpa seleksi)
    Pack {
        /// Folder sumber (aset milik pengguna)
        #[arg(value_name = "INPUT_DIR")]
        input: PathBuf,
        /// Berkas arsip keluaran
        #[arg(value_name = "OUTPUT")]
        output: PathBuf,
    },
    /// Verifikasi integritas arsip (header, CRC entri, hash index & footer)
    Verify {
        /// Berkas arsip
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
    },
    /// Tampilkan daftar isi arsip
    List {
        /// Berkas arsip
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
    },
    /// Keluarkan semua aset dari arsip ke folder (debug/verifikasi)
    Extract {
        /// Berkas arsip
        #[arg(value_name = "ARCHIVE")]
        archive: PathBuf,
        /// Folder tujuan
        #[arg(value_name = "OUTPUT_DIR")]
        output: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("sarust-packer: gagal: {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), ArchiveError> {
    match cli.command {
        Command::Build { input, out } => build(&input, out.as_deref()),
        Command::Pack { input, output } => pack(&input, &output),
        Command::Verify { archive } => verify(&archive),
        Command::List { archive } => list(&archive),
        Command::Extract { archive, output } => extract(&archive, &output),
    }
}

// ---------------------------------------------------------------------------
// Seleksi varian GPU texdb
// ---------------------------------------------------------------------------

/// Varian yang dikenal pada nama berkas `set.<varian>.<ekstensi>`.
const VARIAN: [&str; 6] = ["dxt", "etc", "pvr", "360", "unc", "rename"];

/// Keputusan seleksi untuk satu berkas.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Keputusan {
    /// Masuk arsip apa adanya.
    Simpan,
    /// Masuk arsip dengan nama baru (konvensi `rename` -> varian `etc`).
    SimpanJadi(String),
    /// Dibuang dari arsip + alasan.
    Buang(String),
    /// Masuk arsip, dengan catatan untuk iterasi berikutnya.
    SimpanCatat(String),
}

/// Pecah nama berkas `set.varian.ekstensi` -> (set, varian huruf kecil, ekstensi).
fn pecah_varian(nama: &str) -> Option<(&str, String, &str)> {
    let mut bagi = nama.rsplitn(3, '.');
    let ekstensi = bagi.next()?;
    let varian = bagi.next()?;
    let set = bagi.next()?;
    if set.is_empty() || ekstensi.is_empty() {
        return None;
    }
    let v = varian.to_ascii_lowercase();
    if VARIAN.contains(&v.as_str()) {
        Some((set, v, ekstensi))
    } else {
        None
    }
}

/// Tentukan keputusan seleksi untuk seluruh daftar nama berkas (path relatif,
/// `/` sebagai pemisah). Murni dan dapat diuji tanpa sistem berkas.
fn seleksi(daftar: &[String]) -> Vec<(String, Keputusan)> {
    // `*.unc.tmb` selalu disertakan (pendamping varian, bukan varian GPU).
    // Berkas lain dikelompokkan per (set, ekstensi).
    type Kunci = (String, String); // (set_lowercase, ekstensi_lowercase)
    let mut kelompok: BTreeMap<Kunci, Vec<(String, String)>> = BTreeMap::new(); // (nama_asli, varian)
    let mut hasil: Vec<(String, Keputusan)> = Vec::new();

    for nama in daftar {
        let berkas = nama.rsplit('/').next().unwrap_or(nama);
        if berkas.to_ascii_lowercase().ends_with(".unc.tmb") {
            hasil.push((nama.clone(), Keputusan::Simpan));
            continue;
        }
        match pecah_varian(berkas) {
            Some((set, varian, ekstensi)) => {
                let kunci = (set.to_ascii_lowercase(), ekstensi.to_ascii_lowercase());
                kelompok.entry(kunci).or_default().push((nama.clone(), varian));
            }
            None => hasil.push((nama.clone(), Keputusan::Simpan)),
        }
    }

    for ((set, ekstensi), isi) in kelompok {
        let ada_rename = isi.iter().any(|(_, v)| v == "rename");
        let ada_etc = isi.iter().any(|(_, v)| v == "etc");
        for (nama, varian) in isi {
            let prefix = match nama.rfind('/') {
                Some(i) => &nama[..i + 1],
                None => "",
            };
            let keputusan = if ada_rename {
                if varian == "rename" {
                    Keputusan::SimpanJadi(format!("{prefix}{set}.etc.{ekstensi}"))
                } else {
                    Keputusan::Buang("digantikan varian rename (mod)".to_string())
                }
            } else if ada_etc {
                if varian == "etc" {
                    Keputusan::Simpan
                } else {
                    Keputusan::Buang(format!("varian {varian} tidak dipakai (ada padanan etc)"))
                }
            } else {
                Keputusan::SimpanCatat(
                    "tanpa varian etc — konversi ke varian target menyusul".to_string(),
                )
            };
            hasil.push((nama, keputusan));
        }
    }

    hasil.sort_by(|a, b| a.0.cmp(&b.0));
    hasil
}

/// Apakah nama berkas harus diabaikan saat pemindaian (arsip keluaran, laporan,
/// berkas tersembunyi).
fn diabaikan(nama: &str) -> bool {
    let berkas = nama.rsplit('/').next().unwrap_or(nama);
    berkas.starts_with('.')
        || berkas.ends_with(".sarust")
        || berkas.ends_with(".sarust.tmp")
        || berkas.eq_ignore_ascii_case("build-report.txt")
}

// ---------------------------------------------------------------------------
// Pemindaian folder
// ---------------------------------------------------------------------------

/// Kumpulkan semua berkas di bawah `root` sebagai (path relatif, path absolut),
/// terurut untuk hasil yang deterministik.
fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), ArchiveError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out)?;
        } else {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if !diabaikan(&rel_str) {
                out.push((rel_str, path));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// build — kompiler aset
// ---------------------------------------------------------------------------

fn build(input: &Path, out: Option<&Path>) -> Result<(), ArchiveError> {
    if !input.is_dir() {
        return Err(galat_input(format!("bukan folder: {}", input.display())));
    }
    let nama_folder = input
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "aset".to_string());

    let mut files = Vec::new();
    collect_files(input, input, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(galat_input("folder input kosong (atau hanya berisi berkas yang diabaikan)"));
    }

    // Seleksi varian GPU.
    let daftar_nama: Vec<String> = files.iter().map(|(n, _)| n.clone()).collect();
    let keputusan = seleksi(&daftar_nama);

    // Inventory per jenis aset (ukuran mentah berkas yang DISIMPAN).
    let mut inventory: BTreeMap<String, (u64, u64)> = BTreeMap::new(); // jenis -> (jumlah, byte)
    let mut laporan: Vec<String> = Vec::new();
    let mut jumlah_simpan = 0u64;
    let mut jumlah_buang = 0u64;
    let mut jumlah_catat = 0u64;

    let mut writer = ArchiveWriter::new();
    for ((nama, abs), (_, keputusan)) in files.iter().zip(&keputusan) {
        match keputusan {
            Keputusan::Buang(alasan) => {
                jumlah_buang += 1;
                laporan.push(format!("buang    {nama}  ({alasan})"));
            }
            Keputusan::Simpan | Keputusan::SimpanCatat(_) | Keputusan::SimpanJadi(_) => {
                let (nama_arsip, catatan) = match keputusan {
                    Keputusan::SimpanJadi(jadi) => (jadi.clone(), Some("dinormalisasi dari varian rename".to_string())),
                    Keputusan::SimpanCatat(c) => {
                        jumlah_catat += 1;
                        (nama.clone(), Some(c.clone()))
                    }
                    _ => (nama.clone(), None),
                };
                let data = fs::read(abs)?;
                let kind = abs
                    .extension()
                    .map(|e| AssetKind::from_extension(&e.to_string_lossy()))
                    .unwrap_or(AssetKind::Unknown);
                let slot = inventory.entry(format!("{kind:?}")).or_insert((0, 0));
                slot.0 += 1;
                slot.1 += data.len() as u64;
                writer.add(&nama_arsip, kind, data)?;
                jumlah_simpan += 1;
                match catatan {
                    Some(c) => laporan.push(format!("catatan  {nama} -> {nama_arsip}  ({c})")),
                    None => laporan.push(format!("simpan   {nama}")),
                }
            }
        }
    }

    // Folder keluaran + nama arsip mengikuti nama folder asal.
    let out_dir = out
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("modpack").join(&nama_folder));
    fs::create_dir_all(&out_dir)?;
    let arsip_path = out_dir.join(format!("{nama_folder}.sarust"));

    // Tulis ke berkas sementara lalu rename (atomik).
    let tmp_path = out_dir.join(format!("{nama_folder}.sarust.tmp"));
    {
        let mut file = fs::File::create(&tmp_path)?;
        writer.write(&mut file)?;
    }
    fs::rename(&tmp_path, &arsip_path)?;

    // Ringkasan.
    let mut total_raw: u64 = 0;
    for (_, (_, byte)) in &inventory {
        total_raw += byte;
    }
    let ukuran_arsip = fs::metadata(&arsip_path)?.len();

    let mut ringkas = String::new();
    ringkas.push_str("Laporan build sarust-packer\n");
    ringkas.push_str("===========================\n");
    ringkas.push_str(&format!("sumber    : {}\n", input.display()));
    ringkas.push_str(&format!("keluaran  : {} ({} byte)\n", arsip_path.display(), ukuran_arsip));
    ringkas.push_str(&format!("mentah    : {total_raw} byte\n"));
    ringkas.push_str("\nInventory per jenis aset (yang disimpan):\n");
    for (jenis, (jumlah, byte)) in &inventory {
        ringkas.push_str(&format!("  {jenis:<12} {jumlah:>6} berkas  {byte:>12} byte\n"));
    }
    ringkas.push_str("\nSeleksi varian GPU:\n");
    for baris in &laporan {
        ringkas.push_str("  ");
        ringkas.push_str(baris);
        ringkas.push('\n');
    }
    ringkas.push_str(&format!(
        "\nRangkuman: {jumlah_simpan} dikemas, {jumlah_buang} dibuang, {jumlah_catat} perlu konversi lanjutan\n"
    ));

    let report_path = out_dir.join("build-report.txt");
    fs::write(&report_path, &ringkas)?;
    print!("{ringkas}");
    println!("Laporan: {}", report_path.display());

    // Verifikasi segera setelah menulis.
    verify(&arsip_path)?;
    Ok(())
}

fn galat_input(pesan: impl Into<String>) -> ArchiveError {
    ArchiveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, pesan.into()))
}

// ---------------------------------------------------------------------------
// pack — primitif kemas mentah
// ---------------------------------------------------------------------------

fn pack(input: &Path, output: &Path) -> Result<(), ArchiveError> {
    if !input.is_dir() {
        return Err(galat_input(format!("bukan folder: {}", input.display())));
    }

    let mut files = Vec::new();
    collect_files(input, input, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(galat_input("folder input kosong"));
    }

    let mut writer = ArchiveWriter::new();
    let mut total_raw: u64 = 0;
    for (rel, abs) in &files {
        let data = fs::read(abs)?;
        total_raw += data.len() as u64;
        let kind = abs
            .extension()
            .map(|e| AssetKind::from_extension(&e.to_string_lossy()))
            .unwrap_or(AssetKind::Unknown);
        writer.add(rel, kind, data)?;
        println!("  + {rel}");
    }

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = output.with_extension("sarust.tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        writer.write(&mut file)?;
    }
    fs::rename(&tmp, output)?;

    println!(
        "\nTerkemas: {} aset, {} byte mentah -> {} byte ({})",
        writer.len(),
        total_raw,
        fs::metadata(output)?.len(),
        output.display()
    );

    verify(output)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// verify / list / extract
// ---------------------------------------------------------------------------

fn read_archive(path: &Path) -> Result<(Vec<u8>, Archive), ArchiveError> {
    let data = fs::read(path)?;
    let arsip = Archive::open(&data)?;
    Ok((data, arsip))
}

fn verify(path: &Path) -> Result<(), ArchiveError> {
    let (data, arsip) = read_archive(path)?;
    for entry in arsip.entries() {
        arsip.read_entry(&data, entry)?;
    }
    println!(
        "OK: {} aset tervalidasi (magic, versi {}, CRC entri, hash index & footer)",
        arsip.entries().len(),
        arsip.header().format_version
    );
    Ok(())
}

fn list(path: &Path) -> Result<(), ArchiveError> {
    let (data, arsip) = read_archive(path)?;
    println!(
        "{:<18} {:>10} {:>10} {:>5} {:>5} {:>5}  nama",
        "hash", "packed", "raw", "kind", "codec", "chunk"
    );
    for (i, e) in arsip.entries().iter().enumerate() {
        let nama = arsip
            .name_of(i)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("(hash {:#018x})", e.name_hash));
        println!(
            "{:#018x} {:>10} {:>10} {:>5} {:>5} {:>5}  {}",
            e.name_hash,
            e.packed_size,
            e.raw_size,
            e.kind.as_u8(),
            e.codec.as_u8(),
            e.chunk_log2,
            nama
        );
    }
    // Pastikan arsip tetap tervalidasi saat dicetak.
    for entry in arsip.entries() {
        arsip.read_entry(&data, entry)?;
    }
    println!("total {} aset", arsip.entries().len());
    Ok(())
}

fn extract(path: &Path, out_dir: &Path) -> Result<(), ArchiveError> {
    let (data, arsip) = read_archive(path)?;
    fs::create_dir_all(out_dir)?;
    for (i, entry) in arsip.entries().iter().enumerate() {
        let nama = arsip.name_of(i).unwrap_or_default();
        // Tolak path berbahaya dari arsip (pertahanan lapis ganda).
        if nama.split('/').any(|s| s == "..") || nama.starts_with('/') {
            return Err(galat_input(format!("path arsip tidak aman: {nama}")));
        }
        let tujuan = out_dir.join(nama);
        if let Some(parent) = tujuan.parent() {
            fs::create_dir_all(parent)?;
        }
        let isi = arsip.read_entry(&data, entry)?;
        let mut f = fs::File::create(&tujuan)?;
        f.write_all(&isi)?;
        println!("  -> {nama}");
    }
    println!("{} aset diekstrak ke {}", arsip.entries().len(), out_dir.display());
    Ok(())
}

// ---------------------------------------------------------------------------
// Uji aturan seleksi
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn daftar(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn cari(hasil: &[(String, Keputusan)], nama: &str) -> Keputusan {
        hasil.iter().find(|(n, _)| n == nama).map(|(_, k)| k.clone()).unwrap()
    }

    #[test]
    fn dxt_dibuang_karena_ada_etc() {
        let hasil = seleksi(&daftar(&["texdb/gta3.dxt.dat", "texdb/gta3.etc.dat"]));
        assert_eq!(cari(&hasil, "texdb/gta3.etc.dat"), Keputusan::Simpan);
        assert!(matches!(cari(&hasil, "texdb/gta3.dxt.dat"), Keputusan::Buang(_)));
    }

    #[test]
    fn pvr_saja_disimpan_dengan_catatan() {
        let hasil = seleksi(&daftar(&["texdb/player.pvr.dat"]));
        assert!(matches!(cari(&hasil, "texdb/player.pvr.dat"), Keputusan::SimpanCatat(_)));
    }

    #[test]
    fn rename_menang_dan_dinormalisasi_ke_etc() {
        let hasil = seleksi(&daftar(&["texdb/txd.rename.dat", "texdb/txd.etc.dat", "texdb/txd.dxt.dat"]));
        assert_eq!(
            cari(&hasil, "texdb/txd.rename.dat"),
            Keputusan::SimpanJadi("texdb/txd.etc.dat".to_string())
        );
        assert!(matches!(cari(&hasil, "texdb/txd.etc.dat"), Keputusan::Buang(_)));
        assert!(matches!(cari(&hasil, "texdb/txd.dxt.dat"), Keputusan::Buang(_)));
    }

    #[test]
    fn unc_tmb_selalu_simpan() {
        let hasil = seleksi(&daftar(&["texdb/gta3.unc.tmb", "texdb/gta3.etc.tmb"]));
        assert_eq!(cari(&hasil, "texdb/gta3.unc.tmb"), Keputusan::Simpan);
        assert_eq!(cari(&hasil, "texdb/gta3.etc.tmb"), Keputusan::Simpan);
    }

    #[test]
    fn file_biasa_dan_varian_asing_lolos() {
        let hasil = seleksi(&daftar(&["data/main.scm", "models/gta3.img", "texdb/gta3.txt"]));
        assert_eq!(cari(&hasil, "data/main.scm"), Keputusan::Simpan);
        assert_eq!(cari(&hasil, "models/gta3.img"), Keputusan::Simpan);
        assert_eq!(cari(&hasil, "texdb/gta3.txt"), Keputusan::Simpan);
    }

    #[test]
    fn kelompok_per_ekstensi_tidak_silang() {
        // dxt.dat dibuang karena etc.dat ada; pvr.tmb tetap karena tidak ada etc.tmb.
        let hasil = seleksi(&daftar(&[
            "texdb/txd.dxt.dat",
            "texdb/txd.etc.dat",
            "texdb/txd.pvr.tmb",
        ]));
        assert!(matches!(cari(&hasil, "texdb/txd.dxt.dat"), Keputusan::Buang(_)));
        assert_eq!(cari(&hasil, "texdb/txd.etc.dat"), Keputusan::Simpan);
        assert!(matches!(cari(&hasil, "texdb/txd.pvr.tmb"), Keputusan::SimpanCatat(_)));
    }

    #[test]
    fn aturan_diabaikan() {
        assert!(diabaikan("arsip.sarust"));
        assert!(diabaikan("mod/build-report.txt"));
        assert!(diabaikan(".hidden"));
        assert!(!diabaikan("texdb/gta3.dat"));
    }
}
