//! The screens of the Data Hub app.

pub mod browse;
mod bvb;
mod creator;
pub use creator::{CreatorUi, Map, Sel, Tool};
mod designer;
mod goals;
mod home;
mod search;
pub use search::Finder;
use hub::seg;
mod hub;
pub use designer::Designer;
pub use goals::GoalPlay;
pub use hub::{HubData, HubSlot, HubTab};
mod scout;
mod fantasy;
mod tables;
mod upcoming;
pub use bvb::BvbData;
pub use fantasy::FantasyUi;
pub use upcoming::{kickoff_text, kickoff_text_in};
pub use scout::SCOUT_KEY;
mod viewer;
pub use viewer::{reveal_command, reveal_in_file_manager, ExportKind};

use std::sync::Arc;
use crate::library::{self, Entry};
use crate::icon;
use crate::style::{self, *};
use crate::{App, Screen};
use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2};

pub const STEPS: [&str; 6] = ["ingest", "enrich", "model", "derive", "render", "report"];

/// A portrait player card on a computer: the same card in two columns, broken at the section heading nearest its
/// middle. True when it was clicked.
pub(crate) fn card_columns(ui: &mut Ui, sc: &matchhub::render::svg::Scene, crests: [Option<egui::TextureId>; 2]) -> bool {
    use matchhub::render::svg::Prim;
    // section headings of the player cards: bold, at the left margin
    let cut = sc.prims.iter().filter_map(|p| match p {
        Prim::T { x, y, sz, w: 700, hd: false, a: 0, .. } if *x < 30.0 && (*sz - 17.0).abs() < 2.5 => Some(*y - sz - 10.0),
        _ => None,
    }).min_by(|a, b| (a - sc.h / 2.0).abs().total_cmp(&(b - sc.h / 2.0).abs())).unwrap_or(sc.h);
    let gap = 20.0;
    let w = (ui.available_width() - gap) / 2.0;
    let s = w / sc.w;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w * 2.0 + gap, cut.max(sc.h - cut) * s), Sense::click());
    for (i, from, to) in [(0, 0.0, cut), (1, cut, sc.h)] {
        let col = egui::Rect::from_min_size(egui::pos2(rect.left() + i as f32 * (w + gap), rect.top()), Vec2::new(w, rect.height()));
        ui.painter().rect_filled(col, CARD_RADIUS as f32, BG_SURFACE);
        let part = egui::Rect::from_min_size(col.min, Vec2::new(w, (to - from) * s));
        let mut tile = ui.new_child(egui::UiBuilder::new().max_rect(part).id_salt(i));
        tile.set_clip_rect(part.intersect(ui.clip_rect()));
        crate::scene::paint(&tile, egui::Rect::from_min_size(egui::pos2(col.left(), col.top() - from * s), Vec2::new(w, sc.h * s)), sc, &crate::scene::PaintOpts { anim: None, hidden: None, selected: None, thumb: false, crests });
        ui.painter().rect_stroke(col, CARD_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
    }
    resp.clicked()
}

impl App {
    pub fn team_col(&self, m: usize, side: usize) -> Color32 {
        hex(&self.lib.entries[m].s.colours[side])
    }

    /// Team colour adjusted for legibility on black (lifted toward white if too dark).
    pub fn team_col_light(&self, m: usize, side: usize) -> Color32 {
        let c = self.team_col(m, side);
        if luminance(c) < 0.12 {
            mix(TEXT_PRIMARY, c, 45)
        } else {
            c
        }
    }

    /// Crest textures for native board rendering.
    pub fn crest_ids(&mut self, ctx: &egui::Context, m: usize) -> [Option<egui::TextureId>; 2] {
        [0, 1].map(|side| self.match_crest(ctx, m, side).map(|(t, _)| t.id()))
    }

    /// The crest a match was built with, else the club's own.
    fn match_crest(&mut self, ctx: &egui::Context, m: usize, side: usize) -> Option<(egui::TextureHandle, f32)> {
        let e = self.lib.entries[m].clone();
        if let Some(f) = &e.s.crest_files[side] {
            if let Some(t) = self.raster.crest(&format!("{}#{side}", e.s.id), || e.dir.join(f), self.now) {
                return Some(t);
            }
        }
        self.club_tex(ctx, if side == 0 { &e.s.home } else { &e.s.away }, None)
    }

    /// The scene file of a board for this window: the landscape original on a computer, the phone column in Compact
    /// (and for boards that have only that one).
    pub fn scene_path(&mut self, m: usize, board: &str) -> std::path::PathBuf {
        let dir = self.lib.entries[m].dir.join("boards");
        if self.class != crate::layout::Class::Compact {
            let wide = dir.join(format!("{board}.wide.scene.json"));
            if self.scenes.get(&wide).is_some() {
                return wide;
            }
        }
        dir.join(format!("{board}.scene.json"))
    }

    /// Draw a board natively (vector) at `width`; returns the click response.
    pub fn draw_board(&mut self, ui: &mut Ui, m: usize, board: &str, width: f32, thumb: bool, animate: bool) -> egui::Response {
        self.draw_board_mode(ui, m, board, width, thumb, animate, None)
    }

