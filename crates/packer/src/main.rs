//! sarust-packer — CLI PC/Termux untuk mengemas folder aset mentah milik
//! pengguna menjadi arsip OBB sarust. Spesifikasi arsip: `docs/obb-format.md`.
//!
//! Inti proses (seleksi varian GPU + inventory + kemas) ada di `lib.rs` dan
//! juga dipakai oleh APK lewat JNI (menu kompiler di aplikasi).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sarust_archive::{Archive, ArchiveError, ArchiveWriter, AssetKind};
use sarust_packer::build_folder;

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
    /// Keluaran default: data/<nama-folder-asal>/sarust.obb + build-report.txt.
    /// Lewati --out untuk memilih folder keluaran lain (mis. folder asal itu
    /// sendiri untuk mode satu-folder).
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
        Command::Build { input, out } => {
            let mut cetak = |p: sarust_packer::Progres| {
                if !p.pesan.is_empty() {
                    println!("[{}] {}", p.fase, p.pesan);
                }
            };
            let hasil = build_folder(&input, out.as_deref(), &mut cetak)
                .map_err(|e| galat_input(e))?;
            print!("{}", hasil.laporan);
            println!("Laporan: {}", hasil.arsip.with_file_name("build-report.txt").display());
            println!(
                "OK: {} aset tervalidasi (magic, versi {}, CRC entri, hash index & footer)",
                hasil.jumlah_simpan,
                sarust_archive::FORMAT_VERSION
            );
            Ok(())
        }
        Command::Pack { input, output } => pack(&input, &output),
        Command::Verify { archive } => verify(&archive),
        Command::List { archive } => list(&archive),
        Command::Extract { archive, output } => extract(&archive, &output),
    }
}

fn galat_input(pesan: impl Into<String>) -> ArchiveError {
    ArchiveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, pesan.into()))
}

// ---------------------------------------------------------------------------
// pack — primitif kemas mentah
// ---------------------------------------------------------------------------

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), ArchiveError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out)?;
        } else {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if !sarust_packer::diabaikan(&rel_str) {
                out.push((rel_str, path));
            }
        }
    }
    Ok(())
}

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
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&tmp)?;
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

fn read_archive(path: &Path) -> Result<(memmap2::Mmap, Archive), ArchiveError> {
    // mmap: arsip ber-GB tidak pernah dimuat utuh ke memori.
    let file = fs::File::open(path)?;
    let data = unsafe { memmap2::Mmap::map(&file) }?;
    let arsip = Archive::open(&data)?;
    Ok((data, arsip))
}

fn verify(path: &Path) -> Result<(), ArchiveError> {
    // Streaming: buffer tetap ~256 KiB walau arsip ber-GB.
    let jumlah = sarust_archive::verify_file(path)?;
    println!(
        "OK: {jumlah} aset tervalidasi (magic, versi {}, CRC entri, hash index & footer)",
        sarust_archive::FORMAT_VERSION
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
