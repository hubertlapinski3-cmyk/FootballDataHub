//! App chrome (layer one) palette, typography and reusable widgets: Black / Lime (see DESIGN.md).
//! Board visuals (layer two) come pre-rendered from hub-core; scene.rs maps their neutrals onto this canvas.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, RichText, Sense, Shadow, Stroke, Ui, Vec2};

// ---------------------------------------------------------------- :root (Black / Lime, see DESIGN.md)
// The only place in the app crate that holds colour values. Screens use the names below.
const fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
/// `top` at `pct` percent over `bottom`, opaque. Computed colours (selected rows) are built with this, not typed.
const fn mix_channel(t: u8, b: u8, pct: u32) -> u8 {
    ((t as u32 * pct + b as u32 * (100 - pct) + 50) / 100) as u8
}
const fn blend(top: Color32, bottom: Color32, pct: u32) -> Color32 {
    Color32::from_rgb(mix_channel(top.r(), bottom.r(), pct), mix_channel(top.g(), bottom.g(), pct), mix_channel(top.b(), bottom.b(), pct))
}
// One dark theme: near-black canvas, charcoal surfaces, neon lime for what is selected or primary,
// silver/white as the secondary surface, muted grey for quiet copy. Team colours stay data.
pub const BG_BASE: Color32 = rgb(0x0A0B09); // page canvas
pub const BG_SURFACE: Color32 = rgb(0x151713); // cards, popups: charcoal one step up
pub const BG_SIDEBAR: Color32 = rgb(0x0E100D); // navigation panel, windows, menus
pub const BG_CONTROL: Color32 = rgb(0x232620); // inactive chips, tabs and controls
pub const BG_HOVER: Color32 = rgb(0x2A2E27); // hover fills, quiet selected fills
pub const BG_LIFT: Color32 = blend(TEXT_PRIMARY, BG_CONTROL, 10); // a control under the pointer
pub const BG_SELECTED: Color32 = blend(ACCENT, BG_BASE, 18); // a chosen row: lime sunk into the canvas
pub const BORDER_SUBTLE: Color32 = rgb(0x2E332B); // the 1px hairline on every card and divider
pub const SILVER: Color32 = rgb(0xD9DDD3); // secondary surface: crest plates, featured strip
pub const ON_SILVER: Color32 = rgb(0x141613); // text and initials on silver
// ink
pub const TEXT_PRIMARY: Color32 = rgb(0xF4F6EF);
pub const TEXT_SECONDARY: Color32 = blend(TEXT_PRIMARY, BG_BASE, 74); // labels, captions
pub const TEXT_MUTED: Color32 = blend(TEXT_PRIMARY, BG_BASE, 54); // icons, units, disabled: never body copy
// accent: neon lime, used as a fill for the primary button and whatever is current (nav, chips, badges)
pub const ACCENT: Color32 = rgb(0xB8F400);
pub const ACCENT_HOVER: Color32 = blend(ACCENT, TEXT_PRIMARY, 82);
pub const ACCENT_2: Color32 = ACCENT;
/// Text on the lime pill (active nav row, badges, chips): black, as in the reference design.
pub const ON_ACCENT_2: Color32 = BG_BASE;
pub const ON_ACCENT: Color32 = rgb(0xFFFFFF); // white on dark fills (destructive red)
/// Text on the lime primary button.
pub const ON_PRIMARY: Color32 = BG_BASE;
/// Text on the near-black sidebar.
pub const SIDEBAR_INK: Color32 = TEXT_PRIMARY;
pub const SIDEBAR_INK2: Color32 = TEXT_SECONDARY;
// series: A is always left / team A / left player (home blue), B always right (away red), brightened for black
pub const SERIES_A: Color32 = rgb(0x5EA9FF);
pub const SERIES_B: Color32 = rgb(0xFF6B5E);
pub const SERIES_C: Color32 = rgb(0xB48CE0);
pub const SERIES_D: Color32 = rgb(0xE8B34B);
pub const SERIES_E: Color32 = rgb(0x4FD1A5);
// the 3D stage of a goal replay (`stage3d`): floodlit grass in a dark ground
pub const STAGE_GRASS: Color32 = rgb(0x2C6B32);
pub const STAGE_GRASS_2: Color32 = rgb(0x337A39);
pub const STAGE_LINE: Color32 = rgb(0xEEF3E8);
pub const STAGE_BALL: Color32 = rgb(0xFBFBF8);
pub const STAGE_FAR: Color32 = BG_BASE;
pub const STAGE_RIM: Color32 = rgb(0x8FB4A0); // floodlight along the edges of the players
pub const STAGE_SKIN: Color32 = rgb(0xD9A47C); // one tone for every figure: nobody's likeness
pub const STAGE_HAIR: Color32 = rgb(0x2B211D);
pub const STAGE_BOOT: Color32 = rgb(0x1B1D1A);
pub const STAGE_KEEPER: [Color32; 2] = [SERIES_D, SERIES_E];
pub const STAGE_KEEPER_SHORTS: Color32 = rgb(0x24272B);
// the character designer: what the video engine takes when a look names no colour, and the colours on offer
pub const CHAR_HAIR: Color32 = rgb(0x3A2A1C);
pub const CHAR_IRIS: Color32 = rgb(0x70503A);
pub const CHAR_INK: Color32 = rgb(0x0A0A12); // the drawn outline
pub const CHAR_HAIRS: [Color32; 12] = [rgb(0x17120F), rgb(0x2B1D14), rgb(0x4A2E1A), rgb(0x6A4426), rgb(0x8F5E34), rgb(0xB98548), rgb(0xD9B36C), rgb(0xEBD9A6), rgb(0xA3482A), rgb(0x6E2A1C), rgb(0x8C8C88), rgb(0xE8E6E0)];
pub const CHAR_DYES: [Color32; 8] = [rgb(0xFF5FA2), rgb(0xE0362C), rgb(0xFF8A1F), ACCENT, rgb(0x2FBF71), rgb(0x2AA7D8), rgb(0x3B55D9), rgb(0x8B45D6)];
pub const CHAR_SKINS: [Color32; 9] = [rgb(0xEBC09C), rgb(0xDBA986), rgb(0xCB9468), rgb(0xB57B52), rgb(0x99643F), rgb(0x7D4E31), rgb(0x633C26), rgb(0x4B2C1C), rgb(0x382015)];
pub const CHAR_EYES: [Color32; 8] = [CHAR_IRIS, rgb(0x3B2618), rgb(0x8A6A35), rgb(0xB07A2A), rgb(0x4F7A4A), rgb(0x3F78B5), rgb(0x7FA8C4), rgb(0x7C8288)];
pub const CHAR_BANDS: [Color32; 7] = [rgb(0xF4F4F0), rgb(0x15161C), rgb(0xD8322A), rgb(0x2F62C8), rgb(0xF2C62E), rgb(0x2E9E5B), ACCENT];
// rating scale and results, on black
// the tactics board of the action creator: felt, chalk and the wooden frame
pub const BOARD_FELT: Color32 = rgb(0x2B7340);
pub const BOARD_FELT_2: Color32 = rgb(0x246338);
pub const BOARD_CHALK: Color32 = rgb(0xF4F0E4);
pub const BOARD_WOOD: Color32 = rgb(0x4A2A16);
pub const BOARD_WOOD_2: Color32 = rgb(0x7A4824);

