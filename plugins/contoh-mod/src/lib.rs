//! Contoh plugin sarust.
//!
//! Bangun: `cargo build --release -p contoh-mod` ->
//! `target/release/libcontoh_mod.so`, lalu salin ke
//! `/storage/emulated/0/sarust/plugins/` di perangkat.
//!
//! Status M0: menunjukkan kaitan dengan `sarust-plugin-api`. Deskriptor
//! ekspor final (`sarust_plugin_create` + vtable) menyusul bersamaan dengan
//! stabilisasi ABI di `docs/plugin-api.md`.

use sarust_plugin_api::{GameEvent, Plugin, API_VERSION};

/// Plugin contoh: menghitung jumlah tick yang diterima.
pub struct ContohMod {
    ticks: u64,
}

impl Plugin for ContohMod {
    fn name(&self) -> &str {
        "contoh-mod"
    }

    fn on_event(&mut self, event: &GameEvent<'_>) {
        match event {
            GameEvent::Tick { .. } => self.ticks += 1,
            GameEvent::WorldLoaded => {
                // Di sinilah mod menambah item menu, mengubah perilaku, dst.
            }
            _ => {}
        }
    }
}

impl ContohMod {
    pub fn new() -> Self {
        ContohMod { ticks: 0 }
    }

    pub fn ticks(&self) -> u64 {
        self.ticks
    }
}

impl Default for ContohMod {
    fn default() -> Self {
        Self::new()
    }
}

/// Simbol ekspor wajib: versi ABI plugin API saat plugin dibangun.
/// Engine menolak plugin bila nilai ini berbeda dengan versi engine-nya.
#[no_mangle]
pub extern "C" fn sarust_plugin_api_version() -> u32 {
    API_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contoh_menghitung_tick() {
        let mut m = ContohMod::new();
        m.on_event(&GameEvent::Tick { dt: 0.016 });
        m.on_event(&GameEvent::Tick { dt: 0.016 });
        assert_eq!(m.ticks(), 2);
    }
}
