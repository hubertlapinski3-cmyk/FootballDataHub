//! App chrome (layer one) palette, typography and reusable widgets.
//! Board visuals (layer two) come pre-rendered from hub-core and are never restyled.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, RichText, Sense, Shadow, Stroke, Ui, Vec2};

// ---------------------------------------------------------------- :root (peacock palette, see DESIGN.md)
// The only place in the app crate that holds colour values. Screens use the names below.
const fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
// surfaces
pub const BG_BASE: Color32 = rgb(0x04180C); // page background
pub const BG_CARD: Color32 = rgb(0x072414); // cards, tables, panels
pub const BG_ELEVATED: Color32 = rgb(0x0A2E1C); // modals, dropdowns, tooltips
pub const BG_HOVER: Color32 = Color32::from_rgba_premultiplied(3, 24, 22, 51); // #0F7B6C at 20% alpha
pub const BG_SELECTED: Color32 = rgb(0x003D2E); // selected row, active nav item
pub const BORDER_SUBTLE: Color32 = rgb(0x1C4A33); // dividers, table lines, card outlines
// text
pub const TEXT_PRIMARY: Color32 = rgb(0xEAF5EE);
pub const TEXT_SECONDARY: Color32 = rgb(0x9DBFA9);
pub const TEXT_MUTED: Color32 = rgb(0x5E8570); // large text and labels only
// accents
pub const ACCENT_PRIMARY: Color32 = rgb(0x1C988B);
pub const ACCENT_HOVER: Color32 = rgb(0x1C9B88);
pub const ACCENT_PRESSED: Color32 = rgb(0x0F7B6C);
pub const NAV_TOP: Color32 = rgb(0x2A157A); // nav bar and page headers only
pub const NAV_BOTTOM: Color32 = rgb(0x2A1E7A);
pub const ACCENT_LIVE: Color32 = rgb(0x3E5FD9);
// series for xG / xA / shots
pub const SERIES: [Color32; 5] = [rgb(0x1C988B), rgb(0x3E5FD9), rgb(0x2A157A), rgb(0x0F7B6C), rgb(0x1C9B88)];
// rating scale and results
pub const RATING_LOW: Color32 = rgb(0xD64545);
pub const RATING_MID: Color32 = rgb(0xE0A83C);
pub const RATING_HIGH: Color32 = rgb(0x3DBE6B);
pub const WIN: Color32 = RATING_HIGH;
pub const DRAW: Color32 = TEXT_SECONDARY;
pub const LOSS: Color32 = RATING_LOW;
// Print theme (light chrome) kept as a separate token set
pub const PRINT_SURFACE: Color32 = rgb(0xF5F3EE);
pub const PRINT_CARD: Color32 = rgb(0xE9EFEA);
pub const PRINT_CARD_HI: Color32 = rgb(0xDCE7DF);
pub const PRINT_MUTED: Color32 = rgb(0x4F5F56);
pub const PRINT_LINE: Color32 = rgb(0xC9D6CD);
pub const ERROR_PRINT: Color32 = rgb(0xB3261E);

pub const SCRIM: Color32 = Color32::from_rgba_premultiplied(3, 20, 10, 240);
pub const ON_ACCENT: Color32 = BG_BASE; // dark text on teal, never white
pub const NO_TINT: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 255); // image multiply identity, not a UI colour
pub const BUTTON_RADIUS: u8 = 6;

/// A token at a given alpha (0-255).
pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Red-amber-green for a 0-100 percentile or a 1-20 rating scaled to percent.
pub fn rating_col(pct: f64) -> Color32 {
    if pct >= 70.0 {
        RATING_HIGH
    } else if pct >= 40.0 {
        RATING_MID
    } else {
        RATING_LOW
    }
}

/// Zebra row: odd rows sit on the card colour over the base page.
pub fn zebra(ui: &Ui, r: egui::Rect, i: usize) {
    if i % 2 == 1 {
        ui.painter().rect_filled(r, 0.0, BG_CARD);
    }
}

/// Win / draw / loss badge: letter in the result colour on a 15% tint of it.
pub fn result_badge(ui: &mut Ui, goals_for: u32, goals_against: u32) {
    let (letter, c) = match goals_for.cmp(&goals_against) {
        std::cmp::Ordering::Greater => ("W", WIN),
        std::cmp::Ordering::Equal => ("D", DRAW),
        std::cmp::Ordering::Less => ("L", LOSS),
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), alpha(c, 38));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, letter, semi(12.0), c);
}