    /// `series`: `Some((side, slot))` draws the board in `BoardColorMode::CompareSeries`: the colour that `side` was
    /// built with becomes the series colour of `slot` (0 left = A, 1 right = B). `None` keeps the match's own colours.
    pub fn draw_board_mode(&mut self, ui: &mut Ui, m: usize, board: &str, width: f32, thumb: bool, animate: bool, series: Option<(usize, usize)>) -> egui::Response {
        let path = self.scene_path(m, board);
        let sc = match (self.scenes.get(&path), series) {
            (Some(sc), Some((side, slot))) => {
                let k = (path.clone(), slot);
                if !self.series_scenes.contains_key(&k) {
                    let from = self.lib.entries[m].s.colours[side].clone();
                    self.series_scenes.insert(k.clone(), Arc::new(sc.recoloured(&from, matchhub::theme::BoardColorMode::series(slot))));
                }
                self.series_scenes.get(&k).cloned()
            }
            (sc, _) => sc,
        };
        let aspect = sc.as_ref().map(|s| s.h / s.w).unwrap_or(1130.0 / 1600.0);
        // tall portrait boards are cropped to a tile in thumbnails; the viewer shows them whole
        let tile_h = if thumb && aspect > 1.1 { width * 0.95 } else { width * aspect };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, tile_h), Sense::click());
        match sc {
            Some(sc) => {
                let crests = self.crest_ids(ui.ctx(), m);
                let anim = if animate && !self.prefs.reduced_motion { Some((self.now - self.screen_t0) as f32) } else { None };
                let mut tile = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                tile.set_clip_rect(rect.intersect(ui.clip_rect()));
                // portrait boards: crop to the pitch, skipping the header block
                let full = if thumb && aspect > 1.1 {
                    egui::Rect::from_min_size(egui::pos2(rect.min.x, rect.min.y - width * 0.5), Vec2::new(width, width * aspect))
                } else {
                    egui::Rect::from_min_size(rect.min, Vec2::new(width, width * aspect))
                };
                crate::scene::paint(&tile, full, &sc, &crate::scene::PaintOpts { anim, hidden: None, selected: None, thumb, crests });
            }
            None => {
                ui.painter().rect_filled(rect, CARD_RADIUS as f32, BG_SURFACE);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Board unavailable: rebuild this match", body(12.0), TEXT_SECONDARY);
            }
        }
        // rounded mask corners
        let r = CARD_RADIUS as f32;
        ui.painter().rect_stroke(rect, r, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
        press_overlay(ui, &resp, r, true);
        resp
    }

    /// Runs `f` in a column of at most `max_w` points, centred in a computer window (a phone gets the whole width).
    pub fn in_column(&mut self, ui: &mut Ui, max_w: f32, f: impl FnOnce(&mut Self, &mut Ui)) {
        if self.class == crate::layout::Class::Compact || ui.max_rect().width() <= max_w {
            return f(self, ui);
        }
        let r = ui.max_rect();
        let pad = (r.width() - max_w) / 2.0;
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(r.left() + pad, r.top()), egui::pos2(r.right() - pad, r.bottom()))));
        f(self, &mut c);
    }

    /// Sidebar of the computer layouts: brand, the five destinations, and the data status with the weekly update.
    pub fn sidebar(&mut self, ui: &mut Ui, rect: egui::Rect, cur: &Screen, dark: bool) {
        // the sidebar is near-black like the canvas; the active row is the lime pill
        let (fill, line, idle, ink) = (BG_SIDEBAR, BORDER_SUBTLE, SIDEBAR_INK2, SIDEBAR_INK);
        let _ = dark;
        let p = ui.painter();
        p.rect_filled(rect, 0.0, fill);
        p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, line));
        // brand: the mark and the name, on the same 4 grid as the rows below it
        brand_mark(ui, egui::Rect::from_center_size(egui::pos2(rect.left() + 36.0, rect.top() + 44.0), Vec2::splat(32.0)));
        ui.painter().text(egui::pos2(rect.left() + 68.0, rect.top() + 44.0), egui::Align2::LEFT_CENTER, "Data-Hub", head(30.0), ink);
        let section = match cur {
            Screen::Home | Screen::Onboarding => 0,
            Screen::Matches | Screen::Hub(_) | Screen::Opening(_) | Screen::Viewer { .. } | Screen::Report(_) | Screen::Player { .. } => 1,
            Screen::Players(_) if !self.data.scout_on => 1,
            Screen::Bvb => 2,
            Screen::Scout | Screen::ScoutPlayer(_) | Screen::Players(_) => 3,
            Screen::Fantasy => 4,
            Screen::Table | Screen::Team { .. } => 5,
            Screen::Compare => 6,
            Screen::Designer => 7,
            Screen::Creator => 8,
            Screen::Settings => 9,
        };
        let items = [("Home", icon::HOUSE, Screen::Home), ("Matches", icon::SOCCER_BALL, Screen::Matches), ("BVB", icon::SHIELD_STAR, Screen::Bvb), ("Scout", icon::BINOCULARS, Screen::Scout), ("Fantasy", icon::T_SHIRT, Screen::Fantasy), ("Tables", icon::RANKING, Screen::Table), ("Compare", icon::SCALES, Screen::Compare), ("Characters", icon::SMILEY, Screen::Designer), ("Creator", icon::STRATEGY, Screen::Creator), ("Settings", icon::GEAR_SIX, Screen::Settings)];
        // navigation rows: 40 tall with 2 between them, icons in one 20 box, labels on one line
        let mut y = rect.top() + 88.0;
        // the lime pill glides to the row that was chosen
        let pill_y = glide(ui.ctx(), ui.scope_id().with("side_pill"), y + section as f32 * 42.0, ARRIVE);
        let pill = egui::Rect::from_min_size(egui::pos2(rect.left() + 12.0, pill_y), Vec2::new(rect.width() - 24.0, 40.0));
        ui.painter().rect_filled(pill, 20.0, ACCENT);
        for (i, (label, icon, target)) in items.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(rect.left() + 12.0, y), Vec2::new(rect.width() - 24.0, 40.0));
            let resp = ui.interact(r, ui.scope_id().with(("side", i)), Sense::click());
            // black icon and label while the pill is over the row
            let active = (pill_y - y).abs() < 21.0;
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *label));
            let t = hover(ui, &resp);
            if !active && t > 0.0 {
                ui.painter().rect_filled(r, r.height() / 2.0, alpha(BG_CONTROL, (t * 255.0) as u8));
            }
            let c = if active { ON_PRIMARY } else { idle };
            icon::paint(ui.painter(), egui::pos2(r.left() + 25.0, r.center().y), icon, 20.0, active, c);
            let label_col = if active { ON_PRIMARY } else { ink };
            ui.painter().text(egui::pos2(r.left() + 48.0, r.center().y), egui::Align2::LEFT_CENTER, *label, if active { semi(13.0) } else { body(13.0) }, label_col);
            if resp.clicked() && i != section {
                if *target == Screen::Home {
                    self.go_home();
                } else {
                    self.tab(target.clone());
                }
            }
            y += 42.0;
        }
        // data status at the foot of the sidebar
        let foot = egui::Rect::from_min_max(egui::pos2(rect.left() + 16.0, rect.bottom() - 188.0), egui::pos2(rect.right() - 16.0, rect.bottom() - 16.0));
        let mut f = ui.new_child(egui::UiBuilder::new().max_rect(foot).layout(Layout::bottom_up(egui::Align::Min)));
        f.set_width(foot.width());
        let t = self.data.task.lock().unwrap().clone();
        let matches = self.data.catalog.as_ref().map(|c| c.leagues.iter().filter(|l| matchhub::catalog::League::from_slug(&l.slug).map(|x| x.top5() || x == matchhub::catalog::League::ChampionsLeague).unwrap_or(false)).map(|l| l.matches.len()).sum::<usize>()).unwrap_or(0);
        let season = self.data.catalog.as_ref().map(|c| c.season.clone()).unwrap_or_default();
        let last = self.last_weekly().map(|d| d.format("%a %-d %b").to_string());
        let due = self.weekly_due();
        // bottom_up: the last line is added first
        f.label(RichText::new(if matches > 0 { format!("{matches} league data matches · {season}") } else { "No league data yet".to_string() }).font(body(12.0)).color(idle));
        if t.running {
            f.add_space(4.0);
            f.add(egui::ProgressBar::new(if t.total > 0 { t.done as f32 / t.total as f32 } else { 0.0 }).fill(accent()).desired_height(6.0));
            f.add(egui::Label::new(RichText::new(if t.label.is_empty() { "Working…".to_string() } else { t.label.clone() }).font(body(12.0)).color(idle)).truncate());
            f.label(RichText::new("Pulling matches").font(bold(12.0)).color(accent()));
        } else if due {
            // the pull itself lives on Home only; the sidebar just says it is due
            f.add_space(4.0);
            f.label(RichText::new("Pull the weekend matches from Home").font(body(12.0)).color(ink));
            f.label(RichText::new("New weekend results").font(bold(12.0)).color(accent()));
        } else if let Some(l) = last {
            f.add_space(4.0);
            f.label(RichText::new(format!("Last pull {l}")).font(body(12.0)).color(idle));
        }
    }

    /// Bottom navigation for top-level destinations: a floating charcoal pill bar; the active
    /// destination is an elongated lime pill with black icon and label, the rest are grey.
    pub fn bottom_nav(&mut self, ui: &mut Ui, rect: egui::Rect, cur: &Screen, dark: bool) {
        let _ = dark;
        let pill = egui::Rect::from_min_max(egui::pos2(rect.left() + 14.0, rect.top() + 8.0), egui::pos2(rect.right() - 14.0, rect.bottom() - 6.0));
        let p = ui.painter();
        p.rect_filled(pill, pill.height() / 2.0, BG_CONTROL);
        p.rect_stroke(pill, pill.height() / 2.0, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
        let items = [("Home", icon::HOUSE, Screen::Home), ("Matches", icon::SOCCER_BALL, Screen::Matches), ("BVB", icon::SHIELD_STAR, Screen::Bvb), ("Fantasy", icon::T_SHIRT, Screen::Fantasy), ("Tables", icon::RANKING, Screen::Table), ("Compare", icon::SCALES, Screen::Compare), ("Settings", icon::GEAR_SIX, Screen::Settings)];
        // the active destination is wider than the rest, so its lime segment is an elongated pill
        let units: f32 = items.iter().map(|(_, _, t)| if cur == t { 1.55 } else { 1.0 }).sum();
        let unit = pill.width() / units;
        let mut x = pill.left();
        for (i, (label, icon, target)) in items.iter().enumerate() {
            let w = unit * if cur == target { 1.55 } else { 1.0 };
            let r = egui::Rect::from_min_size(egui::pos2(x, pill.top()), Vec2::new(w, pill.height()));
            x += w;
            let resp = ui.interact(r, ui.scope_id().with(("nav", i)), Sense::click());
            let active = cur == target;
            if active {
                let a = r.shrink2(Vec2::new(3.0, 6.0));
                ui.painter().rect_filled(a, a.height() / 2.0, ACCENT);
            } else if resp.is_pointer_button_down_on() {
                let a = r.shrink2(Vec2::new(3.0, 6.0));
                ui.painter().rect_filled(a, a.height() / 2.0, BG_HOVER);
            }
            let c = if active { ON_PRIMARY } else { TEXT_SECONDARY };
            let cy = r.center().y - 9.0;
            icon::paint(ui.painter(), egui::pos2(r.center().x, cy), icon, 23.0, active, c);
            ui.painter().text(egui::pos2(r.center().x, r.bottom() - 15.0), egui::Align2::CENTER_CENTER, *label, egui::FontId::new(if rect.width() < 460.0 { 10.0 } else { 11.0 }, if active { egui::FontFamily::Name("semibold".into()) } else { egui::FontFamily::Proportional }), c);
            if resp.clicked() && !active {
                self.tab(target.clone());
            }
        }
    }

    /// Hub card for one board: charcoal card, a top-cropped live preview (no illegible small print),
    /// the board title and a one-line scope badge. Tap opens the viewer.
    pub fn board_card(&mut self, ui: &mut Ui, m: usize, board: &str, width: f32, title: &str, badge: &str) -> egui::Response {
        let preview_h = width * 0.66;
        let card_h = preview_h + 12.0 + card_text_h();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, card_h), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        // a card outside the window costs nothing: neither its file nor its drawing
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        ui.painter().rect_filled(rect, CARD_RADIUS as f32, BG_SURFACE);
        let inner = egui::Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(width - 16.0, preview_h));
        let dir = self.lib.entries[m].dir.join("boards");
        let ctx = ui.ctx().clone();
        // the landscape original on a computer, the phone column where there is only that
        let wide = if self.class != crate::layout::Class::Compact { self.scenes.soon(&dir.join(format!("{board}.wide.scene.json")), &ctx) } else { Some(None) };
        let sc = match wide {
            Some(None) => self.scenes.soon(&dir.join(format!("{board}.scene.json")), &ctx),
            other => other,
        };
        let Some(sc) = sc else {
            ui.painter().rect_filled(inner, 16.0, BG_BASE);
            ui.painter().galley(egui::pos2(rect.left() + 14.0, inner.bottom() + 10.0), one_line(ui, title, semi(13.0), TEXT_PRIMARY, width - 28.0), TEXT_PRIMARY);
            return resp;
        };
        match sc {
            Some(sc) => {
                let crests = self.crest_ids(ui.ctx(), m);
                // start the crop below the intro (headline, subtitle, divider) so the data fills the preview
                let skip = sc.prims.iter().find_map(|p| match p {
                    matchhub::render::svg::Prim::R { y, h, .. } if (*h - 3.0).abs() < 0.01 => Some(*y + 18.0),
                    _ => None,
                }).unwrap_or(0.0);
                // a landscape board: its pitches fill the preview, a board without one starts under its header
                let (scale, from, seen) = if sc.w > 1000.0 {
                    let pitch = sc.regions.iter().map(|r| egui::Rect::from_min_size(egui::pos2(r[0], r[1]), Vec2::new(r[2], r[3]))).reduce(|a, b| a.union(b));
                    match pitch.map(|p| p.expand(14.0)) {
                        Some(p) => {
                            // shots and box entries happen at the top end: come close to it; elsewhere the whole pitch shows
                            let near = sc.regions.len() == 1 && (board.contains("shot_map") || board.contains("box_entries"));
                            let k = if near { inner.width() / p.width() } else { (inner.width() / p.width()).min(inner.height() / p.height()) };
                            let at = egui::pos2(inner.center().x - p.width() * k / 2.0, if near { inner.top() } else { inner.center().y - p.height() * k / 2.0 });
                            (k, egui::pos2(at.x - p.left() * k, at.y - p.top() * k), egui::Rect::from_min_size(at, p.size() * k).intersect(inner))
                        }
                        None => (inner.width() / sc.w, inner.min - Vec2::new(0.0, 150.0 * inner.width() / sc.w), inner),
                    }
                } else {
                    (inner.width() / sc.w, inner.min - Vec2::new(0.0, skip * inner.width() / sc.w), inner)
                };
                let full = egui::Rect::from_min_size(from, Vec2::new(sc.w, sc.h) * scale);
                ui.painter().rect_filled(inner, 16.0, BG_BASE);
                let mut tile = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                tile.set_clip_rect(seen.intersect(ui.clip_rect()));
                // preview crop is rounded by painting a card-coloured frame over its corners
                crate::scene::paint(&tile, full, &sc, &crate::scene::PaintOpts { anim: None, hidden: None, selected: None, thumb: true, crests });
                ui.painter().rect_stroke(inner, 16.0, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
            }
            None => {
                ui.painter().rect_filled(inner, 16.0, BG_BASE);
                ui.painter().text(inner.center(), egui::Align2::CENTER_CENTER, "Rebuild this match", body(12.0), TEXT_SECONDARY);
            }
        }
        let tx = rect.left() + 14.0;
        let maxw = width - 28.0;
        // both lines stay on one line each: a longer text ends in an ellipsis
        let title_g = one_line(ui, title, semi(13.0), TEXT_PRIMARY, maxw);
        // per-board provenance: which feeds the numbers on this board come from
        let srcs = self.lib.entries.get(m).and_then(|e| e.s.boards.iter().find(|b| b.id == board)).map(|b| b.sources.join(" + ")).unwrap_or_default();
        let badge_g = one_line(ui, badge, body(12.0), TEXT_SECONDARY, maxw);
        ui.painter().galley(egui::pos2(tx, inner.bottom() + 10.0), title_g, TEXT_PRIMARY);
        ui.painter().galley(egui::pos2(tx, rect.bottom() - 10.0 - badge_g.size().y), badge_g, TEXT_SECONDARY);
        press_overlay(ui, &resp, CARD_RADIUS as f32, true);
        if srcs.is_empty() { resp } else { resp.on_hover_text(format!("Figures from {srcs}")) }
    }

    /// The "Player cards" entry in the Players section: same card shape, halftone motif instead of a preview.
    pub fn players_card(&mut self, ui: &mut Ui, _m: usize, width: f32, n: usize) -> egui::Response {
        let preview_h = width * 0.66;
        let card_h = preview_h + 12.0 + card_text_h();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, card_h), Sense::click());
        ui.painter().rect_filled(rect, CARD_RADIUS as f32, BG_SURFACE);
        let inner = egui::Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(width - 16.0, preview_h));
        ui.painter().rect_filled(inner, 16.0, BG_BASE);
        let p = ui.painter().with_clip_rect(inner);
        let c = inner.center();
        let step = 9.0;
        for iy in -8..=8 {
            for ix in -10..=10 {
                let x = ix as f32 * step + if iy % 2 == 0 { 0.0 } else { step / 2.0 };
                let y = iy as f32 * step * 0.87;
                let d = ((x * x + y * y).sqrt() / 70.0).min(1.0);
                let r = (1.0 - d) * step * 0.42;
                if r > 0.5 {
                    p.circle_filled(egui::pos2(c.x + x, c.y + y), r, Color32::from_rgba_unmultiplied(accent().r(), accent().g(), accent().b(), ((1.0 - d) * 200.0) as u8));
                }
            }
        }
        p.text(c, egui::Align2::CENTER_CENTER, n.to_string(), fig(34.0), TEXT_PRIMARY);
        let tx = rect.left() + 14.0;
        ui.painter().text(egui::pos2(tx, inner.bottom() + 10.0), egui::Align2::LEFT_TOP, "Player cards", semi(13.0), TEXT_PRIMARY);
        ui.painter().text(egui::pos2(tx, rect.bottom() - 10.0), egui::Align2::LEFT_BOTTOM, "Every player in the match", body(12.0), accent());
        press_overlay(ui, &resp, CARD_RADIUS as f32, true);
        resp
    }

    /// "Paste" pill (48dp) for link and token fields. Returns the clipboard text when tapped.
    /// On desktop the text fields already take Ctrl+V, so the pill only explains that.
    pub fn paste_pill(&mut self, ui: &mut Ui) -> Option<String> {
        // a computer has Ctrl/Cmd+V in the field itself
        if !cfg!(target_os = "android") {
            return None;
        }
        let btn = egui::Button::new(RichText::new("Paste").font(semi(13.0)).color(TEXT_PRIMARY)).fill(BG_CONTROL).stroke(Stroke::new(1.0, BORDER_SUBTLE)).corner_radius(PILL_RADIUS).min_size(Vec2::new(84.0, 48.0));
        if !ui.add(btn).on_hover_text("Paste from the clipboard").clicked() {
            return None;
        }
        match self.clipboard_text() {
            Some(t) if !t.trim().is_empty() => Some(t),
            _ => {
                self.toast(ui.ctx(), "Clipboard is empty. Copy the link first.");
                None
            }
        }
    }

    /// Club crest: `<data>/crests/<tm id>.png` (downloaded in-app by crest_fetch; the id comes from the club
    /// name through the embedded Reep table) on a silver plate, or the shield fallback when there is none.
    pub fn club_crest(&mut self, ui: &mut Ui, club: &str, size: f32) {
        self.club_crest_in(ui, club, None, size);
    }

    /// A club's fetched crest and how far it has faded in. The name is resolved once, the file is read once.
    pub fn club_tex(&mut self, _ctx: &egui::Context, club: &str, country: Option<&str>) -> Option<(egui::TextureHandle, f32)> {
        let known = self.club_ids.get(club).and_then(|v| v.iter().find(|(c, _)| c.as_deref() == country)).map(|(_, id)| *id);
        let id = known.unwrap_or_else(|| {
            let id = matchhub::crests::tm_id(club, country);
            self.club_ids.entry(club.to_string()).or_default().push((country.map(str::to_string), id));
            id
        })?;
        let root = &self.root;
        self.raster.crest(&format!("club:{id}"), || matchhub::crests::path(&root.join("crests"), id), self.now)
    }

    pub fn club_crest_in(&mut self, ui: &mut Ui, club: &str, country: Option<&str>, size: f32) {
        match self.club_tex(&ui.ctx().clone(), club, country) {
            Some((t, a)) => crest_plate(ui, &t, size, a),
            None => shield(ui, club, size),
        }
    }

    /// A player's portrait, when there is one that is certainly theirs.
    pub fn face_tex(&mut self, id: u64, name: &str) -> Option<(egui::TextureHandle, f32)> {
        let dir = crate::portrait_fetch::dir(&self.root);
        let path = matchhub::portraits::path(&dir, self.faces.find(id, name)?)?;
        self.raster.face(id, || path, self.now)
    }

    /// The round mark of a player: their portrait, or their initials.
    pub fn avatar(&mut self, ui: &Ui, c: egui::Pos2, size: f32, id: u64, name: &str) {
        let face = self.face_tex(id, name);
        avatar_disc(ui.painter(), c, size / 2.0, name, face.as_ref(), Stroke::new(1.0, BORDER_SUBTLE), TEXT_SECONDARY);
    }

    /// Drop cached crest textures (after the crest folder changed).
    pub fn forget_crests(&mut self) {
        self.raster.forget_crests();
    }

    pub fn crest(&mut self, ui: &mut Ui, m: usize, side: usize, size: f32) {
        match self.match_crest(&ui.ctx().clone(), m, side) {
            Some((t, a)) => crest_plate(ui, &t, size, a),
            None => {
                let e = self.lib.entries[m].clone();
                shield(ui, if side == 0 { &e.s.home } else { &e.s.away }, size);
            }
        }
    }

    /// Board-style header: crests, names in team colours, score, scope label and split rule.
    pub fn match_header(&mut self, ui: &mut Ui, m: usize, scope: &str) {
        let entry = self.lib.entries[m].clone();
        let s = &entry.s;
        // the club colours of the boards under it
        let (hc, ac) = (hex(&s.colours[0]), hex(&s.colours[1]));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let w = ui.available_width();
            // names shrink to fit the side (full -> short -> code) so the row never widens the screen
            let chars = (((w * 0.38 - 44.0) / (bold(13.0).size * 0.72)).floor() as usize).clamp(3, 12);
            ui.allocate_ui_with_layout(Vec2::new(w * 0.38, 40.0), Layout::right_to_left(Align::Center), |ui| {
                self.crest(ui, m, 0, 30.0);
                ui.label(RichText::new(fit_name(&s.home, &s.home_short, chars)).font(bold(13.0)).color(TEXT_PRIMARY));
                dot8(ui, hc);
            });
            ui.allocate_ui_with_layout(Vec2::new(w * 0.2, 40.0), Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                ui.label(RichText::new(format!("{}–{}", s.score[0], s.score[1])).font(head(30.0)).color(TEXT_PRIMARY));
            });
            ui.allocate_ui_with_layout(Vec2::new(w * 0.38, 40.0), Layout::left_to_right(Align::Center), |ui| {
                self.crest(ui, m, 1, 30.0);
                dot8(ui, ac);
                ui.label(RichText::new(fit_name(&s.away, &s.away_short, chars)).font(bold(13.0)).color(TEXT_PRIMARY));
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(scope).font(bold(12.0)).color(TEXT_SECONDARY));
            ui.label(RichText::new(format!("{} · {}", s.competition, s.date)).font(body(12.0)).color(TEXT_SECONDARY));
        });
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), Sense::hover());
        ui.painter().rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(r.center().x, r.max.y)), 0.0, hc);
        ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.center().x, r.min.y), r.max), 0.0, ac);
    }

    /// Momentum strip summarising the match spikes.
    pub fn momentum_strip(&self, ui: &mut Ui, m: usize, h: f32) {
        let s = &self.lib.entries[m].s;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CARD_RADIUS as f32, BG_SURFACE);
        let n = s.momentum[0].len().max(2);
        let mx = s.momentum[0].iter().chain(&s.momentum[1]).cloned().fold(0.01f32, f32::max);
        let mid = rect.center().y;
        let x = |i: usize| rect.left() + 6.0 + i as f32 / (n - 1) as f32 * (rect.width() - 12.0);
        // club colours, as on the Match momentum board: home above the midline, away below
        let cols = [self.team_col(m, 0), self.team_col(m, 1)];
        for (k, sgn) in [(0usize, -1.0f32), (1, 1.0)] {
            let col = cols[k];
            let mut pts = vec![egui::pos2(x(0), mid)];
            for (i, v) in s.momentum[k].iter().enumerate() {
                pts.push(egui::pos2(x(i), mid + sgn * v / mx * (h / 2.0 - 6.0)));
            }
            pts.push(egui::pos2(x(n - 1), mid));
            // filled area: split into one quad per step (a concave outline cannot be a convex polygon)
            let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 190);
            let mut mesh = egui::Mesh::default();
            for w in pts.windows(2) {
                let base = mesh.vertices.len() as u32;
                for q in [egui::pos2(w[0].x, mid), w[0], egui::pos2(w[1].x, mid), w[1]] {
                    mesh.colored_vertex(q, fill);
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 3, base + 2);
            }
            p.add(egui::Shape::mesh(mesh));
            p.add(egui::Shape::line(pts, Stroke::new(1.5, col)));
        }
        p.line_segment([egui::pos2(rect.left() + 6.0, mid), egui::pos2(rect.right() - 6.0, mid)], Stroke::new(1.0, BORDER_SUBTLE));
        for (side, minute, _) in &s.goals {
            let i = (*minute as usize).min(n - 1);
            let c = hex(&s.colours[*side]);
            p.circle(egui::pos2(x(i), mid), 5.0, c, Stroke::new(1.5, TEXT_PRIMARY));
        }
        let label = if rect.width() < 360.0 * text_scale_pct() as f32 / 100.0 { "Momentum" } else { "Momentum · home above, away below" };
        p.text(rect.left_top() + Vec2::new(8.0, 6.0), egui::Align2::LEFT_TOP, label, body(12.0), TEXT_SECONDARY);
    }

    pub fn build_status(&self, ui: &mut Ui, dark: bool) {
        let st = self.build.lock().unwrap().clone();
        if !st.running && (st.step.is_empty() || st.step == "done") {
            return;
        }
        card(dark).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(if st.running { "Building" } else if st.step == "done" { "Saved match" } else { "Last build" }).font(bold(13.0)).color(if st.running { accent() } else { sub() }));
                ui.label(RichText::new(step_text(&st.step, &st.detail)).font(body(13.0)).color(if dark { TEXT_PRIMARY } else { BG_BASE }));
            });
            if st.running && ui.add(egui::Button::new(RichText::new("Cancel").font(semi(13.0)).color(if dark { TEXT_PRIMARY } else { BG_BASE })).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, if dark { TEXT_PRIMARY } else { BG_BASE })).corner_radius(CONTROL_RADIUS).min_size(Vec2::new(96.0, 48.0))).clicked() {
                matchhub::cancel::request();
            }
            let cur = STEPS.iter().position(|s| *s == st.step).unwrap_or(if st.step == "done" { STEPS.len() } else { 0 });
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
            let p = ui.painter();
            let n = STEPS.len();
            for (i, name) in STEPS.iter().enumerate() {
                let x = rect.left() + 14.0 + i as f32 / (n - 1) as f32 * (rect.width() - 28.0);
                let done = i < cur || st.step == "done";
                let active = i == cur && st.running;
                let c = if done { accent() } else if active { accent() } else { LIGHT_BORDER };
                if i + 1 < n {
                    let x2 = rect.left() + 14.0 + (i + 1) as f32 / (n - 1) as f32 * (rect.width() - 28.0);
                    p.line_segment([egui::pos2(x, rect.top() + 12.0), egui::pos2(x2, rect.top() + 12.0)], Stroke::new(3.0, if done { accent() } else { LIGHT_BORDER }));
                }
                p.circle_filled(egui::pos2(x, rect.top() + 12.0), if active { 8.0 } else { 6.0 }, c);
                // captions only when they fit: at narrow widths or large text the headline names the step
                if rect.width() / n as f32 >= 62.0 * text_scale_pct() as f32 / 100.0 {
                    p.text(egui::pos2(x, rect.top() + 34.0), egui::Align2::CENTER_CENTER, *name, body(12.0), if dark { TEXT_SECONDARY } else { LIGHT_TEXT2 });
                }
            }
            if st.running {
                ui.add(egui::ProgressBar::new(st.frac).fill(accent()).desired_height(6.0));
            }
        });
    }

    /// Match card used on home and the match list: a ticket (see `ticket`) of `width` plus 42.
    pub fn match_card(&mut self, ui: &mut Ui, m: usize, width: f32) -> bool {
        self.match_card_kind(ui, m, width, false)
    }

    /// The featured match card: lime fill, black text (the newest built match on Home).
    pub fn match_card_featured(&mut self, ui: &mut Ui, m: usize, width: f32) -> bool {
        self.match_card_kind(ui, m, width, true)
    }

    fn match_card_kind(&mut self, ui: &mut Ui, m: usize, width: f32, featured: bool) -> bool {
        let e = self.lib.entries[m].clone();
        let crests = self.crest_ids(&ui.ctx().clone(), m);
        // competition and date where both fit in the middle of the strip, else the date alone, whole
        let day = chrono::NaiveDate::parse_from_str(&e.s.date, "%Y-%m-%d").map(|d| d.format("%-d %b %Y").to_string()).unwrap_or_else(|_| e.s.date.clone());
        let both = if e.s.competition.is_empty() { day.clone() } else { format!("{} · {day}", e.s.competition) };
        let fits = ui.painter().layout_no_wrap(both.clone(), semi(10.5), TEXT_PRIMARY).size().x <= (width + 42.0) * 0.40 - 12.0;
        let over = if fits { both } else { day };
        let t = Ticket {
            home: &e.s.home,
            away: &e.s.away,
            crests,
            score: Some([e.s.score[0] as u32, e.s.score[1] as u32]),
            over: &over,
            left: ("npxG", format!("{:.2}–{:.2}", e.s.npxg[0], e.s.npxg[1])),
            right: ("xPts", format!("{:.1}–{:.1}", e.s.xpts[0], e.s.xpts[1])),
            tone: if featured { Tone::Lime } else { Tone::Charcoal },
            progress: None,
        };
        ticket(ui, width + 42.0, &t).clicked()
    }

    /// Crest textures of two clubs, for a ticket.
    pub fn club_crests(&mut self, ctx: &egui::Context, home: &str, away: &str) -> [Option<egui::TextureId>; 2] {
        [home, away].map(|c| self.club_tex(ctx, c, None).map(|(t, _)| t.id()))
    }
}

