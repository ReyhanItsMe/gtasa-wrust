//! Inti proses kemas sarust — dipakai oleh CLI `sarust-packer` dan oleh APK
//! lewat JNI (menu kompiler di aplikasi). Lapisan CLI tetap di `main.rs`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sarust_archive::{ArchiveWriter, AssetKind};

// ---------------------------------------------------------------------------
// Seleksi varian GPU texdb
// ---------------------------------------------------------------------------

/// Varian yang dikenal pada nama berkas `set.<varian>.<ekstensi>`.
const VARIAN: [&str; 6] = ["dxt", "etc", "pvr", "360", "unc", "rename"];

/// Keputusan seleksi untuk satu berkas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keputusan {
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
pub fn seleksi(daftar: &[String]) -> Vec<(String, Keputusan)> {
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
pub fn diabaikan(nama: &str) -> bool {
    let berkas = nama.rsplit('/').next().unwrap_or(nama);
    berkas.starts_with('.')
        || berkas.ends_with(".sarust")
        || berkas.ends_with(".sarust.tmp")
        || berkas.eq_ignore_ascii_case("sarust.obb")
        || berkas.eq_ignore_ascii_case("sarust.obb.tmp")
        || berkas.eq_ignore_ascii_case("build-report.txt")
}

// ---------------------------------------------------------------------------
// Pemindaian folder
// ---------------------------------------------------------------------------

/// Kumpulkan semua berkas di bawah `root` sebagai (path relatif, path absolut),
/// terurut untuk hasil yang deterministik.
fn collect_files(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let baca = fs::read_dir(dir).map_err(|e| format!("gagal membaca {}: {e}", dir.display()))?;
    for entry in baca {
        let entry = entry.map_err(|e| format!("galat I/O: {e}"))?;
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
// Progres build
// ---------------------------------------------------------------------------

/// Laporan kemajuan untuk antarmuka (CLI mencetak, APK menampilkan).
#[derive(Debug, Clone)]
pub struct Progres {
    /// Berkas yang sudah selesai diproses.
    pub done: usize,
    /// Total berkas (0 bila belum diketahui).
    pub total: usize,
    /// Fase: `memindai` / `memproses` / `menulis` / `memverifikasi` / `selesai`.
    pub fase: String,
    /// Keterangan pendek (mis. nama berkas yang sedang diproses).
    pub pesan: String,
}

/// Hasil akhir [`build_folder`].
#[derive(Debug, Clone)]
pub struct HasilBuild {
    /// Path arsip hasil.
    pub arsip: PathBuf,
    /// Isi laporan (sama dengan `build-report.txt`).
    pub laporan: String,
    pub jumlah_simpan: u64,
    pub jumlah_buang: u64,
    pub jumlah_catat: u64,
    pub total_raw: u64,
    pub ukuran_arsip: u64,
}

// ---------------------------------------------------------------------------
// build_folder — kompiler aset
// ---------------------------------------------------------------------------

/// Kompilasi folder asal menjadi satu arsip `.sarust` + `build-report.txt`.
///
/// `out_dir` = folder keluaran; `None` = `data/<nama-folder-asal>` relatif
/// terhadap direktori kerja saat ini. Nama arsip selalu `sarust.obb`.
/// `progres` dipanggil antar langkah dan per berkas.
pub fn build_folder(
    input: &Path,
    out_dir: Option<&Path>,
    progres: &mut dyn FnMut(Progres),
) -> Result<HasilBuild, String> {
    if !input.is_dir() {
        return Err(format!("bukan folder: {}", input.display()));
    }
    let nama_folder = input
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "aset".to_string());

    progres(Progres {
        done: 0,
        total: 0,
        fase: "memindai".into(),
        pesan: input.display().to_string(),
    });

    let mut files = Vec::new();
    collect_files(input, input, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err("folder input kosong (atau hanya berisi berkas yang diabaikan)".into());
    }

    // Seleksi varian GPU.
    let daftar_nama: Vec<String> = files.iter().map(|(n, _)| n.clone()).collect();
    let keputusan = seleksi(&daftar_nama);
    let total = files.len();

    // Inventory per jenis aset (ukuran mentah berkas yang DISIMPAN).
    let mut inventory: BTreeMap<String, (u64, u64)> = BTreeMap::new(); // jenis -> (jumlah, byte)
    let mut laporan: Vec<String> = Vec::new();
    let mut jumlah_simpan = 0u64;
    let mut jumlah_buang = 0u64;
    let mut jumlah_catat = 0u64;

    let mut writer = ArchiveWriter::new();
    for (i, ((nama, abs), (_, keputusan))) in files.iter().zip(&keputusan).enumerate() {
        progres(Progres {
            done: i,
            total,
            fase: "memproses".into(),
            pesan: nama.clone(),
        });
        match keputusan {
            Keputusan::Buang(alasan) => {
                jumlah_buang += 1;
                laporan.push(format!("buang    {nama}  ({alasan})"));
            }
            Keputusan::Simpan | Keputusan::SimpanCatat(_) | Keputusan::SimpanJadi(_) => {
                let (nama_arsip, catatan) = match keputusan {
                    Keputusan::SimpanJadi(jadi) => {
                        (jadi.clone(), Some("dinormalisasi dari varian rename".to_string()))
                    }
                    Keputusan::SimpanCatat(c) => {
                        jumlah_catat += 1;
                        (nama.clone(), Some(c.clone()))
                    }
                    _ => (nama.clone(), None),
                };
                // Streaming: cukup catat sumber berkas — isinya dibaca saat
                // menulis, satu per satu (hemat memori untuk data ber-GB).
                let ukuran = fs::metadata(abs).map_err(|e| format!("gagal stat {}: {e}", abs.display()))?.len();
                let kind = abs
                    .extension()
                    .map(|e| AssetKind::from_extension(&e.to_string_lossy()))
                    .unwrap_or(AssetKind::Unknown);
                let slot = inventory.entry(format!("{kind:?}")).or_insert((0, 0));
                slot.0 += 1;
                slot.1 += ukuran;
                writer.add_file(&nama_arsip, abs, kind).map_err(|e| e.to_string())?;
                jumlah_simpan += 1;
                match catatan {
                    Some(c) => laporan.push(format!("catatan  {nama} -> {nama_arsip}  ({c})")),
                    None => laporan.push(format!("simpan   {nama}")),
                }
            }
        }
    }

    // Folder keluaran + nama arsip standar: sarust.obb.
    let out_dir = out_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data").join(&nama_folder));
    fs::create_dir_all(&out_dir).map_err(|e| format!("gagal buat {}: {e}", out_dir.display()))?;
    let arsip_path = out_dir.join("sarust.obb");

    // Tulis ke berkas sementara lalu rename (atomik).
    progres(Progres {
        done: total,
        total,
        fase: "menulis".into(),
        pesan: arsip_path.display().to_string(),
    });
    let tmp_path = out_dir.join("sarust.obb.tmp");
    {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&tmp_path)
            .map_err(|e| e.to_string())?;
        writer.write(&mut file).map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp_path, &arsip_path).map_err(|e| e.to_string())?;

    // Verifikasi segera setelah menulis (streaming, tanpa memuat arsip).
    progres(Progres {
        done: total,
        total,
        fase: "memverifikasi".into(),
        pesan: String::new(),
    });
    let jumlah_entri = sarust_archive::verify_file(&arsip_path).map_err(|e| e.to_string())?;

    // Ringkasan.
    let mut total_raw: u64 = 0;
    for (_, (_, byte)) in &inventory {
        total_raw += byte;
    }
    let ukuran_arsip = fs::metadata(&arsip_path).map_err(|e| e.to_string())?.len();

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
    ringkas.push_str(&format!(
        "Verifikasi: {jumlah_entri} aset OK (magic, CRC entri, hash index & footer)\n"
    ));

    let report_path = out_dir.join("build-report.txt");
    fs::write(&report_path, &ringkas).map_err(|e| e.to_string())?;

    progres(Progres {
        done: total,
        total,
        fase: "selesai".into(),
        pesan: arsip_path.display().to_string(),
    });

    Ok(HasilBuild {
        arsip: arsip_path,
        laporan: ringkas,
        jumlah_simpan,
        jumlah_buang,
        jumlah_catat,
        total_raw,
        ukuran_arsip,
    })
}

// ---------------------------------------------------------------------------
// Uji aturan seleksi
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use sarust_archive::Archive;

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

    #[test]
    fn build_folder_end_to_end() {
        // Struktur mini di folder sementara: satu dxt+etc, satu pvr, satu biasa.
        let akar = std::env::temp_dir().join(format!("sarust-uji-build-{}", std::process::id()));
        let src = akar.join("paket.ujian");
        let _ = fs::remove_dir_all(&akar);
        fs::create_dir_all(src.join("texdb")).unwrap();
        fs::write(src.join("texdb/gta3.dxt.dat"), b"dxt").unwrap();
        fs::write(src.join("texdb/gta3.etc.dat"), b"etc").unwrap();
        fs::write(src.join("texdb/player.pvr.dat"), b"pvr").unwrap();
        fs::write(src.join("data.bin"), b"biasa").unwrap();

        let mut tahap = Vec::new();
        let hasil = build_folder(&src, Some(&akar.join("keluar")), &mut |p| tahap.push(p.fase))
            .unwrap();
        assert_eq!(hasil.jumlah_simpan, 3);
        assert_eq!(hasil.jumlah_buang, 1);
        assert!(hasil.arsip.exists());
        assert!(akar.join("keluar/build-report.txt").exists());
        assert!(tahap.iter().any(|f| f == "memverifikasi"));
        assert_eq!(tahap.last().map(String::as_str), Some("selesai"));

        let data = fs::read(&hasil.arsip).unwrap();
        let arsip = Archive::open(&data).unwrap();
        assert!(arsip.find("texdb/gta3.etc.dat").is_some());
        assert!(arsip.find("texdb/gta3.dxt.dat").is_none());
        let _ = fs::remove_dir_all(&akar);
    }
}