/// 180deg gradient NAV_TOP -> NAV_BOTTOM. Navigation bars and page headers only.
pub fn nav_gradient(ui: &Ui, rect: egui::Rect) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(rect.left_top(), NAV_TOP);
    m.colored_vertex(rect.right_top(), NAV_TOP);
    m.colored_vertex(rect.right_bottom(), NAV_BOTTOM);
    m.colored_vertex(rect.left_bottom(), NAV_BOTTOM);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(m));
}

static FORCE_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_force_dark(v: bool) {
    FORCE_DARK.store(v, std::sync::atomic::Ordering::Relaxed);
}
/// True when the user's theme forces dark chrome on screens that are light by default.
pub fn lt() -> bool {
    FORCE_DARK.load(std::sync::atomic::Ordering::Relaxed)
}
/// Primary text colour for the default-light screens.
pub fn fg() -> Color32 {
    if lt() { TEXT_PRIMARY } else { BG_BASE }
}
/// Secondary text colour for the default-light screens.
pub fn sub() -> Color32 {
    if lt() { TEXT_SECONDARY } else { PRINT_MUTED }
}

pub const CONDENSED: &str = "condensed";

pub fn hex(s: &str) -> Color32 {
    let s = s.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128);
    Color32::from_rgb(p(0), p(2), p(4))
}

pub fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// Text colour for a fill: never white on teal/light fills.
pub fn on(c: Color32) -> Color32 {
    if luminance(c) > 0.35 { BG_BASE } else { TEXT_PRIMARY }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, data: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(FontData::from_static(data)));
    };
    for (data, name) in matchhub::fonts::FONTS {
        add(&mut fonts, name, data);
    }
    // app type: Schibsted Grotesk static instances with tabular figures frozen into the digits
    add(&mut fonts, "Schibsted Regular", include_bytes!("../assets/fonts/SchibstedGrotesk-Regular.ttf"));
    add(&mut fonts, "Schibsted Medium", include_bytes!("../assets/fonts/SchibstedGrotesk-Medium.ttf"));
    add(&mut fonts, "Schibsted SemiBold", include_bytes!("../assets/fonts/SchibstedGrotesk-SemiBold.ttf"));
    let fb: Vec<String> = ["egui-icons", "NotoEmoji-Regular", "emoji-icon-font"].iter().filter(|k| fonts.font_data.contains_key(**k)).map(|s| s.to_string()).collect();
    let fam = |v: &[&str]| v.iter().map(|s| s.to_string()).chain(fb.clone()).collect::<Vec<String>>();
    fonts.families.insert(FontFamily::Name(CONDENSED.into()), fam(&["Schibsted SemiBold", "Inter SemiBold"]));
    fonts.families.insert(FontFamily::Name("bold".into()), fam(&["Schibsted SemiBold", "Inter SemiBold"]));
    fonts.families.insert(FontFamily::Name("semibold".into()), fam(&["Schibsted Medium", "Inter Medium"]));
    // boards keep the faces their layouts were measured with (Inter / Barlow Condensed)
    fonts.families.insert(FontFamily::Name("b_head".into()), fam(&["Barlow Condensed Bold", "Inter Bold"]));
    fonts.families.insert(FontFamily::Name("b_bold".into()), fam(&["Inter Bold", "Inter SemiBold"]));
    fonts.families.insert(FontFamily::Name("b_semi".into()), fam(&["Inter SemiBold", "Inter Bold"]));
    fonts.families.insert(FontFamily::Name("b_body".into()), fam(&["Inter Regular"]));
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "Schibsted Regular".into());
    // symbols Schibsted lacks (▲ ▼ ■) fall back to Inter before the emoji fonts
    prop.insert(1, "Inter Regular".into());
    ctx.set_fonts(fonts);
}

static TEXT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);
/// In-app text size (percent). Android's NativeActivity does not expose the system font scale,
/// so the setting lives in the app; every font helper below applies it.
pub fn set_text_scale(pct: u32) {
    TEXT_SCALE.store(pct.clamp(100, 160), std::sync::atomic::Ordering::Relaxed);
}
/// Current text size in percent.
pub fn text_scale_pct() -> u32 {
    TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed)
}
fn ts() -> f32 {
    TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.0
}

/// Shared surface tokens (dark / violet look).

/// Board type: unscaled, in the faces the board generator measured.
pub fn board_font(size: f32, hd: bool, weight: u16) -> FontId {
    let fam = if hd { "b_head" } else if weight >= 700 { "b_bold" } else if weight >= 600 { "b_semi" } else { "b_body" };
    FontId::new(size, FontFamily::Name(fam.into()))
}

