//! Entrypoint native untuk APK sarust.
//!
//! Status M0: cdylib minimal yang memverifikasi rantai build
//! `cargo-ndk` -> `jniLibs/` -> Gradle -> APK. Fungsi JNI yang sudah dibuka
//! dipakai layar setup (Kotlin) untuk menampilkan versi engine native.
//! M2+: `android-activity` untuk loop game penuh.

use std::os::raw::c_void;

/// Versi engine ter-encode: `mayor * 10000 + minor * 100 + patch` (0.1.0 -> 100).
pub const ENGINE_VERSION_U32: u32 = 100;

/// Versi ABI native antara Kotlin dan lib `libsarust.so`.
pub const NATIVE_ABI_VERSION: u32 = 1;

/// `Java_id_sarust_app_MainActivity_nativeEngineVersion`
///
/// Dipanggil layar setup untuk menampilkan versi engine. Parameter JNIEnv dan
/// objek instance diabaikan (pointer opaque).
#[no_mangle]
pub unsafe extern "system" fn Java_id_sarust_app_MainActivity_nativeEngineVersion(
    _env: *mut c_void,
    _this: *mut c_void,
) -> i32 {
    ENGINE_VERSION_U32 as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versi_u32_konsisten() {
        // 0.1.0 -> 100
        assert_eq!(ENGINE_VERSION_U32, 100);
    }
}