pub const RATING_LOW: Color32 = rgb(0xFF6B5E);
pub const RATING_MID: Color32 = rgb(0xF2B84B);
pub const RATING_HIGH: Color32 = rgb(0x7ED957);
pub const WIN: Color32 = ACCENT;
/// Borussia Dortmund yellow: club accent inside the BVB tab only, never the app accent.
pub const BVB_YELLOW: Color32 = rgb(0xFDE100);
pub const ON_BVB: Color32 = BG_BASE;
pub const DRAW: Color32 = rgb(0xA8AEA3);
pub const LOSS: Color32 = RATING_LOW;
// the one theme is also the light theme: the names stay so nothing else has to change
pub const LIGHT_BASE: Color32 = BG_BASE;
pub const LIGHT_SIDEBAR: Color32 = BG_SIDEBAR;
pub const LIGHT_SURFACE: Color32 = BG_SURFACE;
pub const LIGHT_HOVER: Color32 = BG_HOVER;
pub const LIGHT_BORDER: Color32 = BORDER_SUBTLE;
pub const LIGHT_TEXT: Color32 = TEXT_PRIMARY;
pub const LIGHT_TEXT2: Color32 = TEXT_SECONDARY;
pub const LIGHT_MUTED: Color32 = TEXT_MUTED;
pub const LIGHT_ACCENT: Color32 = ACCENT;
pub const LIGHT_SERIES_B: Color32 = SERIES_B;
pub const LIGHT_SELECTED: Color32 = BG_SELECTED;
// Print theme (PDF/print only, not wired to the app theme switch): stays light on paper
pub const PRINT_SURFACE: Color32 = rgb(0xF5F3EE);
pub const PRINT_CARD: Color32 = rgb(0xE9EFEA);
pub const PRINT_CARD_HI: Color32 = rgb(0xDCE7DF);
pub const PRINT_MUTED: Color32 = rgb(0x4F5F56);
pub const PRINT_LINE: Color32 = rgb(0xC9D6CD);
pub const ERROR_PRINT: Color32 = rgb(0xB3261E);

pub const SCRIM: Color32 = Color32::from_rgba_premultiplied(4, 5, 4, 235);
pub const NO_TINT: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 255); // image multiply identity, not a UI colour
/// Control radius: rows, inputs and buttons. Cards and panels are one step softer (see CARD_RADIUS and
/// PANEL_RADIUS), so a nested box always reads as inside its parent.
pub const CONTROL_RADIUS: u8 = 16;
pub const CARD_RADIUS: u8 = 24;
pub const PANEL_RADIUS: u8 = 28;
/// Small tags and keycaps.
pub const TAG_RADIUS: u8 = 12;
/// Pill radius: a field or track that is fully round at its own height.
pub const PILL_RADIUS: u8 = 28;
/// One motion duration for the whole app: hovers, fades and list entrances share it, so nothing
/// moves at its own speed. Entering lists take three of these, one per item, and stop.
pub const MOTION: f32 = 0.12;
/// How long a screen takes to arrive after a click, and the menu pill to reach its new row.
pub const ARRIVE: f32 = 0.16;

static STILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Settings > Reduce motion: every helper below then jumps to its end state.
pub fn set_still(v: bool) {
    STILL.store(v, std::sync::atomic::Ordering::Relaxed);
}
pub fn still() -> bool {
    STILL.load(std::sync::atomic::Ordering::Relaxed)
}
/// Fast start, soft landing: the one easing curve of the app.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
/// `target` followed smoothly: a new target is reached in `time` seconds from wherever the value is now.
pub fn glide(ctx: &egui::Context, id: egui::Id, target: f32, time: f32) -> f32 {
    if still() {
        return target;
    }
    let now = ctx.input(|i| i.time);
    let (from, to, t0) = ctx.data(|d| d.get_temp::<(f32, f32, f64)>(id)).unwrap_or((target, target, now - 10.0));
    let at = |t0: f64| ease_out((now - t0) as f32 / time);
    let v = from + (to - from) * at(t0);
    if to != target || t0 > now {
        ctx.data_mut(|d| d.insert_temp(id, (v, target, now)));
        ctx.request_repaint();
        return v;
    }
    if now - t0 < time as f64 {
        ctx.request_repaint();
    } else if from != to || t0 == now - 10.0 {
        ctx.data_mut(|d| d.insert_temp(id, (to, to, t0)));
    }
    v
}
/// 0 to 1 while the pointer rests on `r`, eased both ways.
pub fn hover(ui: &Ui, r: &egui::Response) -> f32 {
    let on = r.hovered() || r.has_focus();
    if still() { on as u8 as f32 } else { ui.ctx().animate_bool_with_time_and_easing(r.id.with("hover"), on, 0.10, ease_out) }
}
/// `hover` for a widget that is about to be added: reads what it was last frame, so its fill can follow the pointer.
fn hover_next(ui: &Ui) -> (f32, bool) {
    let id = ui.next_auto_id();
    let (on, down) = ui.ctx().read_response(id).map(|r| (r.hovered() || r.has_focus(), r.is_pointer_button_down_on())).unwrap_or_default();
    let t = if still() { on as u8 as f32 } else { ui.ctx().animate_bool_with_time_and_easing(id.with("hover"), on, 0.10, ease_out) };
    (t, down)
}
pub const BUTTON_RADIUS: u8 = PILL_RADIUS;
/// Cards are flat on black: a hairline separates them, nothing casts a shadow.
pub const CARD_SHADOW: Shadow = Shadow::NONE;

/// True when the window is a desktop one (Regular or Wide). Controls are 36 to 40 tall there and keep the
/// 48dp touch target only in the Compact phone layout. Everything that sets a height asks this, so the app
/// has one rhythm per class instead of one size everywhere.
pub fn dense(ui: &Ui) -> bool {
    crate::layout::class_of(ui.ctx().viewport_rect().width()) != crate::layout::Class::Compact
}

/// Control height for a primary or secondary button: 40 on a desktop window, 48 on a phone.
pub fn control_h(ui: &Ui) -> f32 {
    if dense(ui) { 40.0 } else { 48.0 }
}

/// Chip and tag height: 32 on a desktop window, 44 on a phone.
pub fn chip_h(ui: &Ui) -> f32 {
    if dense(ui) { 32.0 } else { 44.0 }
}

static THEME_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// True while the dark theme is the one applied (set by `apply_visuals`).
pub fn is_dark() -> bool {
    THEME_DARK.load(std::sync::atomic::Ordering::Relaxed)
}
/// Accent of the applied theme: links, primary buttons, active chips, live badges.
pub fn accent() -> Color32 {
    if is_dark() { ACCENT } else { LIGHT_ACCENT }
}
/// Series A (left / team A / left player): the home blue, the same in every theme.
pub fn series_a() -> Color32 {
    PAIR.with(|p| p.get()).map(|p| p[0]).unwrap_or(SERIES_A)
}
/// Series B (right / team B / right player) of the applied theme.
pub fn series_b() -> Color32 {
    if let Some(p) = PAIR.with(|p| p.get()) {
        return p[1];
    }
    if is_dark() { SERIES_B } else { LIGHT_SERIES_B }
}
thread_local! {
    static PAIR: std::cell::Cell<Option<[Color32; 2]>> = const { std::cell::Cell::new(None) };
}
/// Colours that stand in for the two series while the two sides of one match are compared, so a team keeps the
/// colour it has on the match page. None puts the series back.
pub fn set_pair(p: Option<[Color32; 2]>) {
    PAIR.with(|c| c.set(p));
}
thread_local! {
    static SIDES: std::cell::Cell<[Color32; 2]> = const { std::cell::Cell::new([SERIES_A, SERIES_B]) };
}
/// The colours of the two sides of the match on screen: the shirts of the boards and of the 3D replay.
/// Every match screen sets them before it draws, so a side has one colour from the header to the last chart.
pub fn set_sides(c: [Color32; 2]) {
    SIDES.with(|s| s.set(c));
}
pub fn side_col(side: usize) -> Color32 {
    SIDES.with(|s| s.get()[side.min(1)])
}
/// Series by position: 0 = A (left), 1 = B (right), then C, D, E.
pub fn series(i: usize) -> Color32 {
    match i {
        0 => series_a(),
        1 => series_b(),
        2 => SERIES_C,
        3 => SERIES_D,
        _ => SERIES_E,
    }
}
/// Selected row / active nav fill of the applied theme (computed accent blend).
pub fn selected() -> Color32 {
    if is_dark() { BG_SELECTED } else { LIGHT_SELECTED }
}

