//! The Data Hub mark: a pitch in a circle, green to yellow. `assets/brand` holds the drawing in cuts with the same
//! shape and heavier lines the smaller they are shown: `full` is the logo itself, `tiny` sits on the 16 px grid.
//! `cargo run -p hub-app --example brand` writes the icon files of Windows, macOS and Android from the same drawings.

const MARK: [&str; 3] = [include_str!("../assets/brand/mark-full.svg"), include_str!("../assets/brand/mark-medium.svg"), include_str!("../assets/brand/mark-small.svg")];
const ICON: [&str; 4] = [
    include_str!("../assets/brand/icon-full.svg"),
    include_str!("../assets/brand/icon-medium.svg"),
    include_str!("../assets/brand/icon-small.svg"),
    include_str!("../assets/brand/icon-tiny.svg"),
];

fn cut(px: u32) -> usize {
    match px {
        0..=16 => 3,
        17..=36 => 2,
        37..=96 => 1,
        _ => 0,
    }
}

fn raster(svg: &str, px: u32) -> image::RgbaImage {
    use resvg::{tiny_skia, usvg};
    let mut map = tiny_skia::Pixmap::new(px.max(1), px.max(1)).expect("a size above zero");
    if let Ok(tree) = usvg::Tree::from_str(svg, &usvg::Options::default()) {
        let k = px as f32 / tree.size().width();
        resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    }
    let px = map.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    image::RgbaImage::from_raw(map.width(), map.height(), px.collect()).expect("four bytes a pixel")
}

/// The mark alone on a transparent ground, for a place `px` pixels wide.
pub fn mark(px: u32) -> image::RgbaImage {
    raster(MARK[cut(px).min(2)], px)
}

/// The mark for Android's launcher layer: many pixels, but a place about 50 dp wide, so it is the heavier cut.
pub fn launcher(px: u32) -> image::RgbaImage {
    raster(MARK[1], px)
}

/// The app icon, the mark on a near-black tile, for a place `px` pixels wide.
pub fn icon(px: u32) -> image::RgbaImage {
    raster(ICON[cut(px)], px)
}

/// The window's icon: Windows shrinks one picture to the title bar and the taskbar, so it is the heavy cut.
pub fn window_icon() -> image::RgbaImage {
    raster(ICON[2], 256)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_is_drawn_and_reads() {
        for px in [16, 20, 24, 32, 48, 64, 128, 256] {
            let (m, i) = (mark(px), icon(px));
            assert_eq!((m.dimensions(), i.dimensions()), ((px, px), (px, px)));
            assert_eq!(m.get_pixel(0, 0)[3], 0, "the mark has no ground at {px}");
            // the halfway line is clearly brighter than the tile, also at 16 px
            let lit = (0..px).map(|y| i.get_pixel(px * 3 / 4, y)[1]).max().unwrap();
            assert!(lit > 150, "{px}: {lit}");
        }
    }
}
