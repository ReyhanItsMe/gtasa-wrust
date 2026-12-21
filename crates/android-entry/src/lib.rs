//! Entrypoint native untuk APK sarust (cdylib `libsarust.so`).
//!
//! Fungsi JNI dipakai layar setup (Kotlin): versi engine + menu kompiler aset
//! (panggil `sarust_packer::build_folder` dengan laporan progres).
//! M2+: `android-activity` untuk loop game penuh.

use std::path::Path;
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

    let hasil = sarust_packer::build_folder(Path::new(&src), Some(Path::new(&dst)), &mut |p| {
        setel_progres(p.done, p.total, &p.fase, &p.pesan);
    });

    let (kode, ringkas) = match hasil {
        Ok(h) => {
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
        Err(e) => (1, format!("Gagal: {e}")),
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
