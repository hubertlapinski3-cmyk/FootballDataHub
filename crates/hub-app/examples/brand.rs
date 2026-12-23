//! Writes the icon files from the drawings in `assets/brand`: `cargo run -p hub-app --example brand`.

use hub_app::brand;
use image::{ImageFormat, RgbaImage};
use std::{io::Cursor, path::Path};

fn png(i: &RgbaImage) -> Vec<u8> {
    let mut b = Cursor::new(vec![]);
    i.write_to(&mut b, ImageFormat::Png).unwrap();
    b.into_inner()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::write(root.join("macos/icon_1024.png"), png(&brand::icon(1024))).unwrap();

    // one drawing for every size Windows asks for
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let pics: Vec<_> = sizes.iter().map(|s| png(&brand::icon(*s))).collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len() as u32;
    for (s, p) in sizes.iter().zip(&pics) {
        // 256 is written as 0
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend(at.to_le_bytes());
        at += p.len() as u32;
    }
    ico.extend(pics.concat());
    std::fs::write(root.join("windows/icon.ico"), ico).unwrap();

    // Android masks the outer third of the 108 dp square away, so the mark stays in the middle
    let (side, m) = (432, brand::mark(296));
    let mut fg = RgbaImage::new(side, side);
    let off = i64::from((side - m.width()) / 2);
    image::imageops::overlay(&mut fg, &m, off, off);
    std::fs::write(root.join("android/res/drawable-nodpi/ic_launcher_foreground.png"), png(&fg)).unwrap();
}
