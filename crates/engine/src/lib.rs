//! Engine sarust: render, fisika, audio, streaming, skrip, dan menu.
//!
//! Status M0: kerangka modul dan konfigurasi dasar. Strategi pengembangan:
//! uji engine di PC (winit + wgpu) lebih dulu, baru port ke Android lewat
//! `sarust-android-entry`. Dependensi berat (wgpu, rapier, kira) menyusul
//! sesuai milestone.

pub mod audio {
    //! Audio 3D, efek, dan musik. TODO(M4): kira/rodio.
}

pub mod input {
    //! Input sentuh, tombol virtual, dan gamepad. TODO(M3).
}

pub mod physics {
    //! Fisika dan tabrakan dari data COL + handling kendaraan. TODO(M4): rapier3d.
}

pub mod render {
    //! Render wgpu (Vulkan, fallback OpenGL ES); skinning di GPU.
    //! TODO(M2): pipeline dasar, cache shader untuk hindari stutter.
}

pub mod save {
    //! Save/load dengan format sendiri (berversi dengan migrasi). TODO(M4).
}

pub mod script {
    //! Interpreter skrip bertahap (opcode dasar dahulu). TODO(M7).
}

pub mod streaming {
    //! Streaming aset per zona peta: dekompresi di thread pool, cache LRU.
    //! TODO(M1-M5) — bekerja di atas crate `sarust-archive`.
}

/// Versi engine (semver). Terpisah dari versi format arsip dan plugin API.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Tingkat kualitas render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

/// Konfigurasi engine yang bisa diubah lewat `data/config.toml`
/// (menu dan tampilan juga diskin dari file, tanpa ubah kode).
#[derive(Debug, Clone, PartialEq)]
pub struct EngineConfig {
    /// Skala render dinamis (0,75x–1,0x) sesuai beban.
    pub render_scale: f32,
    /// Level kualitas.
    pub quality: Quality,
    /// Anggaran cache aset (MB).
    pub cache_budget_mb: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            render_scale: 1.0,
            quality: Quality::Medium,
            cache_budget_mb: 512,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn konfigurasi_default_wajar() {
        let c = EngineConfig::default();
        assert!((0.75..=1.0).contains(&c.render_scale));
        assert!(c.cache_budget_mb > 0);
    }
}

/// Menu game (komposisi independen, sumber tampilan hybrid).
pub mod menu;
