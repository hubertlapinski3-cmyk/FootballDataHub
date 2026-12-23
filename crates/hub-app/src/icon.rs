//! The app's icons: Phosphor (phosphoricons.com, MIT, licence beside the fonts), cut down to the ones used here.
//! Two weights only: bold outline at rest, fill when chosen or for a solid control such as play.
//! To add one, take its code point from the Phosphor stylesheet and add it to both cut-down fonts.

use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Pos2};

pub const HOUSE: &str = "\u{e2c2}";
pub const SOCCER_BALL: &str = "\u{e716}";
pub const SHIELD_STAR: &str = "\u{ec34}";
pub const BINOCULARS: &str = "\u{ea64}";
pub const T_SHIRT: &str = "\u{e670}";
pub const RANKING: &str = "\u{ed62}";
pub const SCALES: &str = "\u{e750}";
pub const STRATEGY: &str = "\u{ea3a}";
pub const GEAR_SIX: &str = "\u{e272}";
pub const SQUARES_FOUR: &str = "\u{e464}";
pub const EXPORT: &str = "\u{eaf0}";
pub const INFO: &str = "\u{e2ce}";
pub const ARROW_LEFT: &str = "\u{e058}";
pub const ARROW_RIGHT: &str = "\u{e06c}";
pub const CARET_UP: &str = "\u{e13c}";
pub const CARET_DOWN: &str = "\u{e136}";
pub const CARET_RIGHT: &str = "\u{e13a}";
pub const PLAY: &str = "\u{e3d0}";
pub const PAUSE: &str = "\u{e39e}";
pub const FILE_TEXT: &str = "\u{e23a}";
pub const X: &str = "\u{e4f6}";
pub const DOWNLOAD_SIMPLE: &str = "\u{e20c}";
pub const FOLDER_OPEN: &str = "\u{e256}";
pub const TRASH: &str = "\u{e4a6}";
pub const MAGNIFYING_GLASS: &str = "\u{e30c}";
pub const SMILEY: &str = "\u{e436}";
pub const DICE: &str = "\u{e1ee}";
pub const COPY: &str = "\u{e1ca}";
pub const PLUS: &str = "\u{e3d4}";

/// Family names of the two weights.
pub const BOLD: &str = "icon_bold";
pub const FILL: &str = "icon_fill";

/// Draws one icon centred on `c` in a `size` box.
pub fn paint(p: &egui::Painter, c: Pos2, icon: &str, size: f32, filled: bool, col: Color32) {
    p.text(c, Align2::CENTER_CENTER, icon, FontId::new(size, FontFamily::Name(if filled { FILL } else { BOLD }.into())), col);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon has a glyph in both weights: a missing one would draw an empty box.
    #[test]
    fn every_icon_is_in_both_fonts() {
        let ctx = egui::Context::default();
        crate::style::install_fonts(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for fam in [BOLD, FILL] {
                let id = FontId::new(20.0, FontFamily::Name(fam.into()));
                for i in [HOUSE, SOCCER_BALL, SHIELD_STAR, BINOCULARS, T_SHIRT, RANKING, SCALES, STRATEGY, GEAR_SIX, SQUARES_FOUR, EXPORT, INFO, ARROW_LEFT, ARROW_RIGHT, CARET_UP, CARET_DOWN, CARET_RIGHT, PLAY, PAUSE, FILE_TEXT, X, DOWNLOAD_SIMPLE, FOLDER_OPEN, TRASH, MAGNIFYING_GLASS, SMILEY, DICE, COPY, PLUS] {
                    assert!(ui.fonts_mut(|f| f.has_glyphs(&id, i)), "{fam} lacks {i:?}");
                }
            }
        });
        out.textures_delta.clear();
    }
}
