//! sarust-packer — CLI PC untuk mengemas folder aset mentah milik pengguna
//! menjadi arsip OBB sarust. Spesifikasi arsip: `docs/obb-format.md`.
//!
//! Status M0: perintah `pack`, `verify`, `list` dengan codec `none`.
//! M1: konversi tekstur (ASTC), audio (Opus/OGG), dedup hash, kompresi
//! zstd/lz4 per chunk, rebuild inkremental, paralelisme rayon.

use std::fs;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sarust_archive::{Archive, ArchiveError, ArchiveWriter, AssetKind};

#[derive(Parser)]
#[command(
    name = "sarust-packer",
    version,
    about = "Kemas folder aset menjadi arsip OBB sarust",
    long_about = "Mengemas folder aset mentah milik pengguna menjadi arsip OBB \
                  biner sarust. Packer tidak pernah mengunggah atau membagikan \
                  data; keluaran hanya untuk perangkatmu sendiri. \
                  Spesifikasi format: docs/obb-format.md"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Kemas folder input menjadi satu arsip
    Pack {
        /// Folder sumber (aset milik pengguna)
        #[arg(value_name = "INPUT_DIR")]
        input: PathBuf,
        /// Berkas arsip keluaran
        #[arg(value_name = "OUTPUT")]
        output: PathBuf,
        /// Tanpa tabel nama path (lebih kecil; pencarian tetap lewat hash)
        #[arg(long)]
        no_names: bool,
    },
    /// Verifikasi integritas arsip (header, CRC entri, hash footer)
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
        Command::Pack { input, output, no_names } => pack(&input, &output, no_names),
        Command::Verify { archive } => verify(&archive),
        Command::List { archive } => list(&archive),
    }
}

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
            out.push((rel_str, path));
        }
    }
    Ok(())
}

fn pack(input: &Path, output: &Path, no_names: bool) -> Result<(), ArchiveError> {
    if !input.is_dir() {
        return Err(ArchiveError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("bukan folder: {}", input.display()),
        )));
    }

    let mut files = Vec::new();
    collect_files(input, input, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(ArchiveError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "folder input kosong",
        )));
    }

    let mut writer = ArchiveWriter::new();
    writer.set_name_table(!no_names);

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
    let mut file = fs::File::create(output)?;
    let size = writer.write(&mut file)?;

    println!(
        "\nTerkemas: {} aset, {} byte mentah -> {} byte ({})",
        writer.len(),
        total_raw,
        size,
        output.display()
    );

    // Verifikasi segera setelah menulis: baca balik, cocokkan hash.
    verify(output)?;
    Ok(())
}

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
        "OK: {} aset tervalidasi (magic, versi {}, CRC entri, hash footer)",
        arsip.entries().len(),
        arsip.header().format_version
    );
    Ok(())
}

fn list(path: &Path) -> Result<(), ArchiveError> {
    let (data, arsip) = read_archive(path)?;
    println!("{:<18} {:>10} {:>10} {:>6} {:>6}  nama", "hash", "packed", "raw", "kind", "codec");
    for (i, e) in arsip.entries().iter().enumerate() {
        let nama = arsip
            .name_of(i)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("(hash {:#018x})", e.name_hash));
        println!(
            "{:#018x} {:>10} {:>10} {:>6} {:>6}  {}",
            e.name_hash,
            e.packed_size,
            e.raw_size,
            e.kind.as_u8(),
            e.codec.as_u8(),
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