/// `top` at `pct` percent over `bottom`: the one way screens compute a tint (hover rows, hairlines).
pub fn mix(top: Color32, bottom: Color32, pct: u32) -> Color32 {
    blend(top, bottom, pct)
}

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

/// Alternating table rows: the canvas, then the charcoal surface, so a table reads on black.
pub fn zebra(ui: &Ui, r: egui::Rect, i: usize) {
    if i % 2 == 1 {
        ui.painter().rect_filled(r, 0.0, BG_SURFACE);
    }
}

/// Fixture Difficulty Rating badge, 1 (easiest) to 5: green for 1 and 2, amber for 3, red for 4 and 5, on a tint of the same
/// colour (the hardest, 5, on a stronger one). The number is the only text.
pub fn fdr_badge(ui: &mut Ui, n: u8) {
    let (c, a) = match n {
        1 => (RATING_HIGH, 56),
        2 => (RATING_HIGH, 30),
        3 => (RATING_MID, 38),
        4 => (RATING_LOW, 20),
        _ => (RATING_LOW, 90),
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 20.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(PILL_RADIUS), alpha(c, a));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, n.to_string(), bold(12.0), if n == 5 { ON_ACCENT } else { c });
}

/// Availability badge for a player: red for injured, suspended or out, amber for doubtful.
pub fn status_badge(ui: &mut Ui, status: &str, chance: Option<u8>) {
    let label = matchhub::sources::fpl::status_label(status, chance);
    if label.is_empty() {
        return;
    }
    let c = if status == "d" { RATING_MID } else { RATING_LOW };
    let g = ui.painter().layout_no_wrap(label.clone(), semi(11.0), c);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 14.0, 20.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(PILL_RADIUS), alpha(c, if status == "d" { 46 } else { 32 }));
    ui.painter().galley(egui::pos2(rect.left() + 7.0, rect.center().y - g.size().y / 2.0), g, c);
    let _ = resp;
}

/// Availability pill drawn straight onto a row: returns its width, 0 when the player is available.
pub fn paint_status(p: &egui::Painter, left_center: egui::Pos2, status: &str, chance: Option<u8>) -> f32 {
    let label = matchhub::sources::fpl::status_label(status, chance);
    if label.is_empty() {
        return 0.0;
    }
    let c = if status == "d" { RATING_MID } else { RATING_LOW };
    let g = p.layout_no_wrap(label, semi(11.0), c);
    let w = g.size().x + 12.0;
    let rect = egui::Rect::from_min_size(egui::pos2(left_center.x, left_center.y - 9.0), Vec2::new(w, 18.0));
    p.rect_filled(rect, CornerRadius::same(PILL_RADIUS), alpha(c, if status == "d" { 46 } else { 32 }));
    p.galley(egui::pos2(rect.left() + 6.0, rect.center().y - g.size().y / 2.0), g, c);
    w
}

/// Win / draw / loss badge: letter in the result colour on a 15% tint of it.
pub fn result_badge(ui: &mut Ui, goals_for: u32, goals_against: u32) {
    let (letter, c) = match goals_for.cmp(&goals_against) {
        std::cmp::Ordering::Greater => ("W", WIN),
        std::cmp::Ordering::Equal => ("D", DRAW),
        std::cmp::Ordering::Less => ("L", LOSS),
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(PILL_RADIUS), alpha(c, 46));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, letter, semi(12.0), if letter == "W" { ACCENT } else { c });
}

static FORCE_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_force_dark(v: bool) {
    FORCE_DARK.store(v, std::sync::atomic::Ordering::Relaxed);
}
/// Legacy theme flag: the app is one dark theme now, so this only records the stored preference.
pub fn lt() -> bool {
    FORCE_DARK.load(std::sync::atomic::Ordering::Relaxed)
}
/// Primary text colour: near-white, on every screen.
pub fn fg() -> Color32 {
    TEXT_PRIMARY
}
/// Secondary text colour: muted silver-grey.
pub fn sub() -> Color32 {
    TEXT_SECONDARY
}

pub const DISPLAY: &str = "display";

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

/// Text colour for a fill: black on lime/silver/light fills, white on dark ones.
pub fn on(c: Color32) -> Color32 {
    if luminance(c) > 0.18 { BG_BASE } else { TEXT_PRIMARY }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, data: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(FontData::from_static(data)));
    };
    for (data, name) in matchhub::fonts::FONTS {
        add(&mut fonts, name, data);
    }
    // app type: Inter for body copy, controls and figures (tabular digits frozen in), Playfair Display for
    // headings (lining digits frozen in); the changed files carry their own names, as the licence asks
    add(&mut fonts, "Text Regular", include_bytes!("../assets/fonts/DataHubText-Regular.ttf"));
    add(&mut fonts, "Text Medium", include_bytes!("../assets/fonts/DataHubText-Medium.ttf"));
    add(&mut fonts, "Text SemiBold", include_bytes!("../assets/fonts/DataHubText-SemiBold.ttf"));
    add(&mut fonts, "Text Bold", include_bytes!("../assets/fonts/DataHubText-Bold.ttf"));
    add(&mut fonts, "Phosphor Bold", include_bytes!("../assets/fonts/PhosphorHub-Bold.ttf"));
    add(&mut fonts, "Phosphor Fill", include_bytes!("../assets/fonts/PhosphorHub-Fill.ttf"));
    fonts.families.insert(FontFamily::Name(crate::icon::BOLD.into()), vec!["Phosphor Bold".into()]);
    fonts.families.insert(FontFamily::Name(crate::icon::FILL.into()), vec!["Phosphor Fill".into()]);
    // an icon can also stand inside a line of text (sort arrows, trends); Phosphor comes before Inter, whose own
    // private glyphs sit on the same code points
    let fb: Vec<String> = ["egui-icons", "NotoEmoji-Regular", "emoji-icon-font"].iter().filter(|k| fonts.font_data.contains_key(**k)).map(|s| s.to_string()).collect();
    let fam = |v: &[&str]| std::iter::once(v[0]).chain(["Phosphor Fill"]).chain(v[1..].iter().copied()).map(|s| s.to_string()).chain(fb.clone()).collect::<Vec<String>>();
    fonts.families.insert(FontFamily::Name(DISPLAY.into()), fam(&["Data Hub Display Bold", "Text SemiBold"]));
    fonts.families.insert(FontFamily::Name("figures".into()), fam(&["Text Bold"]));
    fonts.families.insert(FontFamily::Name("bold".into()), fam(&["Text SemiBold", "Inter SemiBold"]));
    fonts.families.insert(FontFamily::Name("semibold".into()), fam(&["Text Medium", "Inter Medium"]));
    // boards keep the faces their layouts were measured with (Inter / Playfair Display)
    fonts.families.insert(FontFamily::Name("b_head".into()), fam(&["Data Hub Display Bold", "Inter Bold"]));
    fonts.families.insert(FontFamily::Name("b_bold".into()), fam(&["Inter Bold", "Inter SemiBold"]));
    fonts.families.insert(FontFamily::Name("b_semi".into()), fam(&["Inter SemiBold", "Inter Bold"]));
    fonts.families.insert(FontFamily::Name("b_body".into()), fam(&["Inter Regular"]));
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "Text Regular".into());
    // symbols the cut-down text face lacks (▲ ▼ ■) fall back to Inter before the emoji fonts
    prop.insert(1, "Phosphor Fill".into());
    prop.insert(2, "Inter Regular".into());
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



/// Board type: unscaled, in the faces the board generator measured.
pub fn board_font(size: f32, hd: bool, weight: u16) -> FontId {
    let fam = if hd { "b_head" } else if weight >= 700 { "b_bold" } else if weight >= 600 { "b_semi" } else { "b_body" };
    // boards name heading sizes on the scale of the condensed face they were laid out with
    let size = if hd { size * matchhub::render::svg::HEAD_SCALE as f32 } else { size };
    FontId::new(size, FontFamily::Name(fam.into()))
}

