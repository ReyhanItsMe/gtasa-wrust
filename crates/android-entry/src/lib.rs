//! Entrypoint native untuk APK sarust (cdylib `libsarust.so`).
//!
//! Fungsi JNI dipakai layar setup (Kotlin): versi engine + menu kompiler aset
//! (panggil `sarust_packer::build_folder` dengan laporan progres).
//! M2+: `android-activity` untuk loop game penuh.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use jni::objects::{JClass, JString};
use jni::sys::jint;
use jni::JNIEnv;

/// Versi engine ter-encode: `mayor * 10000 + minor * 100 + patch` (0.1.0 -> 100).
pub const ENGINE_VERSION_U32: u32 = 100;

/// Versi ABI native antara Kotlin dan lib `libsarust.so`.
pub const NATIVE_ABI_VERSION: u32 = 2;

// Progres build yang bisa dipoll dari UI thread Kotlin.
static BERJALAN: AtomicBool = AtomicBool::new(false);
static DONE: AtomicUsize = AtomicUsize::new(0);
static TOTAL: AtomicUsize = AtomicUsize::new(0);
static FASE: Mutex<String> = Mutex::new(String::new());
static PESAN: Mutex<String> = Mutex::new(String::new());
static RINGKASAN: Mutex<String> = Mutex::new(String::new());

// Folder log crash (diisi dari Kotlin via `nativeInit`): <sarust>/logs.
static LOG_DIR: Mutex<String> = Mutex::new(String::new());
static HOOK_TERPASANG: AtomicBool = AtomicBool::new(false);

/// Tulis catatan panic native ke `<log_dir>/panic-<epoch_ms>.txt`.
fn tulis_log_panic(pesan: &str) {
    let dir = LOG_DIR.lock().map(|d| d.clone()).unwrap_or_default();
    if dir.is_empty() {
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let _ = std::fs::write(
        Path::new(&dir).join(format!("panic-{ms}.txt")),
        format!("panic native sarust\nwaktu: {ms} ms sejak epoch\n\n{pesan}\n"),
    );
}

/// `Java_id_sarust_app_MainActivity_nativeInit` — siapkan folder log crash dan
/// pasang panic hook native (sekali panggil).
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeInit(
    mut env: JNIEnv,
    _this: JClass,
    log_dir: JString,
) {
    if let Ok(s) = env.get_string(&log_dir) {
        if let Ok(mut d) = LOG_DIR.lock() {
            *d = s.into();
        }
    }
    if HOOK_TERPASANG
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        std::panic::set_hook(Box::new(|info| {
            tulis_log_panic(&format!("{info}"));
        }));
    }
}

fn setel_progres(done: usize, total: usize, fase: &str, pesan: &str) {
    DONE.store(done, Ordering::Relaxed);
    TOTAL.store(total, Ordering::Relaxed);
    if let Ok(mut f) = FASE.lock() {
        *f = fase.to_string();
    }
    if let Ok(mut p) = PESAN.lock() {
        *p = pesan.to_string();
    }
}

/// `Java_id_sarust_app_MainActivity_nativeEngineVersion` — versi engine.
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeEngineVersion(
    _env: JNIEnv,
    _this: JClass,
) -> i32 {
    ENGINE_VERSION_U32 as i32
}

/// `Java_id_sarust_app_MainActivity_nativeBuild` — jalankan kompiler aset.
///
/// Kembalikan `0` bila berhasil, `1` bila gagal (lihat `nativeBuildSummary`),
/// `2` bila build lain masih berjalan, `3` bila argumen tidak sah.
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeBuild(
    mut env: JNIEnv,
    _this: JClass,
    src: JString,
    dst: JString,
) -> jint {
    let src: String = match env.get_string(&src) {
        Ok(s) => s.into(),
        Err(_) => return 3,
    };
    let dst: String = match env.get_string(&dst) {
        Ok(s) => s.into(),
        Err(_) => return 3,
    };
    if src.trim().is_empty() || dst.trim().is_empty() {
        return 3;
    }

    if BERJALAN.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return 2;
    }
    setel_progres(0, 0, "memindai", "");

    // dst bisa berupa FOLDER (hasil: <dst>/sarust.obb) atau path file .obb
    // penuh (mis. .../main.<versi>.id.sarust.app.obb) — nama arsip mengikuti
    // nama file tujuan pada kasus kedua.
    let tujuan = Path::new(&dst);
    let (folder, nama_obb): (PathBuf, Option<String>) =
        if tujuan.extension().map(|e| e == "obb").unwrap_or(false) {
            let folder = tujuan.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let nama = tujuan.file_name().map(|n| n.to_string_lossy().into_owned());
            (folder, nama)
        } else {
            (tujuan.to_path_buf(), None)
        };

    // Panic native tidak boleh membawa proses mati diam-diam: tangkap, tulis
    // ke sarust/logs/, lalu laporkan ke UI.
    let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sarust_packer::build_folder(Path::new(&src), Some(&folder), &mut |p| {
            setel_progres(p.done, p.total, &p.fase, &p.pesan);
        })
    }));

    let (kode, ringkas) = match hasil {
        Ok(Ok(mut h)) => {
            if let Some(nama) = &nama_obb {
                let baru = folder.join(nama);
                match std::fs::rename(&h.arsip, &baru) {
                    Ok(()) => h.arsip = baru,
                    Err(e) => {
                        tulis_log_panic(&format!("gagal rename hasil ke {}: {e}", baru.display()))
                    }
                }
            }
            let ringkas = format!(
                "{}\n{} dikemas, {} dibuang, {} perlu konversi. Arsip: {}",
                h.laporan
                    .lines()
                    .rev()
                    .find(|l| l.starts_with("Rangkuman"))
                    .unwrap_or("Selesai."),
                h.jumlah_simpan,
                h.jumlah_buang,
                h.jumlah_catat,
                h.arsip.display()
            );
            (0, ringkas)
        }
        Ok(Err(e)) => (1, format!("Gagal: {e}")),
        Err(_) => {
            tulis_log_panic("panic saat build_folder (lihat pesan panic di atas)");
            (1, "Gagal: panic native — detail di sarust/logs/".to_string())
        }
    };
    if let Ok(mut r) = RINGKASAN.lock() {
        *r = ringkas;
    }
    BERJALAN.store(false, Ordering::SeqCst);
    kode
}

