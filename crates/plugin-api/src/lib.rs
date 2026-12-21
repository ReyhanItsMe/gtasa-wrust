//! Kontrak plugin sarust: trait [`Plugin`], event siklus game, dan aturan
//! versi ABI. Plugin adalah modul `cdylib` Rust yang dibangun melawan crate
//! ini. Spesifikasi lengkap: `docs/plugin-api.md`.
//!
//! Status M0: kerangka. ABI ekspor final (deskriptor `#[repr(C)]`) disahkan
//! sebelum milestone plugin.

/// Versi ABI plugin API saat ini.
///
/// Versi ini terpisah dari semver engine dan versi format arsip. Engine dan
/// plugin harus punya nilai sama; selisih apa pun membuat engine menolak
/// plugin dengan pesan jelas ([`LoadError::VersionMismatch`]).
pub const API_VERSION: u32 = 1;

/// Nama simbol ekspor wajib pertama pada setiap plugin:
/// `extern "C" fn sarust_plugin_api_version() -> u32` yang mengembalikan
/// [`API_VERSION`] saat plugin dibangun.
pub const EXPORT_API_VERSION: &[u8] = b"sarust_plugin_api_version\0";

/// Nama simbol ekspor wajib kedua: pembuat instance plugin.
/// Bentuk persisnya (deskriptor `#[repr(C)]` + vtable) menyusul di M7;
/// jangan mengandalkannya sebelum `docs/plugin-api.md` menandainya stabil.
pub const EXPORT_CREATE: &[u8] = b"sarust_plugin_create\0";

/// Event siklus game yang bisa di-hook plugin.
#[derive(Debug, Clone, PartialEq)]
pub enum GameEvent<'a> {
    /// Dipanggil tiap tick logika dengan delta-time detik.
    Tick { dt: f32 },
    /// Dunia selesai dimuat dan siap dimainkan.
    WorldLoaded,
    /// Engine akan menambah item menu; plugin boleh menyisipkan itemnya.
    MenuExtend { menu: &'a str },
    /// Engine meminta aset lewat path virtual (nama sama dengan data asli).
    AssetRequested { path: &'a str },
}

/// Kontrak plugin. Implementasi harus ringan di `on_event` — dipanggil dari
/// loop game; jangan memblokir thread.
pub trait Plugin {
    /// Nama plugin untuk tampilan di UI dan log.
    fn name(&self) -> &str;

    /// Versi ABI yang diklaim plugin. Default: [`API_VERSION`] saat crate ini
    /// dikompilasi ke dalam plugin.
    fn api_version(&self) -> u32 {
        API_VERSION
    }

    /// Tangani event dari engine.
    fn on_event(&mut self, event: &GameEvent<'_>);
}

/// Alasan plugin ditolak saat dimuat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Versi ABI plugin berbeda dengan engine.
    VersionMismatch { plugin: u32, engine: u32 },
    /// Hash berkas tidak cocok dengan manifest.
    HashMismatch,
    /// Simbol ekspor wajib tidak ada.
    MissingSymbol { name: &'static str },
    /// `dlopen` gagal (arsitektur salah, berkas rusak, dll.).
    DlopenFailed,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::VersionMismatch { plugin, engine } => write!(
                f,
                "versi plugin API tidak cocok: plugin={plugin}, engine={engine} — bangun ulang plugin terhadap versi yang sama"
            ),
            LoadError::HashMismatch => write!(f, "hash plugin tidak cocok dengan manifest"),
            LoadError::MissingSymbol { name } => write!(f, "simbol ekspor `{name}` tidak ditemukan"),
            LoadError::DlopenFailed => write!(f, "gagal memuat berkas plugin (.so)"),
        }
    }
}

impl std::error::Error for LoadError {}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dummy;

    impl Plugin for Dummy {
        fn name(&self) -> &str {
            "dummy"
        }
        fn on_event(&mut self, _event: &GameEvent<'_>) {}
    }

    #[test]
    fn versi_default_cocok() {
        assert_eq!(Dummy.api_version(), API_VERSION);
    }

    #[test]
    fn galat_versi_tampil_baik() {
        let e = LoadError::VersionMismatch { plugin: 1, engine: 2 };
        assert!(e.to_string().contains("tidak cocok"));
    }
}