/// Headings, club names and match scores: Playfair Display. Sizes are named on the scale of a condensed face,
/// and the wide serif is set smaller so the same words take the same room.
pub fn head(size: f32) -> FontId {
    let size = size * 0.82 * ts();
    FontId::new(size, FontFamily::Name(DISPLAY.into()))
}
/// Figures in tables, bars and tiles: Inter Bold with tabular digits, on the size scale of `head`.
pub fn fig(size: f32) -> FontId {
    let size = size * 0.86 * ts();
    FontId::new(size, FontFamily::Name("figures".into()))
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

/// `2500` reads as `2,500` in chrome text (table figures keep their own formatter).
pub fn count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `1 match`, `2 matches`, `2,500 players`.
pub fn many(n: usize, one: &str) -> String {
    format!("{} {one}{}", count(n), if n == 1 { "" } else if one.ends_with("ch") { "es" } else { "s" })
}

/// The type scale. Nine steps, each with one job: a screen picks a step, it does not invent a size.
/// Text steps are snapped in the screens; the shared chrome below reads the steps by name.
pub mod scale {
    /// Badges, chip labels, table headers.
    pub const MICRO: f32 = 11.0;
    /// Meta lines, captions, quiet figures.
    pub const SMALL: f32 = 12.0;
    /// Default UI text: rows, labels, table cells.
    pub const BODY: f32 = 13.0;
    /// Long-form reading, control labels, tabs, figures in the condensed face.
    pub const LEAD: f32 = 15.0;
    /// Card and panel titles.
    pub const TITLE: f32 = 19.0;
    /// Headline figures: a leaderboard value, a projected points total.
    pub const FIGURE: f32 = 22.0;
    /// Screen titles.
    pub const PAGE: f32 = 26.0;
    /// The score on a hub plate.
    pub const SCORE: f32 = 30.0;
    /// The wordmark.
    pub const BRAND: f32 = 34.0;
}

/// The egui `Visuals` of one theme. This is the only place surfaces are assigned to egui (see DESIGN.md,
/// "Visuals mapping"). Both themes are always set, so a theme egui picks on its own never shows egui defaults.
pub fn visuals(dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    // one Black / Lime theme: both egui themes resolve to the same values
    let _ = dark;
    let (base, sidebar, surface, hover, border, text, text2, acc, on_acc) =
        (BG_BASE, BG_SIDEBAR, BG_SURFACE, BG_HOVER, BORDER_SUBTLE, TEXT_PRIMARY, TEXT_SECONDARY, ACCENT, ON_PRIMARY);
    v.panel_fill = base; // CentralPanel, SidePanel, TopBottomPanel
    v.window_fill = sidebar; // Window, popups, menus
    v.extreme_bg_color = surface; // text edits, scroll tracks, slider troughs
    v.text_edit_bg_color = Some(surface);
    v.faint_bg_color = surface; // striped rows
    v.code_bg_color = surface;
    v.window_stroke = Stroke::new(1.0, border);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.override_text_color = Some(text);
    v.hyperlink_color = acc;
    v.warn_fg_color = RATING_MID;
    v.error_fg_color = RATING_LOW;
    v.selection.bg_fill = alpha(acc, 72); // lime at 28%
    v.selection.stroke = Stroke::new(1.0, acc);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = base;
    w.noninteractive.weak_bg_fill = surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, text2);
    w.inactive.bg_fill = BG_CONTROL;
    w.inactive.weak_bg_fill = BG_CONTROL;
    w.inactive.bg_stroke = Stroke::new(1.0, border);
    w.inactive.fg_stroke = Stroke::new(1.0, text);
    w.hovered.bg_fill = hover;
    w.hovered.weak_bg_fill = hover;
    w.hovered.bg_stroke = Stroke::new(1.0, acc);
    w.hovered.fg_stroke = Stroke::new(1.5, text);
    w.active.bg_fill = acc;
    w.active.weak_bg_fill = acc;
    w.active.bg_stroke = Stroke::new(1.0, acc);
    w.active.fg_stroke = Stroke::new(2.0, on_acc);
    w.open.bg_fill = BG_SELECTED;
    w.open.weak_bg_fill = w.open.bg_fill;
    w.open.bg_stroke = Stroke::new(1.0, border);
    for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        x.corner_radius = CornerRadius::same(PILL_RADIUS);
    }
    v
}

/// Window class of a whole context, for the global style.
fn dense_ctx(ctx: &egui::Context) -> bool {
    crate::layout::class_of(ctx.viewport_rect().width()) != crate::layout::Class::Compact
}

pub fn apply_visuals(ctx: &egui::Context, dark: bool) {
    THEME_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    // read the window width before taking the style lock: ctx.input() locks the context, so asking
    // inside all_styles_mut would wait on itself
    let dense = dense_ctx(ctx);
    ctx.all_styles_mut(|s| {
        // 48dp touch target on a phone, 36 on a desktop window; the gap is one step of 4 either way
        s.spacing.interact_size.y = if dense { 36.0 } else { 48.0 };
        s.spacing.button_padding = Vec2::new(18.0, 8.0);
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        // a finger drags the page itself: a bar would only lie over the figures at the right edge
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        if !dense {
            let b = &mut s.spacing.scroll;
            (b.bar_width, b.floating_width, b.floating_allocated_width) = (0.0, 0.0, 0.0);
            b.handle_min_length = 0.0;
        }
        s.animation_time = MOTION;
        s.text_styles.insert(egui::TextStyle::Body, body(scale::BODY));
        s.text_styles.insert(egui::TextStyle::Button, semi(scale::BODY));
        s.text_styles.insert(egui::TextStyle::Small, body(scale::SMALL));
        s.text_styles.insert(egui::TextStyle::Heading, head(scale::PAGE));
    });
}

/// The card: charcoal, one hairline, flat (no shadow), 24 radius, 20 of padding.
pub fn card(_dark: bool) -> Frame {
    Frame::new()
        .fill(BG_SURFACE)
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(20))
        .shadow(CARD_SHADOW)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
}

/// Card on the applied theme: flat fill, 1px border (no translucency, no shadow).
pub fn glass() -> Frame {
    card(is_dark()).inner_margin(Margin::same(16))
}

