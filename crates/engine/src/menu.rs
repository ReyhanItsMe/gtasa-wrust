//! Menu game — komposisi **desain sendiri** (implementasi independen) dengan
//! sumber tampilan **hybrid**: bila data user memuat tekstur menu, tekstur itu
//! dipanggil by-name dan dipakai sebagai latar/aksen; bila tidak, fallback ke
//! desain bawaan.
//!
//! Modul ini merender pratinjau layout secara CPU murni (PNG) sebagai spesifikasi
//! visual + bahan uji; penayangan on-device via wgpu menyusul di milestone
//! render. Tidak ada aset pihak ketiga yang disertakan — semua piksel dibuat
//! saat runtime dari data milik user atau prosedural.

use sarust_assets::Tekstur;

/// Rancangan menu (komposisi independen).
#[derive(Clone, Debug)]
pub struct RancanganMenu {
    pub judul: String,
    pub sub: String,
    pub tombol: Vec<String>,
}

pub fn rancangan_bawaan() -> RancanganMenu {
    RancanganMenu {
        judul: "SARUST".into(),
        sub: "ENGINE INDEPENDEN".into(),
        tombol: ["MULAI PERMAINAN", "MUAT SIMPANAN", "PENGATURAN", "KELUAR"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    }
}

/// Sumber tampilan hybrid.
#[derive(Clone, Debug)]
pub enum Latar {
    /// Desain bawaan (prosedural).
    Desain,
    /// Tekstur dari data user (dipanggil by-name dari arsip).
    Tekstur(Tekstur),
}

impl Latar {
    pub fn dari_tekstur(t: Option<Tekstur>) -> Latar {
        match t {
            Some(t) => Latar::Tekstur(t),
            None => Latar::Desain,
        }
    }
}

// ------------------------------------------------------------- kanvas CPU --

pub struct Kanvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>, // RGBA
}

impl Kanvas {
    pub fn baru(w: u32, h: u32) -> Kanvas {
        Kanvas {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
        }
    }

    pub fn set(&mut self, x: i64, y: i64, rgba: [u8; 4]) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            let i = ((y as u32 * self.w + x as u32) * 4) as usize;
            self.px[i..i + 4].copy_from_slice(&rgba);
        }
    }

    pub fn isi_persegi(&mut self, x: i64, y: i64, w: u32, h: u32, rgba: [u8; 4]) {
        for dy in 0..h as i64 {
            for dx in 0..w as i64 {
                self.set(x + dx, y + dy, rgba);
            }
        }
    }

    pub fn bingkai(&mut self, x: i64, y: i64, w: u32, h: u32, rgba: [u8; 4]) {
        for dx in 0..w as i64 {
            self.set(x + dx, y, rgba);
            self.set(x + dx, y + h as i64 - 1, rgba);
        }
        for dy in 0..h as i64 {
            self.set(x, y + dy, rgba);
            self.set(x + w as i64 - 1, y + dy, rgba);
        }
    }
}

// ------------------------------------------------------------ huruf 5x7 --
// Glif bitmap buatan sendiri (5x7), bit 4 = kiri.

const KOSONG: [u8; 7] = [0; 7];

fn glif(c: char) -> [u8; 7] {
    #[rustfmt::skip]
    let g: [u8; 7] = match c {
        'A' | 'a' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' | 'b' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' | 'c' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' | 'd' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' | 'e' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' | 'f' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' | 'g' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' | 'h' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' | 'i' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' | 'j' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' | 'k' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' | 'l' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' | 'm' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' | 'n' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' | 'o' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' | 'p' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' | 'q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' | 'r' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' | 's' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' | 't' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' | 'u' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' | 'v' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' | 'w' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' | 'x' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' | 'y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' | 'z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        '/' => [0b00001, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b10000],
        _ => KOSONG,
    };
    g
}

fn lebar_teks(s: &str, skala: i64) -> i64 {
    s.chars().count() as i64 * 6 * skala
}

pub fn teks(k: &mut Kanvas, x: i64, y: i64, skala: i64, rgba: [u8; 4], s: &str) {
    let mut cx = x;
    for c in s.chars() {
        let g = glif(c);
        for (baris, &mask) in g.iter().enumerate() {
            for bit in 0..5 {
                if mask & (1 << (4 - bit)) != 0 {
                    for dy in 0..skala {
                        for dx in 0..skala {
                            k.set(
                                cx + bit as i64 * skala + dx,
                                y + baris as i64 * skala + dy,
                                rgba,
                            );
                        }
                    }
                }
            }
        }
        cx += 6 * skala;
    }
}

// ------------------------------------------------------------- render menu --