pub fn head(size: f32) -> FontId {
    let size = size * ts();
    FontId::new(size, FontFamily::Name(CONDENSED.into()))
}
pub fn bold(size: f32) -> FontId {
    let size = size * ts();
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn semi(size: f32) -> FontId {
    let size = size * ts();
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn body(size: f32) -> FontId {
    let size = size * ts();
    FontId::new(size, FontFamily::Proportional)
}

/// The egui `Visuals` of one theme. This is the only place surfaces are assigned to egui (see DESIGN.md,
/// "Visuals mapping"). Both themes are always set, so a theme egui picks on its own never shows egui defaults.
pub fn visuals(dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (base, card, elevated, line, text, text2) = if dark {
        (BG_BASE, BG_CARD, BG_ELEVATED, BORDER_SUBTLE, TEXT_PRIMARY, TEXT_SECONDARY)
    } else {
        (PRINT_SURFACE, PRINT_CARD, PRINT_CARD_HI, PRINT_LINE, BG_BASE, PRINT_MUTED)
    };
    v.panel_fill = base; // CentralPanel, SidePanel, TopBottomPanel
    v.window_fill = elevated; // Window, popups, menus, dropdown lists
    v.extreme_bg_color = card; // text edits, scroll tracks, slider troughs
    v.text_edit_bg_color = Some(card);
    v.faint_bg_color = card; // striped rows
    v.code_bg_color = elevated;
    v.window_stroke = Stroke::new(1.0, line);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.override_text_color = Some(text);
    v.hyperlink_color = ACCENT_PRIMARY;
    v.warn_fg_color = RATING_MID;
    v.error_fg_color = RATING_LOW;
    v.selection.bg_fill = ACCENT_PRIMARY;
    v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = card;
    w.noninteractive.weak_bg_fill = card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, text2);
    w.inactive.bg_fill = card;
    w.inactive.weak_bg_fill = card;
    w.inactive.bg_stroke = Stroke::new(1.0, line);
    w.inactive.fg_stroke = Stroke::new(1.0, text);
    w.hovered.bg_fill = if dark { BG_HOVER } else { card };
    w.hovered.weak_bg_fill = w.hovered.bg_fill;
    w.hovered.bg_stroke = Stroke::new(1.0, ACCENT_PRIMARY);
    w.hovered.fg_stroke = Stroke::new(1.5, text);
    w.active.bg_fill = ACCENT_PRESSED;
    w.active.weak_bg_fill = ACCENT_PRESSED;
    w.active.bg_stroke = Stroke::new(1.0, ACCENT_PRESSED);
    w.active.fg_stroke = Stroke::new(2.0, text);
    w.open.bg_fill = if dark { BG_SELECTED } else { card };
    w.open.weak_bg_fill = w.open.bg_fill;
    w.open.bg_stroke = Stroke::new(1.0, line);
    for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        x.corner_radius = CornerRadius::same(BUTTON_RADIUS);
    }
    v
}

pub fn apply_visuals(ctx: &egui::Context, dark: bool) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        s.spacing.interact_size.y = 48.0; // Android minimum touch target (48dp)
        s.spacing.button_padding = Vec2::new(16.0, 10.0);
        s.spacing.item_spacing = Vec2::new(10.0, 10.0);
        s.text_styles.insert(egui::TextStyle::Body, body(15.0));
        s.text_styles.insert(egui::TextStyle::Button, semi(15.0));
        s.text_styles.insert(egui::TextStyle::Small, body(12.0));
        s.text_styles.insert(egui::TextStyle::Heading, head(28.0));
    });
}

pub fn card(dark: bool) -> Frame {
    Frame::new()
        .fill(if dark { BG_CARD } else { PRINT_CARD })
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .shadow(Shadow::NONE)
        .stroke(Stroke::new(1.0, if dark { BORDER_SUBTLE } else { PRINT_LINE }))
}

/// Card on dark surfaces: flat fill, 1px subtle border (no translucency, no shadow).
pub fn glass() -> Frame {
    Frame::new()
        .fill(BG_CARD)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
}

/// Pressed-state feedback for custom tappable surfaces (no layout shift).
pub fn press_overlay(ui: &Ui, r: &egui::Response, radius: f32, dark: bool) {
    if r.is_pointer_button_down_on() {
        ui.painter().rect_filled(r.rect, radius, if dark { alpha(TEXT_PRIMARY, 22) } else { alpha(ACCENT_PRIMARY, 26) });
    } else if r.hovered() {
        ui.painter().rect_stroke(r.rect, radius, Stroke::new(1.0, if dark { alpha(ACCENT_PRIMARY, 110) } else { alpha(ACCENT_PRIMARY, 80) }), egui::StrokeKind::Inside);
    }
}