/// Pressed-state feedback for custom tappable surfaces (no layout shift): lime wash / lime hairline.
pub fn press_overlay(ui: &Ui, r: &egui::Response, radius: f32, dark: bool) {
    let _ = dark;
    let t = hover(ui, r);
    if r.is_pointer_button_down_on() {
        ui.painter().rect_filled(r.rect, radius, alpha(accent(), 38));
    }
    if t > 0.0 {
        ui.painter().rect_stroke(r.rect, radius, Stroke::new(1.0, alpha(accent(), (t * 255.0) as u8)), egui::StrokeKind::Inside);
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
}

/// Fill of a charcoal control: it warms under the pointer and sinks while pressed.
fn quiet_fill(t: f32, down: bool) -> Color32 {
    if down { BG_SELECTED } else { blend(BG_LIFT, BG_CONTROL, (t * 100.0) as u32) }
}

/// Primary CTA button.
pub fn cta(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let (t, down) = if enabled { hover_next(ui) } else { (0.0, false) };
    let lit = blend(ACCENT, TEXT_PRIMARY, 100 - (t * 30.0) as u32);
    let (fill, text) = if !enabled { (BG_CONTROL, TEXT_MUTED) } else if down { (blend(ACCENT, BG_BASE, 82), ON_PRIMARY) } else { (lit, ON_PRIMARY) };
    let btn = egui::Button::new(RichText::new(label).font(semi(scale::LEAD)).color(text)).fill(fill).corner_radius(CornerRadius::same(PILL_RADIUS)).min_size(Vec2::new(0.0, control_h(ui)));
    let r = ui.add_enabled(enabled, btn);
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn ghost(ui: &mut Ui, label: &str, dark: bool) -> bool {
    // secondary action: charcoal pill with a hairline, white label
    let _ = dark;
    let (t, down) = hover_next(ui);
    let btn = egui::Button::new(RichText::new(label).font(semi(scale::BODY)).color(TEXT_PRIMARY)).fill(quiet_fill(t, down)).stroke(Stroke::new(1.0, blend(ACCENT, BORDER_SUBTLE, (t * 100.0) as u32))).corner_radius(CornerRadius::same(PILL_RADIUS)).min_size(Vec2::new(0.0, control_h(ui)));
    ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Selectable chip, the one chip style: inactive is charcoal with a hairline and secondary text;
/// active is a lime fill with black text. Always a pill.
pub fn chip(ui: &mut Ui, label: &str, active: bool, dark: bool) -> bool {
    let _ = dark;
    let (t, down) = hover_next(ui);
    let id = ui.next_auto_id().with("on");
    // the lime of the chosen chip fades in and out, so a filter change reads as one move
    let on = if still() { active as u8 as f32 } else { ui.ctx().animate_bool_with_time_and_easing(id, active, MOTION, ease_out) };
    let pct = (on * 100.0) as u32;
    let fill = blend(ACCENT, quiet_fill(t, down), pct);
    let text = if on > 0.5 { ON_PRIMARY } else { blend(TEXT_PRIMARY, TEXT_SECONDARY, (t * 100.0) as u32) };
    let stroke = Stroke::new(1.0, blend(ACCENT, BORDER_SUBTLE, pct.max((t * 60.0) as u32)));
    let btn = egui::Button::new(RichText::new(label).font(semi(scale::SMALL)).color(text)).fill(fill).stroke(stroke).corner_radius(CornerRadius::same(PILL_RADIUS)).min_size(Vec2::new(0.0, chip_h(ui)));
    ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// An area that scrolls sideways in a page that scrolls up and down. egui gives a whole drag to the inner area; a finger
/// that sets off up or down means the page, so its drag is handed to the scroll area around this one.
pub fn sideways(ui: &Ui, salt: impl egui::AsIdSalt) -> egui::ScrollArea {
    let (ctx, salt) = (ui.ctx(), egui::IdSalt::new(salt));
    let me = ui.make_persistent_id(egui::IdSalt::new(salt)).with("area");
    let drag = ctx.input(|i| (i.pointer.is_decidedly_dragging(), i.pointer.press_start_time(), i.pointer.press_origin(), i.pointer.total_drag_delta()));
    if let (true, Some(since), Some(from), Some(d)) = drag {
        // the direction counts once, at the start
        let settled = ctx.data_mut(|m| std::mem::replace(m.get_temp_mut_or(me, 0.0), since) == since);
        if !settled && d.y.abs() > d.x.abs() && ctx.is_being_dragged(me) {
            let page = ctx.viewport(|v| {
                let w = &v.prev_pass.widgets;
                let before = w.get_layer(w.order(me)?.0).take_while(|x| x.id != me);
                before.filter(|x| x.sense == Sense::DRAG && x.interact_rect.contains(from)).last().map(|x| x.id)
            });
            if let Some(page) = page {
                ctx.set_dragged_id(page);
            }
        }
    }
    egui::ScrollArea::horizontal().id_salt(salt)
}

/// One row of chips that scrolls sideways, for a phone. The chosen chip is brought into view, and an edge with
/// more behind it fades out, so a cut chip reads as "there is more". Returns the index tapped.
pub fn chip_row(ui: &mut Ui, id: &str, labels: &[&str], on: &dyn Fn(usize) -> bool) -> Option<usize> {
    chip_row_on(ui, id, labels, on, BG_BASE)
}

/// `chip_row` on a card: `ground` is the fill the edges fade into.
pub fn chip_row_on(ui: &mut Ui, id: &str, labels: &[&str], on: &dyn Fn(usize) -> bool, ground: Color32) -> Option<usize> {
    use egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
    let mut hit = None;
    let first_on = (0..labels.len()).find(|i| on(*i));
    let key = ui.scope_id().with(("chip_row", id));
    let seen = ui.data(|d| d.get_temp::<Option<usize>>(key));
    let out = sideways(ui, ("chip_row", id)).auto_shrink([false, true]).scroll_bar_visibility(AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, l) in labels.iter().enumerate() {
                let x = ui.cursor().left();
                if chip(ui, l, on(i), true) {
                    hit = Some(i);
                }
                if Some(i) == first_on && seen != Some(first_on) {
                    let r = egui::Rect::from_min_max(egui::pos2(x - 32.0, ui.min_rect().top()), egui::pos2(ui.min_rect().right() + 32.0, ui.min_rect().bottom()));
                    ui.scroll_to_rect_animation(r, None, egui::style::ScrollAnimation::none());
                }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(key, first_on));
    let mut r = out.inner_rect;
    r.max.y = r.max.y.min(r.top() + out.content_size.y);
    let more = [(out.state.clamped_offset().x > 1.0, r.left(), 1.0), (out.state.clamped_offset().x + r.width() < out.content_size.x - 1.0, r.right(), -1.0)];
    for (_, edge, dir) in more.into_iter().filter(|m| m.0) {
        let mut m = egui::Mesh::default();
        let far = edge + dir * 28.0;
        for (x, c) in [(edge, ground), (far, alpha(ground, 0))] {
            m.colored_vertex(egui::pos2(x, r.top()), c);
            m.colored_vertex(egui::pos2(x, r.bottom()), c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        ui.painter().add(egui::Shape::mesh(m));
    }
    hit
}

/// "2026-11-12" as "12 Nov 2026"; anything else as it is.
pub fn short_date(date: &str) -> String {
    chrono::NaiveDate::parse_from_str(date.get(..10).unwrap_or(date), "%Y-%m-%d").map(|d| d.format("%-d %b %Y").to_string()).unwrap_or_else(|_| date.to_string())
}

/// Static metric chip, e.g. "npxG 2.51 – 1.30": charcoal pill, quiet label, condensed figure.
pub fn metric_chip(ui: &mut Ui, label: &str, value: &str, dark: bool) {
    let _ = dark;
    Frame::new()
        .fill(BG_CONTROL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(PILL_RADIUS))
        .inner_margin(Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new(label).font(semi(scale::MICRO)).color(TEXT_SECONDARY));
                ui.label(RichText::new(value).font(fig(scale::LEAD + 2.0)).color(TEXT_PRIMARY));
            });
        });
}

/// Definition of a metric: plain secondary text, 11px, indented under the metric. No box.
pub fn definition_chip(ui: &mut Ui, text: &str, dark: bool) {
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.label(RichText::new(text).font(body(scale::MICRO)).color(if dark { TEXT_SECONDARY } else { LIGHT_TEXT2 }));
    });
}

/// Eyebrow: the small light line above a serif headline.
pub fn eyebrow(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).font(body(scale::SMALL)).color(TEXT_SECONDARY));
}

/// A line whose letters fade from `from` to `to`, left to right, after holding `from` for the first part.
/// Used for the screen headlines.
pub fn faded(text: &str, font: FontId, from: Color32, to: Color32) -> egui::text::LayoutJob {
    let n = text.chars().count();
    let mut job = egui::text::LayoutJob::default();
    for (i, c) in text.chars().enumerate() {
        let t = if n < 2 { 0.0 } else { ((i as f32 / (n - 1) as f32 - 0.4) / 0.6).clamp(0.0, 1.0) };
        job.append(&c.to_string(), 0.0, egui::TextFormat::simple(font.clone(), mix(to, from, (t * 100.0) as u32)));
    }
    job
}

/// Screen headline: huge serif fading into silver, truncating instead of widening the layout.
pub fn headline(ui: &mut Ui, t: &str, size: f32) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(Vec2::new(w, size * 1.15), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_max_width(w);
        ui.add(egui::Label::new(faded(t, head(size), TEXT_PRIMARY, TEXT_MUTED)).truncate());
    });
}