/// Merender pratinjau menu (RGBA baris-demi-baris).
pub fn render_pratinjau(r: &RancanganMenu, latar: &Latar, w: u32, h: u32) -> Vec<u8> {
    let mut k = Kanvas::baru(w, h);
    let (wi, hi) = (w as i64, h as i64);

    // Latar: gradasi prosedural, diganti/di-overlay tekstur user bila ada.
    for y in 0..hi {
        let t = y as f32 / hi as f32;
        let dasar = [
            (10.0 + 26.0 * (1.0 - t)) as u8,
            (12.0 + 20.0 * (1.0 - t)) as u8,
            (22.0 + 38.0 * (1.0 - t)) as u8,
            255,
        ];
        for x in 0..wi {
            k.set(x, y, dasar);
        }
    }

    let mut aksen: [u8; 4] = [232, 140, 20, 255];
    if let Latar::Tekstur(t) = latar {
        // Skala nearest-neighbor "cover", lalu overlay gelap agar teks terbaca.
        for y in 0..hi {
            for x in 0..wi {
                let sx = (x as u64 * t.lebar as u64 / wi as u64) as usize;
                let sy = (y as u64 * t.tinggi as u64 / hi as u64) as usize;
                let i = (sy * t.lebar as usize + sx) * 4;
                if i + 3 < t.rgba.len() {
                    let p = &t.rgba[i..i + 4];
                    k.set(
                        x,
                        y,
                        [
                            p[0] / 3 + 10,
                            p[1] / 3 + 12,
                            p[2] / 3 + 22,
                            255,
                        ],
                    );
                }
            }
        }
        // Aksen diambil dari warna rata-rata tekstur user.
        let (mut r_, mut g_, mut b_, mut n) = (0u64, 0u64, 0u64, 0u64);
        for p in t.rgba.chunks_exact(4) {
            r_ += p[0] as u64;
            g_ += p[1] as u64;
            b_ += p[2] as u64;
            n += 1;
        }
        if n > 0 {
            aksen = [(r_ / n) as u8, (g_ / n) as u8, (b_ / n) as u8, 255];
        }
    }

    // Pita judul.
    k.isi_persegi(0, 0, w, 112, [8, 10, 18, 210]);
    k.isi_persegi(0, 112, w, 3, aksen);
    let jt = r.judul.to_uppercase();
    let js = ((wi / 12) / (jt.chars().count().max(1) as i64)).clamp(4, 9);
    teks(
        &mut k,
        (wi - lebar_teks(&jt, js)) / 2,
        22,
        js,
        [240, 240, 245, 255],
        &jt,
    );
    let st = r.sub.to_uppercase();
    teks(
        &mut k,
        (wi - lebar_teks(&st, 2)) / 2,
        22 + js * 7 + 6,
        2,
        aksen,
        &st,
    );

    // Tombol.
    let lebar_tombol = (wi * 46 / 100).max(280).min(wi - 40);
    let tinggi_tombol = 54i64;
    let jarak = 18i64;
    let jumlah = r.tombol.len().max(1) as i64;
    let total = jumlah * tinggi_tombol + (jumlah - 1) * jarak;
    let mut y = (hi - total) * 52 / 100;
    for label in &r.tombol {
        let x = (wi - lebar_tombol) / 2;
        k.isi_persegi(x, y, lebar_tombol as u32, tinggi_tombol as u32, [16, 20, 30, 225]);
        k.bingkai(x, y, lebar_tombol as u32, tinggi_tombol as u32, aksen);
        let lt = label.to_uppercase();
        teks(
            &mut k,
            (wi - lebar_teks(&lt, 3)) / 2,
            y + (tinggi_tombol - 21) / 2,
            3,
            [235, 235, 240, 255],
            &lt,
        );
        y += tinggi_tombol + jarak;
    }

    // Kaki: penanda pratinjau.
    let ft = "PRATINJAU MENU HYBRID";
    teks(
        &mut k,
        (wi - lebar_teks(ft, 2)) / 2,
        hi - 26,
        2,
        [120, 125, 140, 255],
        ft,
    );

    k.px
}

// -------------------------------------------------------------------- uji --

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_kanvas_dan_teks() {
        let mut k = Kanvas::baru(40, 20);
        k.isi_persegi(5, 5, 10, 5, [255, 0, 0, 255]);
        assert_eq!(&k.px[((5 * 40 + 5) * 4) as usize..][..4], &[255, 0, 0, 255]);
        teks(&mut k, 0, 0, 1, [255; 4], "A");
        assert!(k.px.iter().any(|&p| p == 255));
    }

    #[test]
    fn uji_render_pratinjau() {
        let r = rancangan_bawaan();
        let out = render_pratinjau(&r, &Latar::Desain, 320, 200);
        assert_eq!(out.len(), 320 * 200 * 4);
        // Ada piksel aksen di pita judul (baris ke-112).
        let i = ((112 * 320 + 10) * 4) as usize;
        assert_eq!(out[i], 232);
    }
}