/// Primary CTA button.
pub fn cta(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let (fill, text) = if enabled { (ACCENT_PRIMARY, ON_ACCENT) } else if lt() { (BG_ELEVATED, TEXT_SECONDARY) } else { (PRINT_CARD_HI, PRINT_MUTED) };
    let btn = egui::Button::new(RichText::new(label).font(semi(16.0)).color(text)).fill(fill).corner_radius(CornerRadius::same(BUTTON_RADIUS)).min_size(Vec2::new(0.0, 48.0));
    ui.add_enabled(enabled, btn).clicked()
}

pub fn ghost(ui: &mut Ui, label: &str, dark: bool) -> bool {
    // crisp 1dp outlined pill in ink (Print) or paper (Darkroom)
    let c = if dark { TEXT_PRIMARY } else { BG_BASE };
    let btn = egui::Button::new(RichText::new(label).font(semi(14.0)).color(c)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, c)).corner_radius(CornerRadius::same(BUTTON_RADIUS)).min_size(Vec2::new(0.0, 48.0));
    ui.add(btn).clicked()
}

/// Selectable chip; active chips use the primary purple.
pub fn chip(ui: &mut Ui, label: &str, active: bool, dark: bool) -> bool {
    let (fill, text, stroke) = if active {
        (ACCENT_PRIMARY, ON_ACCENT, Stroke::NONE)
    } else if dark {
        (Color32::TRANSPARENT, TEXT_SECONDARY, Stroke::new(1.0, BORDER_SUBTLE))
    } else {
        (Color32::TRANSPARENT, PRINT_MUTED, Stroke::new(1.0, PRINT_LINE))
    };
    let btn = egui::Button::new(RichText::new(label).font(semi(12.5)).color(text)).fill(fill).stroke(stroke).corner_radius(CornerRadius::same(BUTTON_RADIUS)).min_size(Vec2::new(0.0, 48.0));
    ui.add(btn).clicked()
}

/// Static metric chip, e.g. "npxG 2.51 – 1.30".
pub fn metric_chip(ui: &mut Ui, label: &str, value: &str, dark: bool) {
    Frame::new()
        .fill(if dark { BG_CARD } else { PRINT_CARD_HI })
        .stroke(Stroke::new(1.0, if dark { BORDER_SUBTLE } else { PRINT_LINE }))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(label).font(semi(11.0)).color(if dark { TEXT_SECONDARY } else { PRINT_MUTED }));
                ui.label(RichText::new(value).font(head(16.0)).color(if dark { TEXT_PRIMARY } else { BG_BASE }).extra_letter_spacing(-0.3));
            });
        });
}

/// Shared definition chip: a reconciled definition label shown next to a number.
pub fn definition_chip(ui: &mut Ui, text: &str, dark: bool) {
    Frame::new()
        .stroke(Stroke::new(1.0, if dark { BORDER_SUBTLE } else { PRINT_LINE }))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("Definition: {text}")).font(body(12.0)).color(if dark { TEXT_SECONDARY } else { PRINT_MUTED }));
        });
}

/// Top bar with a back arrow; returns true when back was pressed.
pub fn top_bar(ui: &mut Ui, title: &str, dark: bool) -> bool {
    let mut back = false;
    let band = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 52.0));
    if dark {
        nav_gradient(ui, band);
    }
    ui.horizontal(|ui| {
        ui.set_min_height(52.0);
        let c = if dark { TEXT_PRIMARY } else { BG_BASE };
        let r = back_button(ui, c);
        if r.clicked() {
            back = true;
        }
        // long titles truncate instead of widening the screen
        let w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(w, 48.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_max_width(w);
            ui.add(egui::Label::new(RichText::new(title).font(head(24.0)).color(c)).truncate());
        });
    });
    back
}

/// Material-style Up arrow drawn as a vector icon (one icon style across the app), 48dp target.
pub fn back_button(ui: &mut Ui, c: Color32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
    let k = r.center();
    let st = Stroke::new(2.4, c);
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.circle_filled(k, 22.0, alpha(TEXT_PRIMARY, 24));
    }
    p.line_segment([egui::pos2(k.x - 8.0, k.y), egui::pos2(k.x + 9.0, k.y)], st);
    p.line_segment([egui::pos2(k.x - 8.0, k.y), egui::pos2(k.x - 1.0, k.y - 7.0)], st);
    p.line_segment([egui::pos2(k.x - 8.0, k.y), egui::pos2(k.x - 1.0, k.y + 7.0)], st);
    if resp.has_focus() {
        p.circle_stroke(k, 22.0, Stroke::new(2.0, ACCENT_PRIMARY));
    }
    resp.on_hover_text("Back")
}