/// Top bar with a back arrow; returns true when back was pressed. Circular charcoal back button, a light
/// eyebrow word and the huge serif title under it.
pub fn top_bar(ui: &mut Ui, eyebrow: &str, title: &str) -> bool {
    let mut back = false;
    let small = ui.available_width() < 560.0;
    let (h, over, size) = if small { (64.0, 13.0, 32.0) } else { (76.0, 14.0, 42.0) };
    // larger text takes more height, so the two lines keep their air
    let h = h + (text_scale_pct() as f32 / 100.0 - 1.0).max(0.0) * h * 0.7;
    let band = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), h));
    ui.painter().rect_filled(band, 0.0, BG_BASE);
    ui.horizontal(|ui| {
        ui.set_min_height(h);
        ui.spacing_mut().item_spacing.x = if small { 12.0 } else { 18.0 };
        if back_button(ui, TEXT_PRIMARY).clicked() {
            back = true;
        }
        // painted, so a long title is cut instead of widening the screen
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h - 4.0), Sense::hover());
        let mut job = faded(title, fit_font(ui, title, head(size), w), TEXT_PRIMARY, TEXT_MUTED);
        job.wrap = egui::text::TextWrapping::truncate_at_width(w);
        let title_g = ui.painter().layout_job(job);
        let mut job = egui::text::LayoutJob::simple_singleline(eyebrow.to_string(), body(over), TEXT_SECONDARY);
        job.wrap = egui::text::TextWrapping::truncate_at_width(w);
        let over_g = ui.painter().layout_job(job);
        // the two lines sit close together: the condensed face carries a lot of empty line height
        let lap = size * 0.12;
        let top = r.center().y - (over_g.size().y + title_g.size().y - lap) / 2.0;
        let ty = top + over_g.size().y - lap;
        ui.painter().galley(egui::pos2(r.left() + 1.0, top), over_g, TEXT_SECONDARY);
        ui.painter().galley(egui::pos2(r.left(), ty), title_g, TEXT_PRIMARY);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
    });
    back
}

/// An icon in a charcoal circle, 48dp target.
pub fn icon_button(ui: &mut Ui, icon: &str, name: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
    let t = hover(ui, &resp);
    let p = ui.painter();
    p.circle_filled(r.center(), 22.0, quiet_fill(t, resp.is_pointer_button_down_on()));
    p.circle_stroke(r.center(), 21.5, Stroke::new(1.0, BORDER_SUBTLE));
    crate::icon::paint(p, r.center(), icon, 21.0, false, TEXT_PRIMARY);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Back arrow in a charcoal circle (one icon style across the app), 48dp target.
pub fn back_button(ui: &mut Ui, c: Color32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
    let k = r.center();
    let p = ui.painter();
    let t = hover(ui, &resp);
    p.circle_filled(k, 22.0, quiet_fill(t, resp.is_pointer_button_down_on()));
    p.circle_stroke(k, 21.5, Stroke::new(1.0, blend(ACCENT, BORDER_SUBTLE, (t * 100.0) as u32)));
    // the arrow leans the way it goes
    let k = k - Vec2::new(2.0 * t, 0.0);
    crate::icon::paint(p, k, crate::icon::ARROW_LEFT, 22.0, false, c);
    if resp.has_focus() {
        p.circle_stroke(k, 22.0, Stroke::new(2.0, accent()));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Back (Esc)")
}

/// The font in which `text` fits `max_w`: enlarged text gives up its extra size first, then a little
/// more, down to 85 % of the plain size. Below that the caller has to cut.
pub fn fit_font(ui: &Ui, text: &str, mut font: FontId, max_w: f32) -> FontId {
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), TEXT_PRIMARY).size().x;
    if w > max_w {
        font.size *= (max_w / w * 0.99).max(0.85 / ts());
    }
    font
}

/// A galley that is never wider than `max_w`: smaller type first, then an ellipsis instead of wrapping.
pub fn one_line(ui: &Ui, text: &str, font: FontId, col: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let max_w = max_w.max(0.0);
    cut_line(ui, text, fit_font(ui, text, font, max_w), col, max_w)
}

/// One line in exactly this font, cut with an ellipsis where it is wider than `max_w`.
pub fn cut_line(ui: &Ui, text: &str, font: FontId, col: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let whole = ui.painter().layout_no_wrap(text.to_string(), font.clone(), col);
    if whole.size().x <= max_w {
        return whole;
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let cut: String = chars[..n].iter().collect::<String>().trim_end().to_string() + "…";
        let g = ui.painter().layout_no_wrap(cut, font.clone(), col);
        if g.size().x <= max_w {
            return g;
        }
    }
    ui.painter().layout_no_wrap("…".to_string(), font, col)
}

/// Section headline: lime tick, then serif. Long titles truncate.
pub fn section_title(ui: &mut Ui, t: &str, dark: bool) {
    let _ = dark;
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.set_min_height(28.0 * ts());
        let (tick, _) = ui.allocate_exact_size(Vec2::new(4.0, 22.0 * ts()), Sense::hover());
        ui.painter().rect_filled(tick, 2.0, ACCENT);
        let w = ui.available_width();
        ui.label(one_line(ui, t, head(24.0), TEXT_PRIMARY, w));
    });
    ui.add_space(10.0);
}

/// Screen backdrop: the flat near-black canvas. No gradient, no texture.
pub fn backdrop(ui: &Ui, rect: egui::Rect) {
    ui.painter().rect_filled(rect, 0.0, BG_BASE);
}

/// The Data Hub mark, drawn into `r` at the exact pixels of the screen; the texture is made once per size.
pub fn brand_mark(ui: &Ui, r: egui::Rect) {
    let px = (r.width() * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
    let id = egui::Id::unique(("brand-mark", px));
    let tex = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let img = crate::brand::mark(px);
        let ci = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], img.as_raw());
        let t = ui.ctx().load_texture("brand-mark", ci, egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), NO_TINT);
}

/// Segmented pill tab bar; returns the index tapped. A dark track holding one charcoal pill per tab,
/// the active one lime with black text. Scrollable so it is never wider than the screen at large text sizes.
pub fn tab_row(ui: &mut Ui, labels: &[&str], active: usize) -> Option<usize> {
    // larger text: a scrolling row of pills, which keeps its place in the page
    if text_scale_pct() > 125 {
        return chip_row(ui, &labels.concat(), labels, &|i| i == active);
    }
    let mut hit = None;
    sideways(ui, ("tabs", labels)).auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        // at normal text size the tabs share the width evenly, so every label fits; larger text scrolls
        let even = text_scale_pct() <= 125;
        let track_w = ui.available_width();
        let cell = if even { ((track_w - 8.0) / labels.len() as f32).max(40.0) } else { 0.0 };
        let h = control_h(ui);
        let (track, _) = ui.allocate_exact_size(Vec2::new(if even { track_w } else { 0.0 }, h + 8.0), Sense::hover());
        if even {
            ui.painter().rect_filled(track, (h + 8.0) / 2.0, BG_SURFACE);
        }
        // draw the segments over the track in a child ui pinned to it (or flowing, when scrolling)
        let mut row = if even {
            ui.new_child(egui::UiBuilder::new().max_rect(track.shrink(4.0)).layout(egui::Layout::left_to_right(egui::Align::Center)))
        } else {
            ui.new_child(egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Center)))
        };
        row.spacing_mut().item_spacing.x = 4.0;
        if even {
            // the cell is the button: its own padding would push four tabs out of a narrow panel
            row.spacing_mut().button_padding.x = 2.0;
            // one lime thumb that slides to the chosen tab
            let x = glide(ui.ctx(), ui.scope_id().with(("thumb", labels)), active as f32, ARRIVE);
            let r = egui::Rect::from_min_size(egui::pos2(track.left() + 4.0 + x * cell, track.top() + 4.0), Vec2::new(cell - 4.0, h));
            ui.painter().rect_filled(r, h / 2.0, ACCENT);
        }
        for (i, l) in labels.iter().enumerate() {
            let on = i == active;
            let (t, _) = hover_next(&row);
            let col = if on { ON_PRIMARY } else { blend(TEXT_PRIMARY, TEXT_SECONDARY, (t * 100.0) as u32) };
            let fill = if even { Color32::TRANSPARENT } else if on { ACCENT } else { BG_CONTROL };
            let w = if even { cell - 4.0 } else { 0.0 };
            let r = row.add(egui::Button::new(RichText::new(*l).font(semi(scale::BODY)).color(col)).fill(fill).stroke(Stroke::NONE).corner_radius(CornerRadius::same(PILL_RADIUS)).min_size(Vec2::new(w, h))).on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                hit = Some(i);
            }
        }
    });
    hit
}