/// One match as a ticket: both crests with their club names under them and a VS disc between, over a strip
/// with the score in the middle and a fact on each side.
pub struct Ticket<'a> {
    pub home: &'a str,
    pub away: &'a str,
    pub crests: [Option<egui::TextureId>; 2],
    /// None for a fixture that has not been played.
    pub score: Option<[u32; 2]>,
    /// Competition and date, or the kickoff: the small line under the score.
    pub over: &'a str,
    pub left: (&'a str, String),
    pub right: (&'a str, String),
    pub tone: Tone,
    /// A running build: its share done and what it is doing, shown instead of the small line.
    pub progress: Option<(f32, String)>,
}

/// A club name on two lines, the way a ticket prints it: the last word drops to the quieter second line.
fn name_lines(name: &str) -> (String, String) {
    match name.trim().rsplit_once(' ') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (name.trim().to_string(), String::new()),
    }
}

pub fn ticket(ui: &mut Ui, width: f32, t: &Ticket) -> egui::Response {
    let k = text_scale_pct() as f32 / 100.0;
    let crest = 48.0;
    let seam = 16.0 + crest + 6.0 + 38.0 * k + 12.0;
    let strip_h = 64.0 * k + TICKET_DIP;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, seam + strip_h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} v {}", t.home, t.away)));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    // a ticket rises two points under the pointer
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let lift = hover(ui, &resp);
    let rect = rect.translate(Vec2::new(0.0, if resp.is_pointer_button_down_on() { 0.0 } else { -3.0 * lift }));
    let [top, low] = ticket_body(ui.painter(), rect, seam, t.tone, lift > 0.5);
    let (ink, quiet) = (t.tone.ink(), t.tone.quiet());
    let centred = |ui: &Ui, g: std::sync::Arc<egui::Galley>, x: f32, y: f32| {
        let at = egui::pos2(x - g.size().x / 2.0, y - g.size().y / 2.0);
        ui.painter().galley(at, g, ink);
    };
    // the clubs: a third of the plate each, the disc in the middle
    let side_w = (width - 44.0) / 2.0 - 10.0;
    for (side, name) in [t.home, t.away].into_iter().enumerate() {
        let x = if side == 0 { rect.left() + 8.0 + side_w / 2.0 } else { rect.right() - 8.0 - side_w / 2.0 };
        let cr = egui::Rect::from_center_size(egui::pos2(x, top.top() + 16.0 + crest / 2.0), Vec2::splat(crest));
        match t.crests[side] {
            Some(tex) => {
                if t.tone == Tone::Charcoal {
                    ui.painter().circle_filled(cr.center(), crest / 2.0, SILVER);
                }
                let r = if t.tone == Tone::Charcoal { cr.shrink(crest * CREST_INSET) } else { cr };
                ui.painter().image(tex, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), NO_TINT);
            }
            None => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(cr));
                shield(&mut c, name, crest);
            }
        }
        let (a, b) = name_lines(name);
        let y = cr.bottom() + 6.0 + 10.0 * k;
        if b.is_empty() {
            centred(ui, one_line(ui, &a, head(19.0), ink, side_w), x, y + 5.0 * k);
        } else {
            centred(ui, one_line(ui, &a, head(18.0), ink, side_w), x, y);
            centred(ui, one_line(ui, &b, head(18.0), quiet, side_w), x, y + 18.0 * k);
        }
    }
    let disc = egui::pos2(rect.center().x, top.center().y);
    ui.painter().circle_filled(disc, 18.0, BG_BASE);
    ui.painter().text(disc, egui::Align2::CENTER_CENTER, "VS", fig(15.0), TEXT_PRIMARY);
    // the strip: score and its small line in the middle, a fact on each side
    let quiet = t.tone.strip_quiet();
    let mid_y = low.top() + 32.0 * k;
    let mid_w = width * 0.40 - 12.0;
    let (line, line_col) = match &t.progress {
        Some((_, what)) => (what.as_str(), ink),
        None => (t.over, quiet),
    };
    match t.score {
        Some([h, a]) => {
            // the beaten side's figure is the quieter one
            let mut job = egui::text::LayoutJob::default();
            for (txt, col) in [(h.to_string(), if h < a { quiet } else { ink }), (":".to_string(), quiet), (a.to_string(), if a < h { quiet } else { ink })] {
                job.append(&txt, 0.0, egui::TextFormat::simple(head(34.0), col));
            }
            let g = ui.painter().layout_job(job);
            centred(ui, g, rect.center().x, mid_y - 9.0 * k);
        }
        None => centred(ui, ui.painter().layout_no_wrap("NEXT".into(), head(26.0), ink), rect.center().x, mid_y - 9.0 * k),
    }
    centred(ui, one_line(ui, line, semi(10.5), line_col, mid_w), rect.center().x, mid_y + 16.0 * k);
    let fact_w = width * 0.30 - 14.0;
    for (left, (label, value)) in [(true, &t.left), (false, &t.right)] {
        let x = if left { rect.left() + 10.0 + fact_w / 2.0 } else { rect.right() - 10.0 - fact_w / 2.0 };
        if value.is_empty() {
            // two lines only when one is too narrow for the words
            let whole = ui.painter().layout_no_wrap(label.to_string(), fig(14.5), ink).size().x <= fact_w;
            match if whole { (label.to_string(), String::new()) } else { name_lines(label) } {
                (a, b) if b.is_empty() => centred(ui, one_line(ui, &a, fig(14.5), ink, fact_w), x, mid_y),
                (a, b) => {
                    centred(ui, one_line(ui, &a, fig(14.5), ink, fact_w), x, mid_y - 8.0 * k);
                    centred(ui, one_line(ui, &b, fig(14.5), quiet, fact_w), x, mid_y + 9.0 * k);
                }
            }
        } else {
            centred(ui, one_line(ui, value, fig(14.5), ink, fact_w), x, mid_y - 8.0 * k);
            centred(ui, one_line(ui, label, semi(10.5), quiet, fact_w), x, mid_y + 11.0 * k);
        }
        // a dashed rule between the fact and the score, like a perforation
        let rx = if left { rect.left() + width * 0.30 } else { rect.right() - width * 0.30 };
        ui.painter().extend(egui::Shape::dashed_line(&[egui::pos2(rx, low.top() + 12.0), egui::pos2(rx, low.bottom() - TICKET_DIP - 12.0)], Stroke::new(1.0, mix(ink, t.tone.strip(), 26)), 3.0, 3.0));
    }
    if let Some((f, _)) = &t.progress {
        let y = low.bottom() - TICKET_DIP - 5.0;
        let (a, b) = (rect.left() + 24.0, rect.right() - 24.0);
        ui.painter().line_segment([egui::pos2(a, y), egui::pos2(b, y)], Stroke::new(3.0, mix(ink, t.tone.strip(), 26)));
        ui.painter().line_segment([egui::pos2(a, y), egui::pos2(a + (b - a) * f.clamp(0.0, 1.0), y)], Stroke::new(3.0, if t.tone == Tone::Charcoal { ACCENT } else { ink }));
    }
    resp
}

