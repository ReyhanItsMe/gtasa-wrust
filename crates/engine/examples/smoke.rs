//! Smoke test engine di PC: `cargo run -p sarust-engine --example smoke`

fn main() {
    let config = sarust_engine::EngineConfig::default();
    println!("sarust engine {} — smoke OK", sarust_engine::ENGINE_VERSION);
    println!("konfigurasi default: {config:?}");
}