pub fn section_title(ui: &mut Ui, t: &str, dark: bool) {
    ui.add_space(24.0);
    ui.label(RichText::new(t).font(semi(15.0)).color(if dark { TEXT_SECONDARY } else { PRINT_MUTED }));
    ui.add_space(8.0);
}

/// Screen backdrop for dark surfaces: flat `BG_BASE` with the halftone motif top right (no gradient, no glow).
pub fn backdrop(ui: &Ui, rect: egui::Rect) {
    ui.painter().rect_filled(rect, 0.0, BG_BASE);
    halftone(ui, egui::pos2(rect.right() - 30.0, rect.top() + 70.0), 170.0, ACCENT_PRIMARY, 0.55);
}

/// Halftone / dot-matrix disc: the fixa signature motif. Dots shrink toward the edge.
pub fn halftone(ui: &Ui, c: egui::Pos2, radius: f32, col: Color32, strength: f32) {
    let p = ui.painter();
    let step = 9.0;
    let n = (radius / step) as i32;
    for iy in -n..=n {
        for ix in -n..=n {
            let x = ix as f32 * step + if iy % 2 == 0 { 0.0 } else { step / 2.0 };
            let y = iy as f32 * step * 0.87;
            let d = (x * x + y * y).sqrt() / radius;
            if d >= 1.0 {
                continue;
            }
            let r = (1.0 - d) * step * 0.42;
            if r < 0.5 {
                continue;
            }
            let a = ((1.0 - d) * strength * 255.0) as u8;
            p.circle_filled(egui::pos2(c.x + x, c.y + y), r, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a));
        }
    }
}

/// Underlined text tab row; returns the index tapped.
pub fn tab_row(ui: &mut Ui, labels: &[&str], active: usize) -> Option<usize> {
    let mut hit = None;
    // scrollable tab row: never wider than the screen at large text sizes
    egui::ScrollArea::horizontal().auto_shrink([false, true]).id_salt(("tabs", labels.len())).show(ui, |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        // at normal text size the tabs share the width evenly, so every label fits; larger text scrolls
        let even = text_scale_pct() <= 125;
        let cell = if even { ((ui.available_width() - 22.0 * (labels.len() as f32 - 1.0)) / labels.len() as f32).max(40.0) } else { 0.0 };
        for (i, l) in labels.iter().enumerate() {
            let on = i == active;
            let col = if on { TEXT_PRIMARY } else { TEXT_SECONDARY };
            let r = ui.add(egui::Button::new(RichText::new(*l).font(bold(15.0)).color(col)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(Vec2::new(cell, 48.0)));
            if on {
                let y = r.rect.bottom() - 4.0;
                ui.painter().line_segment([egui::pos2(r.rect.left(), y), egui::pos2(r.rect.right(), y)], Stroke::new(3.0, ACCENT_PRIMARY));
            }
            if r.clicked() {
                hit = Some(i);
            }
        }
    }));
    hit
}


/// Monogram disc used when no crest image is available.
pub fn monogram(ui: &mut Ui, name: &str, col: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, col);
    let ini: String = name.split_whitespace().filter(|w| w.len() > 2 || name.split_whitespace().count() == 1).take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, ini, head(size * 0.5), on(col));
}

/// Fit a team name by width: full -> short -> abbreviation -> 3-letter code. Never truncate mid-word.
pub fn fit_name(full: &str, short: &str, max_chars: usize) -> String {
    let up = full.to_uppercase();
    if up.chars().count() <= max_chars {
        return up;
    }
    let s = short.to_uppercase();
    if s.chars().count() <= max_chars {
        return s;
    }
    let words: Vec<&str> = full.split_whitespace().collect();
    if words.len() >= 2 {
        let ab = format!("{}. {}", &words[0][..1], words.last().unwrap()).to_uppercase();
        if ab.chars().count() <= max_chars {
            return ab;
        }
    }
    full.chars().filter(|c| c.is_alphabetic()).take(3).collect::<String>().to_uppercase()
}

#[cfg(test)]
mod palette_tests {
    use super::*;
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    #[test]
    fn peacock_contrast_targets() {
        assert!(contrast(TEXT_PRIMARY, BG_BASE) >= 7.0);
        assert!(contrast(TEXT_SECONDARY, BG_BASE) >= 4.5);
        assert!(contrast(ON_ACCENT, ACCENT_PRIMARY) >= 4.5);
        for c in [RATING_LOW, RATING_MID, RATING_HIGH, WIN, LOSS, DRAW] {
            assert!(contrast(c, BG_CARD) >= 3.0, "{c:?}");
        }
    }
}
