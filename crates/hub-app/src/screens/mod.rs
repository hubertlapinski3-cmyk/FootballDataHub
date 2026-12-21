//! The screens of the Data Hub app.

pub mod browse;
mod bvb;
mod hub;
pub use hub::HubData;
mod scout;
mod fantasy;
mod tables;
mod upcoming;
pub use fantasy::FantasyUi;
pub use upcoming::{kickoff_text, kickoff_text_in};
pub use scout::SCOUT_KEY;
mod viewer;
pub use viewer::{reveal_command, ExportKind};

use std::sync::Arc;
use crate::library::{self, Entry};
use crate::style::{self, *};
use crate::{App, Screen};
use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2};

pub const STEPS: [&str; 6] = ["ingest", "enrich", "model", "derive", "render", "report"];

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
        let mut out = [None, None];
        for side in 0..2 {
            let e = &self.lib.entries[m];
            let key = format!("{}#{}", e.s.id, side);
            if !self.crest_tex.contains_key(&key) {
                if let Some(f) = &e.s.crest_files[side] {
                    if let Ok(img) = image::open(e.dir.join(f)) {
                        let img = img.to_rgba8();
                        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
                        let t = ctx.load_texture(&key, ci, egui::TextureOptions::LINEAR);
                        self.crest_tex.insert(key.clone(), t);
                    }
                }
            }
            out[side] = self.crest_tex.get(&key).map(|t| t.id());
            if out[side].is_none() {
                let name = if side == 0 { self.lib.entries[m].s.home.clone() } else { self.lib.entries[m].s.away.clone() };
                out[side] = self.club_tex(ctx, &name, None).map(|t| t.id());
            }
        }
        out
    }

    pub fn scene_path(&self, m: usize, board: &str) -> std::path::PathBuf {
        self.lib.entries[m].dir.join("boards").join(format!("{board}.scene.json"))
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
        // brand: the halftone motif and the name, on the same 4 grid as the rows below it
        halftone(ui, egui::pos2(rect.left() + 36.0, rect.top() + 44.0), 20.0, ACCENT, 0.9);
        ui.painter().text(egui::pos2(rect.left() + 68.0, rect.top() + 44.0), egui::Align2::LEFT_CENTER, "DATA HUB", head(30.0), ink);
        let section = match cur {
            Screen::Home | Screen::Onboarding => 0,
            Screen::Matches | Screen::Hub(_) | Screen::Opening(_) | Screen::Viewer { .. } | Screen::Report(_) | Screen::Players(_) | Screen::Player { .. } => 1,
            Screen::Bvb => 2,
            Screen::Scout | Screen::ScoutPlayer(_) => 3,
            Screen::Fantasy => 4,
            Screen::Table | Screen::Team { .. } => 5,
            Screen::Compare => 6,
            Screen::Settings => 7,
        };
        let items = [("Home", "home", Screen::Home), ("Matches", "list", Screen::Matches), ("BVB", "shield", Screen::Bvb), ("Scout", "scout", Screen::Scout), ("Fantasy", "star", Screen::Fantasy), ("Tables", "grid", Screen::Table), ("Compare", "compare", Screen::Compare), ("Settings", "gear", Screen::Settings)];
        // navigation rows: 40 tall with 2 between them, icons in one 20 box, labels on one line
        let mut y = rect.top() + 88.0;
        for (i, (label, icon, target)) in items.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(rect.left() + 12.0, y), Vec2::new(rect.width() - 24.0, 40.0));
            let resp = ui.interact(r, ui.scope_id().with(("side", i)), Sense::click());
            let active = i == section;
            if active {
                // the active row is a lime pill with black icon and label
                ui.painter().rect_filled(r, r.height() / 2.0, ACCENT);
            } else if resp.hovered() || resp.is_pointer_button_down_on() {
                ui.painter().rect_filled(r, r.height() / 2.0, BG_CONTROL);
            }
            let c = if active { ON_PRIMARY } else { idle };
            crate::screens::browse::draw_icon_col(ui, egui::Rect::from_center_size(egui::pos2(r.left() + 24.0, r.center().y), Vec2::splat(18.0)), icon, c);
            let label_col = if active { ON_PRIMARY } else { ink };
            ui.painter().text(egui::pos2(r.left() + 48.0, r.center().y), egui::Align2::LEFT_CENTER, *label, if active { semi(13.0) } else { body(13.0) }, label_col);
            if resp.clicked() && !active {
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
        let items = [("Home", "home", Screen::Home), ("Matches", "list", Screen::Matches), ("BVB", "shield", Screen::Bvb), ("Fantasy", "star", Screen::Fantasy), ("Tables", "grid", Screen::Table), ("Compare", "compare", Screen::Compare), ("Settings", "gear", Screen::Settings)];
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
            let ir = egui::Rect::from_center_size(egui::pos2(r.center().x, cy), Vec2::splat(22.0));
            crate::screens::browse::draw_icon_col(ui, ir, icon, c);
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
        ui.painter().rect_filled(rect, CARD_RADIUS as f32, BG_SURFACE);
        let inner = egui::Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(width - 16.0, preview_h));
        let sc = self.scenes.get(&self.scene_path(m, board));
        match sc {
            Some(sc) => {
                let crests = self.crest_ids(ui.ctx(), m);
                // start the crop below the intro (headline, subtitle, divider) so the data fills the preview
                let skip = sc.prims.iter().find_map(|p| match p {
                    matchhub::render::svg::Prim::R { y, h, .. } if (*h - 3.0).abs() < 0.01 => Some(*y + 18.0),
                    _ => None,
                }).unwrap_or(0.0);
                let scale = inner.width() / sc.w;
                let full = egui::Rect::from_min_size(egui::pos2(inner.left(), inner.top() - skip * scale), Vec2::new(inner.width(), sc.h * scale));
                let mut tile = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                tile.set_clip_rect(inner.intersect(ui.clip_rect()));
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
        let badge = if srcs.is_empty() { badge.to_string() } else { format!("{badge} · {srcs}") };
        let badge_g = one_line(ui, &badge, body(12.0), accent(), maxw);
        ui.painter().galley(egui::pos2(tx, inner.bottom() + 10.0), title_g, TEXT_PRIMARY);
        ui.painter().galley(egui::pos2(tx, rect.bottom() - 10.0 - badge_g.size().y), badge_g, accent());
        press_overlay(ui, &resp, CARD_RADIUS as f32, true);
        resp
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
        p.text(c, egui::Align2::CENTER_CENTER, n.to_string(), head(34.0), TEXT_PRIMARY);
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

    /// Texture of a club's fetched crest, loaded once.
    pub fn club_tex(&mut self, ctx: &egui::Context, club: &str, country: Option<&str>) -> Option<egui::TextureHandle> {
        let id = matchhub::crests::tm_id(club, country)?;
        let k = format!("club:{id}");
        if !self.crest_tex.contains_key(&k) {
            let img = image::open(matchhub::crests::path(&self.root.join("crests"), id)).ok()?;
            let i = img.to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
            self.crest_tex.insert(k.clone(), ctx.load_texture(&k, ci, egui::TextureOptions::LINEAR));
        }
        self.crest_tex.get(&k).cloned()
    }

    pub fn club_crest_in(&mut self, ui: &mut Ui, club: &str, country: Option<&str>, size: f32) {
        match self.club_tex(&ui.ctx().clone(), club, country) {
            Some(t) => crest_plate(ui, &t, size),
            None => shield(ui, club, size),
        }
    }

    /// Drop cached crest textures (after the crest folder changed).
    pub fn forget_crests(&mut self) {
        self.crest_tex.retain(|k, _| !k.starts_with("club:"));
    }

    pub fn crest(&mut self, ui: &mut Ui, m: usize, side: usize, size: f32) {
        let e = &self.lib.entries[m];
        let name = if side == 0 { e.s.home.clone() } else { e.s.away.clone() };
        let key = format!("{}#{}", e.s.id, side);
        if !self.crest_tex.contains_key(&key) {
            if let Some(f) = &e.s.crest_files[side] {
                if let Ok(img) = image::open(e.dir.join(f)) {
                    let img = img.to_rgba8();
                    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
                    let t = ui.ctx().load_texture(&key, ci, egui::TextureOptions::LINEAR);
                    self.crest_tex.insert(key.clone(), t);
                }
            }
        }
        match self.crest_tex.get(&key).cloned() {
            Some(t) => crest_plate(ui, &t, size),
            None => self.club_crest(ui, &name, size),
        }
    }

    /// Board-style header: crests, names in team colours, score, scope label and split rule.
    pub fn match_header(&mut self, ui: &mut Ui, m: usize, scope: &str) {
        let entry = self.lib.entries[m].clone();
        let s = &entry.s;
        // series by position: A is the left (home) side, B the right (away) side
        let (hc, ac) = (series_a(), series_b());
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

    /// Match card used on home and the match list: ticket card with side notches, crests on silver
    /// plates, condensed uppercase names and the score as the hero figure.
    pub fn match_card(&mut self, ui: &mut Ui, m: usize, width: f32) -> bool {
        self.match_card_kind(ui, m, width, false)
    }

    /// The featured match card: lime fill, black text (the newest built match on Home).
    pub fn match_card_featured(&mut self, ui: &mut Ui, m: usize, width: f32) -> bool {
        self.match_card_kind(ui, m, width, true)
    }

    fn match_card_kind(&mut self, ui: &mut Ui, m: usize, width: f32, featured: bool) -> bool {
        let e = self.lib.entries[m].clone();
        let (ink, quiet) = if featured { (BG_BASE, mix(BG_BASE, ACCENT, 72)) } else { (TEXT_PRIMARY, TEXT_SECONDARY) };
        let frame = egui::Frame::new()
            .fill(if featured { ACCENT } else { BG_SURFACE })
            .corner_radius(CornerRadius::same(CARD_RADIUS))
            .inner_margin(Margin::same(20))
            .stroke(Stroke::new(1.0, if featured { ACCENT } else { BORDER_SUBTLE }));
        let r = frame.show(ui, |ui| ui.vertical(|ui| {
            ui.set_width(width);
            ui.label(RichText::new(format!("{} · {}", if e.s.competition.is_empty() { "Match" } else { &e.s.competition }, e.s.date).to_uppercase()).font(semi(11.0)).color(quiet));
            ui.add_space(10.0);
            // one name per line with the score beside the home one: a long club name truncates
            // instead of widening the card; the black VS disc sits between the two rows
            let name_w = (width - 24.0 - 8.0 - 64.0).max(60.0);
            ui.horizontal(|ui| {
                self.crest(ui, m, 0, 30.0);
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(Vec2::new(name_w, 32.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_max_width(name_w);
                    ui.add(egui::Label::new(RichText::new(e.s.home.to_uppercase()).font(head(24.0)).color(ink)).truncate());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{}–{}", e.s.score[0], e.s.score[1])).font(head(36.0)).color(ink));
                });
            });
            ui.horizontal(|ui| {
                ui.add_space(3.0);
                let (disc, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                ui.painter().circle_filled(disc.center(), 12.0, BG_BASE);
                ui.painter().text(disc.center(), egui::Align2::CENTER_CENTER, "VS", semi(9.0), TEXT_PRIMARY);
            });
            ui.horizontal(|ui| {
                self.crest(ui, m, 1, 30.0);
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(Vec2::new(name_w + 64.0, 32.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_max_width(name_w + 64.0);
                    ui.add(egui::Label::new(RichText::new(e.s.away.to_uppercase()).font(head(24.0)).color(ink)).truncate());
                });
            });
            ui.add_space(10.0);
            // two chips per row on compact widths or large text, three otherwise: never clipped
            let pv = self.ppda_variant();
            let f = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or("–".into());
            let chips = [("npxG", format!("{:.2}–{:.2}", e.s.npxg[0], e.s.npxg[1])), ("PPDA", format!("{}–{}", f(e.s.ppda_for(pv, 0)), f(e.s.ppda_for(pv, 1)))), ("xPts", format!("{:.1}–{:.1}", e.s.xpts[0], e.s.xpts[1]))];
            let chip_w = 128.0 * style::text_scale_pct() as f32 / 100.0;
            let per_row = ((width / chip_w).floor() as usize).clamp(1, 3);
            for row in chips.chunks(per_row) {
                ui.horizontal(|ui| {
                    for (k, v) in row {
                        metric_chip(ui, k, v, lt());
                    }
                });
            }
        }));
        // ticket notches cut into both sides at mid-height
        let rect = r.response.rect;
        for x in [rect.left(), rect.right()] {
            ui.painter().circle_filled(egui::pos2(x, rect.center().y), 10.0, BG_BASE);
        }
        let resp = r.response.interact(Sense::click());
        press_overlay(ui, &resp, CARD_RADIUS as f32, lt());
        resp.clicked()
    }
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
    style::CONDENSED
}

/// A crest in full colour on a consistent silver disc, so dark crests (Schalke blue, Mainz red)
/// read on the near-black canvas at table size and match-card size alike.
pub fn crest_plate(ui: &mut Ui, tex: &egui::TextureHandle, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, SILVER);
    let inner = rect.shrink(size * 0.14);
    ui.painter().image(tex.id(), inner, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), NO_TINT);
}

/// Fallback club mark: a charcoal shield with the club's initials on the silver crest plate.
pub fn shield(ui: &mut Ui, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let (l, r, t, b, c) = (rect.left() + size * 0.12, rect.right() - size * 0.12, rect.top() + size * 0.06, rect.bottom() - size * 0.04, rect.center().x);
    let m = rect.top() + size * 0.58;
    let pts = vec![egui::pos2(l, t), egui::pos2(r, t), egui::pos2(r, m), egui::pos2(c, b), egui::pos2(l, m)];
    ui.painter().circle_filled(rect.center(), size / 2.0, SILVER);
    ui.painter().add(egui::Shape::convex_polygon(pts, BG_CONTROL, Stroke::new(1.2, ON_SILVER)));
    let ini: String = name.split_whitespace().filter(|w| w.chars().count() > 2).take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    ui.painter().text(egui::pos2(c, rect.top() + size * 0.42), egui::Align2::CENTER_CENTER, ini, semi(size * 0.34), TEXT_PRIMARY);
}

/// An 8px solid dot in a series colour: the only place a side's colour appears next to its name.
pub fn dot8(ui: &mut Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, col);
}