/// `Java_id_sarust_app_MainActivity_nativeBuildProgress` — progres terkini
/// dalam format `done|total|fase|pesan`.
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeBuildProgress<'a>(
    env: JNIEnv<'a>,
    _this: JClass<'a>,
) -> jni::objects::JString<'a> {
    let done = DONE.load(Ordering::Relaxed);
    let total = TOTAL.load(Ordering::Relaxed);
    let fase = FASE.lock().map(|f| f.clone()).unwrap_or_default();
    let pesan = PESAN.lock().map(|p| p.clone()).unwrap_or_default();
    let s = format!("{done}|{total}|{fase}|{pesan}");
    env.new_string(s)
        .expect("gagal membuat string JNI")
        .into()
}

/// `Java_id_sarust_app_MainActivity_nativeBuildSummary` — ringkasan hasil
/// build terakhir (sukses maupun gagal).
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeBuildSummary<'a>(
    env: JNIEnv<'a>,
    _this: JClass<'a>,
) -> jni::objects::JString<'a> {
    let s = RINGKASAN.lock().map(|r| r.clone()).unwrap_or_default();
    env.new_string(s)
        .expect("gagal membuat string JNI")
        .into()
}


/// `Java_id_sarust_app_MainActivity_nativeAsetCari` — cari nama aset di dalam
/// arsip (mis. `main.<versi>.id.sarust.app.obb`) yang mengandung `pola`
/// (tanpa membedakan huruf besar/kecil). Hasil: daftar nama dipisah baris,
/// kosong bila tidak ada/gagal.
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeAsetCari<'a>(
    mut env: JNIEnv<'a>,
    _this: JClass,
    obb: JString<'a>,
    pola: JString<'a>,
) -> JString<'a> {
    let obb: String = match env.get_string(&obb) {
        Ok(s) => s.into(),
        Err(_) => return env.new_string("").unwrap(),
    };
    let pola: String = match env.get_string(&pola) {
        Ok(s) => s.into(),
        Err(_) => return env.new_string("").unwrap(),
    };
    let hasil = cari_aset(&obb, &pola).unwrap_or_default();
    env.new_string(hasil).unwrap()
}

/// `Java_id_sarust_app_MainActivity_nativeAsetEkstrak` — keluarkan satu aset
/// (berdasarkan nama/path) dari arsip ke berkas tujuan. 0 = berhasil,
/// 1 = gagal, 3 = argumen tidak sah.
#[no_mangle]
pub extern "system" fn Java_id_sarust_app_MainActivity_nativeAsetEkstrak(
    mut env: JNIEnv,
    _this: JClass,
    obb: JString,
    nama: JString,
    keluar: JString,
) -> jint {
    let obb: String = match env.get_string(&obb) {
        Ok(s) => s.into(),
        Err(_) => return 3,
    };
    let nama: String = match env.get_string(&nama) {
        Ok(s) => s.into(),
        Err(_) => return 3,
    };
    let keluar: String = match env.get_string(&keluar) {
        Ok(s) => s.into(),
        Err(_) => return 3,
    };
    if obb.trim().is_empty() || nama.trim().is_empty() || keluar.trim().is_empty() {
        return 3;
    }
    match ekstrak_aset(&obb, &nama, &keluar) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// Logika daftar aset (diuji terpisah dari JNI).
fn cari_aset(obb: &str, pola: &str) -> Result<String, String> {
    let f = std::fs::File::open(obb).map_err(|e| e.to_string())?;
    let mmap = unsafe { memmap2::Mmap::map(&f) }.map_err(|e| e.to_string())?;
    let arsip = sarust_archive::Archive::open(&mmap).map_err(|e| e.to_string())?;
    let p = pola.to_lowercase();
    Ok(arsip
        .names()
        .iter()
        .filter(|n| n.to_lowercase().contains(&p))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Logika ekstrak aset (diuji terpisah dari JNI).
fn ekstrak_aset(obb: &str, nama: &str, keluar: &str) -> Result<(), String> {
    let f = std::fs::File::open(obb).map_err(|e| e.to_string())?;
    let mmap = unsafe { memmap2::Mmap::map(&f) }.map_err(|e| e.to_string())?;
    let arsip = sarust_archive::Archive::open(&mmap).map_err(|e| e.to_string())?;
    let data = arsip.read_path(&mmap, nama).map_err(|e| e.to_string())?;
    std::fs::write(keluar, data.as_ref()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versi_u32_konsisten() {
        // 0.1.0 -> 100
        assert_eq!(ENGINE_VERSION_U32, 100);
    }

    #[test]
    fn progres_bisa_disetel() {
        setel_progres(3, 9, "memproses", "a.dat");
        assert_eq!(DONE.load(Ordering::Relaxed), 3);
        assert_eq!(TOTAL.load(Ordering::Relaxed), 9);
        assert_eq!(*FASE.lock().unwrap(), "memproses");
    }
}