/// Height of the title + badge block under a hub card preview; grows with the text size.
fn card_text_h() -> f32 {
    (14.0 + 12.0) * text_scale_pct() as f32 / 100.0 * 1.35 + 28.0
}

/// A galley that is never wider than `max_w`: the text is cut with an ellipsis instead of wrapping.
fn one_line(ui: &Ui, text: &str, font: egui::FontId, col: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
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

/// What the progress card says: fetching, parsing, ..., saved.
pub fn step_text(step: &str, detail: &str) -> String {
    let d = detail.to_lowercase();
    match step {
        "ingest" if d.contains("built-in browser") => "Opening the page in the built-in browser…".into(),
        "ingest" if d.starts_with("browser:") => format!("Built-in browser · {}", detail.trim_start_matches("browser:").trim()),
        "ingest" if d.contains("relay") => "Checking the relay for this match…".into(),
        "ingest" if d.contains("fetching") => "Fetching page…".into(),
        "ingest" if d.starts_with("blocked") => "Blocked: asking the GitHub scraper…".into(),
        "ingest" if d.starts_with("waiting") => format!("Waiting for the GitHub scraper · {}", detail.rsplit('·').next().unwrap_or("").trim()),
        "ingest" => "Parsing events…".into(),
        "enrich" => "Adding colours, crests and ages…".into(),
        "model" => "Fitting the models…".into(),
        "derive" => "Computing metrics…".into(),
        "render" => "Drawing boards…".into(),
        "report" => "Writing the report…".into(),
        "done" => "Open it from Latest built matches".into(),
        "download" => format!("Downloading match · {detail}"),
        "queued" => "Starting…".into(),
        other => other.to_string(),
    }
}

pub fn boards_by_section(e: &Entry) -> Vec<(String, Vec<library::BoardMeta>)> {
    let order = ["Chances and goals", "Creation and progression", "Territory and defence", "Match state and simulation", "Context", "Players"];
    order
        .iter()
        .map(|sec| (sec.to_string(), e.s.boards.iter().filter(|b| b.section == *sec && !b.id.starts_with("31_") && !b.empty).cloned().collect::<Vec<_>>()))
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// Variants of a board family for the scope switcher: (label, board id, enabled).
pub fn scope_variants(e: &Entry, id: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let ids: Vec<&String> = e.s.boards.iter().map(|b| &b.id).collect();
    if id.starts_with("10_pass_network_") {
        let half = if id.ends_with("_h2") { "h2" } else { "h1" };
        let side = if id.contains("_home_") { "home" } else { "away" };
        for s in ["home", "away"] {
            let cand = format!("10_pass_network_{s}_{half}");
            if ids.iter().any(|x| **x == cand) {
                out.push(((if s == "home" { e.s.home.clone() } else { e.s.away.clone() }), cand));
            }
        }
        for h in ["h1", "h2"] {
            out.push((if h == "h1" { "1st half".into() } else { "2nd half".into() }, format!("10_pass_network_{side}_{h}")));
        }
        return out;
    }
    let base = id.trim_end_matches("_home").trim_end_matches("_away");
    if base != id {
        for s in ["home", "away"] {
            let cand = format!("{base}_{s}");
            if ids.iter().any(|x| **x == cand) {
                out.push(((if s == "home" { e.s.home.clone() } else { e.s.away.clone() }), cand));
            }
        }
    } else {
        out.push(("Full match".into(), id.to_string()));
    }
    out
}

pub fn style_ref() -> &'static str {
    style::DISPLAY
}

/// Crests are drawn far smaller than their files: mipmaps keep the edges smooth.
pub const CREST_TEX: egui::TextureOptions = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
/// Space between a crest and the edge of its disc, as a share of the disc.
const CREST_INSET: f32 = 0.08;
/// Longest side of a crest texture.
const CREST_PX: u32 = 256;

/// A crest file as a square texture. The files have their own proportions and empty margins, so the margins go and
/// the mark is centred, unstretched, on a square whose inscribed circle just holds it: it then fits a round plate
/// whatever its shape.
pub fn crest_image(img: &image::RgbaImage) -> egui::ColorImage {
    let seen = |p: &image::Rgba<u8>| p[3] > 16;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, _) in img.enumerate_pixels().filter(|(_, _, p)| seen(p)) {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 > x1 {
        return egui::ColorImage::filled([1, 1], Color32::TRANSPARENT);
    }
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let r = img.enumerate_pixels().filter(|(_, _, p)| seen(p)).map(|(x, y, _)| (x as f32 - cx).hypot(y as f32 - cy)).fold(0.0, f32::max);
    let side = (2.0 * r).ceil() as u32 + 2;
    // premultiplied before scaling, so transparent pixels do not bleed their colour into the edge
    let mut sq = image::RgbaImage::new(side, side);
    let (ox, oy) = ((side as f32 / 2.0 - 0.5 - cx).round() as i64, (side as f32 / 2.0 - 0.5 - cy).round() as i64);
    for (x, y, p) in img.enumerate_pixels().filter(|(_, _, p)| p[3] > 0) {
        let (tx, ty) = (x as i64 + ox, y as i64 + oy);
        if tx >= 0 && ty >= 0 && tx < side as i64 && ty < side as i64 {
            let m = |c: u8| ((c as u32 * p[3] as u32 + 127) / 255) as u8;
            sq.put_pixel(tx as u32, ty as u32, image::Rgba([m(p[0]), m(p[1]), m(p[2]), p[3]]));
        }
    }
    if side > CREST_PX {
        sq = image::imageops::resize(&sq, CREST_PX, CREST_PX, image::imageops::FilterType::Triangle);
    }
    egui::ColorImage::from_rgba_premultiplied([sq.width() as usize, sq.height() as usize], &sq)
}

/// A crest in full colour on a consistent silver disc, so dark crests (Schalke blue, Mainz red)
/// read on the near-black canvas at table size and match-card size alike.
pub fn crest_plate(ui: &mut Ui, tex: &egui::TextureHandle, size: f32, opacity: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, SILVER);
    let inner = rect.shrink(size * CREST_INSET);
    ui.painter().image(tex.id(), inner, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), NO_TINT.gamma_multiply(opacity));
}

