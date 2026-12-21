//! Pratinjau menu hybrid: membangun arsip demo berisi database tekstur
//! sintetis, memanggil tekstur **by-name** dari arsip, lalu merender PNG.
//!
//! Jalankan: `cargo run -p sarust-engine --example menu_preview -- /tmp/menu.png`

use std::io::Cursor;
use std::path::PathBuf;

use sarust_archive::{ArchiveWriter, AssetKind};
use sarust_assets::texdb::{hash_nama, tulis_toc, Listing, ENC_ETC1, ENC_RGBA8888};
use sarust_assets::Database;

use sarust_engine::menu::{render_pratinjau, rancangan_bawaan, Latar};

fn database_demo() -> Vec<u8> {
    // Tekstur latar 64x64 RGBA8888 prosedural (gradasi diagonal + palang),
    // tekstur aksen ETC1 4x4 solid, dan satu entri alias.
    let (w, h) = (64u16, 64u16);
    let mut px = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let d = (x as u32 + y as u32) * 255 / (w as u32 + h as u32 - 2);
            let silang = if (x / 8 + y / 8) % 2 == 0 { 30 } else { 0 };
            px.extend_from_slice(&[
                (20 + d / 2 + silang) as u8,
                (30 + silang) as u8,
                (60 + d / 2 + silang) as u8,
                255,
            ]);
        }
    }

    let mut dat = Vec::new();
    let l1 = Listing {
        hash: hash_nama("menu_latar"),
        encoding: ENC_RGBA8888,
        lebar: w,
        tinggi_mask: h | 0x8000,
        ukuran_terkompres: px.len() as u32,
        indikator_rle: 0,
    };
    let off1 = 0i32;
    l1.tulis(&mut dat);
    dat.extend_from_slice(&px);

    let blok = [0xCCu8, 0x88, 0x44, 0x00, 0, 0, 0, 0]; // ETC1 solid
    let l2 = Listing {
        hash: hash_nama("menu_aksen"),
        encoding: ENC_ETC1,
        lebar: 4,
        tinggi_mask: 4 | 0x8000,
        ukuran_terkompres: 8,
        indikator_rle: 0,
    };
    let off2 = dat.len() as i32;
    l2.tulis(&mut dat);
    dat.extend_from_slice(&blok);

    let txt = format!(
        "cat=menu format=0 width={w} height={h}\n\
         \"menu_latar\" width={w} height={h}\n\
         \"menu_aksen\" width=4 height=4\n\
         \"menu_latar2\" affiliate=\"menu_latar\"\n"
    );
    let toc = tulis_toc(&[off1, off2, -1], dat.len() as u32);

    let mut w = ArchiveWriter::new();
    w.add("texdb/menu.txt", AssetKind::Texture, txt.into_bytes()).unwrap();
    w.add("texdb/menu.etc.toc", AssetKind::Texture, toc).unwrap();
    w.add("texdb/menu.etc.dat", AssetKind::Texture, dat).unwrap();
    let mut out = Cursor::new(Vec::new());
    w.write(&mut out).unwrap();
    out.into_inner()
}

fn main() {
    let tujuan: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("menu-preview.png"));

    // 1. Semua aset punya nama -> cukup dipanggil by-name dari arsip.
    let pustaka = sarust_assets::Pustaka::buka_memori(database_demo()).expect("buka arsip demo");
    let db: Database = pustaka.muat_database("texdb/menu").expect("muat database");

    // 2. Hybrid: cari kandidat tekstur UI dari nama milik user; fallback bila
    //    tidak ada.
    let kandidat = db.kandidat(&["latar", "aksen"]);
    println!("kandidat tekstur UI: {kandidat:?}");
    let latar = Latar::dari_tekstur(
        kandidat
            .iter()
            .find(|n| n.contains("latar"))
            .and_then(|n| db.muat_tekstur(n).ok()),
    );
    match &latar {
        Latar::Tekstur(t) => println!(
            "latar hybrid: '{}' {}x{} dari arsip (by-name)",
            t.nama, t.lebar, t.tinggi
        ),
        Latar::Desain => println!("latar hybrid: fallback desain sendiri"),
    }

    // 3. Render pratinjau menu.
    let px = render_pratinjau(&rancangan_bawaan(), &latar, 960, 540);
    let file = std::fs::File::create(&tujuan).expect("buat PNG");
    let mut enc = png::Encoder::new(file, 960, 540);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().expect("header PNG");
    writer.write_image_data(&px).expect("tulis PNG");
    println!("pratinjau tersimpan: {}", tujuan.display());
}