/// The three looks of a match ticket. The newest match is lime, the ones beside it silver, the rest charcoal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Lime,
    Silver,
    Charcoal,
}

impl Tone {
    /// Tone of the `i`th card of a newest-first grid with `cols` columns.
    pub fn at(i: usize, cols: usize) -> Tone {
        if i == 0 {
            Tone::Lime
        } else if i < cols.max(2) {
            Tone::Silver
        } else {
            Tone::Charcoal
        }
    }
    /// Fill of the plate with the clubs.
    pub fn plate(self) -> Color32 {
        match self {
            Tone::Lime => ACCENT,
            Tone::Silver => SILVER,
            Tone::Charcoal => BG_SURFACE,
        }
    }
    /// Fill of the strip with the score.
    pub fn strip(self) -> Color32 {
        match self {
            Tone::Charcoal => BG_CONTROL,
            _ => TEXT_PRIMARY,
        }
    }
    pub fn ink(self) -> Color32 {
        match self {
            Tone::Charcoal => TEXT_PRIMARY,
            _ => ON_SILVER,
        }
    }
    /// The quieter ink on the plate: second line of a name.
    pub fn quiet(self) -> Color32 {
        match self {
            Tone::Charcoal => TEXT_SECONDARY,
            _ => blend(ON_SILVER, self.plate(), 74),
        }
    }
    /// The quieter ink on the strip: captions and the date.
    pub fn strip_quiet(self) -> Color32 {
        match self {
            Tone::Charcoal => TEXT_SECONDARY,
            _ => blend(ON_SILVER, self.strip(), 66),
        }
    }
}

/// How far a ticket's upper edge dips, and its lower edge bulges, in the middle: stacked tickets nest.
pub const TICKET_DIP: f32 = 8.0;

/// Outline of one ticket plate, clockwise. With `dip` the upper edge is high at both shoulders and lower in
/// the middle; with `bulge` the lower edge reaches further down in the middle.
fn plate_path(r: egui::Rect, radius: f32, dip: bool, bulge: bool) -> Vec<egui::Pos2> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let ease = |t: f32| (1.0 - (t * PI).cos()) / 2.0;
    let mut v = Vec::with_capacity(96);
    let arc = |v: &mut Vec<egui::Pos2>, cx: f32, cy: f32, from: f32| {
        for k in 0..=10 {
            let a = from + FRAC_PI_2 * k as f32 / 10.0;
            v.push(egui::pos2(cx + radius * a.cos(), cy + radius * a.sin()));
        }
    };
    let (a, b, c, d) = (r.left() + r.width() * 0.30, r.left() + r.width() * 0.40, r.left() + r.width() * 0.60, r.left() + r.width() * 0.70);
    let low = r.bottom() - if bulge { TICKET_DIP } else { 0.0 };
    arc(&mut v, r.left() + radius, r.top() + radius, PI);
    if dip {
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            v.push(egui::pos2(a + (b - a) * t, r.top() + TICKET_DIP * ease(t)));
        }
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            v.push(egui::pos2(c + (d - c) * t, r.top() + TICKET_DIP * (1.0 - ease(t))));
        }
    }
    arc(&mut v, r.right() - radius, r.top() + radius, -FRAC_PI_2);
    arc(&mut v, r.right() - radius, low - radius, 0.0);
    if bulge {
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            v.push(egui::pos2(d + (c - d) * t, low + TICKET_DIP * ease(t)));
        }
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            v.push(egui::pos2(b + (a - b) * t, low + TICKET_DIP * (1.0 - ease(t))));
        }
    }
    arc(&mut v, r.left() + radius, low - radius, FRAC_PI_2);
    v
}

/// Fill a plate outline from its centre (every outline point is visible from there), edge smoothed by a line.
fn fill_plate(p: &egui::Painter, pts: Vec<egui::Pos2>, center: egui::Pos2, fill: Color32, edge: Stroke) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, fill);
    let n = pts.len() as u32;
    for q in &pts {
        mesh.colored_vertex(*q, fill);
    }
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::closed_line(pts, edge));
}

/// The body of a match ticket: a plate for the clubs over a strip for the score, two rounded pieces that meet
/// at `seam` (measured from the top). Returns the plate and the strip.
pub fn ticket_body(p: &egui::Painter, rect: egui::Rect, seam: f32, tone: Tone, hovered: bool) -> [egui::Rect; 2] {
    let y = rect.top() + seam;
    let top = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), y - 1.0));
    let low = egui::Rect::from_min_max(egui::pos2(rect.left(), y + 1.0), rect.max);
    let radius = 20.0;
    for (r, fill, dip) in [(top, tone.plate(), true), (low, tone.strip(), false)] {
        let edge = if hovered {
            Stroke::new(1.5, if tone == Tone::Lime { TEXT_PRIMARY } else { ACCENT })
        } else if tone == Tone::Charcoal {
            Stroke::new(1.0, BORDER_SUBTLE)
        } else {
            Stroke::new(1.0, fill)
        };
        fill_plate(p, plate_path(r, radius, dip, !dip), r.center(), fill, edge);
    }
    [top, low]
}

/// Won, drawn and lost as one bar, each part as wide as its share, with the count and its name in it.
pub fn outcome_tiles(ui: &mut Ui, w: u32, d: u32, l: u32) {
    let n = (w + d + l).max(1) as f32;
    let k = text_scale_pct() as f32 / 100.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 40.0 * k), Sense::hover());
    let parts: Vec<_> = [(w, "won", ACCENT, ON_SILVER), (d, "drawn", blend(ACCENT, BG_CONTROL, 38), TEXT_PRIMARY), (l, "lost", BG_CONTROL, TEXT_PRIMARY)].into_iter().filter(|p| p.0 > 0).collect();
    let gap = 4.0;
    // even one match in thirty keeps the room its label needs
    let least = (78.0 * k).min((width - gap * (parts.len().max(1) - 1) as f32) / parts.len().max(1) as f32);
    let spare = (width - gap * (parts.len().max(1) - 1) as f32 - least * parts.len() as f32).max(0.0);
    let mut x = rect.left();
    for (v, label, fill, ink) in parts {
        let pw = least + spare * v as f32 / n;
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(pw, rect.height()));
        ui.painter().rect_filled(r, 12.0, fill);
        let mut job = egui::text::LayoutJob::default();
        job.append(&v.to_string(), 0.0, egui::TextFormat::simple(fig(19.0), ink));
        job.append(&if pw < 78.0 * k { label[..1].to_uppercase() } else { label.to_string() }, 6.0, egui::TextFormat::simple(semi(13.0), ink));
        let g = ui.painter().layout_job(job);
        ui.painter().galley(r.center() - g.size() / 2.0, g, ink);
        x += pw + gap;
    }
}