/// A portrait cut to a circle at the head, or the initials on a dark disc; `ring` goes around both.
pub fn avatar_disc(p: &egui::Painter, c: egui::Pos2, r: f32, name: &str, face: Option<&(egui::TextureHandle, f32)>, ring: Stroke, col: Color32) {
    let shown = face.map(|f| f.1).unwrap_or(0.0);
    p.circle_filled(c, r, BG_SIDEBAR);
    if shown < 1.0 {
        let ini: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
        p.text(c, egui::Align2::CENTER_CENTER, ini.to_uppercase(), semi(r * 0.67), col.gamma_multiply(1.0 - shown));
    }
    if let Some((t, a)) = face {
        // portraits are upright, and the square under their top edge holds the whole head
        let [w, h] = t.size();
        let k = (w as f32 / h.max(1) as f32).min(1.0);
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, k));
        let sq = egui::Rect::from_center_size(c, Vec2::splat(r * 2.0));
        p.add(egui::epaint::RectShape::filled(sq, r, NO_TINT.gamma_multiply(*a)).with_texture(t.id(), uv));
    }
    p.circle_stroke(c, r, ring);
}

/// Fallback club mark: a charcoal shield with the club's initials on the silver crest plate.
pub fn shield(ui: &mut Ui, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let (l, r, t, b, c) = (rect.left() + size * 0.22, rect.right() - size * 0.22, rect.top() + size * 0.19, rect.bottom() - size * 0.09, rect.center().x);
    let m = rect.top() + size * 0.60;
    let pts = vec![egui::pos2(l, t), egui::pos2(r, t), egui::pos2(r, m), egui::pos2(c, b), egui::pos2(l, m)];
    ui.painter().circle_filled(rect.center(), size / 2.0, SILVER);
    ui.painter().add(egui::Shape::convex_polygon(pts, BG_CONTROL, Stroke::new(1.2, ON_SILVER)));
    let ini: String = name.split_whitespace().filter(|w| w.chars().count() > 2).take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    ui.painter().text(egui::pos2(c, rect.top() + size * 0.46), egui::Align2::CENTER_CENTER, ini, semi(size * 0.30), TEXT_PRIMARY);
}

/// An 8px solid dot in a series colour: the only place a side's colour appears next to its name.
pub fn dot8(ui: &mut Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, col);
}