/// A setting that is on or off: a switch with its text beside it. True when it was changed.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let k = text_scale_pct() as f32 / 100.0;
    let w = ui.available_width();
    let g = ui.painter().layout(label.to_string(), body(14.0), fg(), (w - 64.0).max(80.0));
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, (g.size().y + 12.0).max(48.0 * k)), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, label));
    let t = glide(ui.ctx(), resp.id, *on as u8 as f32, ARRIVE);
    let track = egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y - 13.0), Vec2::new(46.0, 26.0));
    ui.painter().rect(track, 13.0, mix(ACCENT, BG_CONTROL, (t * 100.0) as u32), Stroke::new(1.0, TEXT_MUTED), egui::StrokeKind::Inside);
    ui.painter().circle_filled(egui::pos2(track.left() + 13.0 + 20.0 * t, track.center().y), 9.0, mix(ON_PRIMARY, TEXT_PRIMARY, (t * 100.0) as u32));
    ui.painter().galley(egui::pos2(track.right() + 14.0, r.center().y - g.size().y / 2.0), g, fg());
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// A difference with its sign; nothing in front of zero.
pub fn signed(v: i64) -> String {
    if v == 0 { "0".into() } else { format!("{v:+}") }
}

/// A football shirt centred on `c`, `size` wide.
pub fn shirt(p: &egui::Painter, c: egui::Pos2, size: f32, fill: Color32) {
    let u = size / 20.0;
    let at = |x: f32, y: f32| egui::pos2(c.x + x * u, c.y + y * u);
    let edge = Stroke::new(1.0, fill);
    p.rect_filled(egui::Rect::from_min_max(at(-6.0, -8.0), at(6.0, 9.0)), 1.5 * u, fill);
    for s in [-1.0f32, 1.0] {
        p.add(egui::Shape::convex_polygon(vec![at(5.0 * s, -8.0), at(10.0 * s, -4.5), at(8.0 * s, 0.0), at(5.0 * s, -1.0)], fill, edge));
    }
    p.circle_filled(at(0.0, -8.6), 2.6 * u, BG_BASE);
}

/// Mark used when no crest image is available. Team colour is data, not chrome: the mark is a neutral shield.
pub fn monogram(ui: &mut Ui, name: &str, col: Color32, size: f32) {
    let _ = col;
    crate::screens::shield(ui, name, size);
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
    fn white_ink_stays_readable_on_black_and_charcoal() {
        assert!(contrast(TEXT_PRIMARY, BG_BASE) >= 12.0);
        assert!(contrast(TEXT_PRIMARY, BG_SURFACE) >= 12.0);
        assert!(contrast(TEXT_PRIMARY, BG_CONTROL) >= 10.0);
        assert!(contrast(TEXT_SECONDARY, BG_BASE) >= 7.0, "secondary copy");
        assert!(contrast(TEXT_SECONDARY, BG_SURFACE) >= 6.0, "secondary copy on cards");
        assert!(contrast(TEXT_MUTED, BG_BASE) >= 4.5, "icons and units only");
        assert!(contrast(SIDEBAR_INK, BG_SIDEBAR) >= 12.0, "nav labels on the panel");
        assert!(contrast(SIDEBAR_INK2, BG_SIDEBAR) >= 7.0, "nav section headings");
        // labels that sit on a filled control: lime carries black, destructive red carries white
        assert!(contrast(ON_PRIMARY, ACCENT) >= 10.0, "primary button / chip / nav label on lime");
        assert!(contrast(ON_ACCENT_2, ACCENT_2) >= 10.0, "active nav row and badges");
        assert!(contrast(ON_ACCENT, RATING_LOW) >= 2.5, "destructive button label");
        assert!(contrast(ON_SILVER, SILVER) >= 10.0, "initials on the crest plate");
        assert!(contrast(ACCENT, BG_BASE) >= 10.0, "lime text/icons on black");
    }
    #[test]
    fn every_status_colour_is_visible_on_black() {
        for c in [RATING_LOW, RATING_MID, RATING_HIGH, WIN, LOSS, DRAW, SERIES_A, SERIES_B, SERIES_C, SERIES_D, SERIES_E] {
            assert!(contrast(c, BG_SURFACE) >= 4.5, "{c:?} on charcoal");
            assert!(contrast(c, BG_BASE) >= 4.5, "{c:?} on black");
        }
    }
    #[test]
    fn win_and_loss_stay_distinguishable() {
        let d = |a: Color32, b: Color32| ((a.r() as i32 - b.r() as i32).pow(2) + (a.g() as i32 - b.g() as i32).pow(2) + (a.b() as i32 - b.b() as i32).pow(2)) as f32;
        assert!(d(WIN, LOSS).sqrt() >= 100.0, "lime win and red loss must never read as the same colour");
        assert!(d(WIN, DRAW).sqrt() >= 60.0);
    }
    #[test]
    fn hover_and_selected_are_two_different_charcoals() {
        assert_ne!(BG_SELECTED, BG_HOVER);
        assert_ne!(BG_SELECTED, BG_CONTROL);
        assert!(contrast(TEXT_PRIMARY, BG_SELECTED) >= 7.0, "white on a chosen row");
        assert!(contrast(TEXT_PRIMARY, BG_HOVER) >= 10.0, "white under the pointer");
        // selected is lime sunk into the canvas, not a grey
        assert!(BG_SELECTED.g() > BG_SELECTED.r() && BG_SELECTED.g() > BG_SELECTED.b(), "{BG_SELECTED:?}");
    }
    #[test]
    fn rating_colours_hold_on_their_own_tints() {
        // the rating chip is a bold short label on its own tint over the surface: 3:1 is the floor
        let over = |c: Color32, a: u8| blend(c, BG_SURFACE, a as u32 * 100 / 255);
        for (c, a) in [(RATING_HIGH, 56u8), (RATING_HIGH, 30), (RATING_MID, 46), (RATING_LOW, 32)] {
            assert!(contrast(c, over(c, a)) >= 3.0, "{c:?} on its {a} tint");
        }
        assert!(contrast(ON_ACCENT, over(RATING_LOW, 240)) >= 2.5, "the 5 uses white text on the strong tint");
    }
    #[test]
    fn home_is_blue_and_away_is_red() {
        assert!(SERIES_A.b() > SERIES_A.r() && SERIES_A.b() > SERIES_A.g(), "A is the home blue");
        assert!(SERIES_B.r() > SERIES_B.b() && SERIES_B.r() > SERIES_B.g(), "B is the away red");
        assert_ne!(SERIES_A, SERIES_B);
        assert!(contrast(SERIES_A, BG_SURFACE) >= 4.5);
        assert!(contrast(SERIES_B, BG_SURFACE) >= 4.5);
    }
    #[test]
    fn ticket_text_reads_on_every_tone() {
        for t in [Tone::Lime, Tone::Silver, Tone::Charcoal] {
            for (bg, quiet) in [(t.plate(), t.quiet()), (t.strip(), t.strip_quiet())] {
                assert!(contrast(t.ink(), bg) >= 7.0, "{t:?} ink on {bg:?}");
                assert!(contrast(quiet, bg) >= 4.5, "{t:?} quiet on {bg:?}");
            }
        }
    }
    #[test]
    fn a_ticket_plate_stays_inside_its_rect() {
        let r = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), Vec2::new(260.0, 90.0));
        for (dip, bulge) in [(true, false), (false, true), (true, true)] {
            assert!(plate_path(r, 20.0, dip, bulge).iter().all(|q| r.expand(0.01).contains(*q)));
        }
    }
    #[test]
    fn canvas_is_near_black_and_accent_is_lime() {
        assert!(luminance(BG_BASE) < 0.01, "near-black canvas");
        assert!(ACCENT.g() > 200 && ACCENT.r() > 120 && ACCENT.b() < 80, "neon lime accent: {ACCENT:?}");
        assert!(luminance(SILVER) > 0.5, "silver secondary surface");
    }
}

/// The normal space between items again, at the top of a pane: a row that sets a wide gap between its panes
/// passes that gap on to everything inside them.
pub fn pane_spacing(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = 8.0;
}
