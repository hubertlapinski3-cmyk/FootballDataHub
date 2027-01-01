//! Character designer: the figures of the recap videos, dressed by hand. Saves to `<data>/characters.json`
//! (`matchhub::characters`), which the recap videos and the action creator read.

use super::search::plain;
use super::tables::hex_of;
use super::*;
use crate::figure3d::{self, Mood, Portrait, STYLES, Studio, Style};
use crate::layout::{self, Class};
use egui::{Rect, ScrollArea};
use matchhub::characters::{self, Character, Wearer};
use serde_json::{Map, Value, json};
use std::path::Path;

/// what a chip says, and the expression of the engine behind it
const MOODS: [(&str, &str); 6] = [("Calm", "calm"), ("Happy", "joy"), ("Focused", "focus"), ("Roaring", "roar"), ("Sad", "sad"), ("Smug", "smug")];
const TABS: [&str; 5] = ["Hair", "Beard", "Face", "Extras", "Player"];
/// a little from the side, as in the small pictures
const YAW: f32 = 0.42;
const GAP: f32 = 12.0;
const HISTORY: usize = 60;

pub struct Designer {
    pub all: Vec<Character>,
    pub at: usize,
    pub tab: usize,
    /// 0 the face, 1 the whole man
    pub whole: bool,
    pub yaw: f32,
    pub mood: usize,
    /// what the file holds, and what it held before each change
    saved: Vec<Character>,
    history: Vec<Vec<Character>>,
    studio: Studio,
    tiles: Option<egui::TextureHandle>,
    pub query: String,
    found: (String, Vec<Found>),
    /// the video look of a real player, read by a worker: for this character
    fetching: Option<(String, std::sync::mpsc::Receiver<Map<String, Value>>)>,
    seed: u64,
}

#[derive(Clone)]
struct Found {
    id: String,
    name: String,
    team: String,
}

impl Designer {
    pub fn open(root: &Path) -> Designer {
        let mut all = characters::load(root);
        if all.is_empty() {
            // somebody to start on; written with the first change
            all.push(fresh(&all));
        }
        let saved = all.clone();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Designer { all, at: 0, tab: 0, whole: false, yaw: YAW, mood: 0, saved, history: vec![], studio: Default::default(), tiles: None, query: String::new(), found: Default::default(), fetching: None, seed }
    }

    pub fn error(&self) -> Option<String> {
        self.studio.error()
    }

    fn roll(&mut self, n: usize) -> usize {
        // xorshift64*: good enough to pick a haircut
        self.seed ^= self.seed >> 12;
        self.seed ^= self.seed << 25;
        self.seed ^= self.seed >> 27;
        (self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n.max(1)
    }

    fn random_look(&mut self) -> Map<String, Value> {
        let pick = |d: &mut Self, c: &[Color32]| hex_of(c[d.roll(c.len())]);
        let hair = STYLES.hair[self.roll(STYLES.hair.len())].id.clone();
        let beard = if self.roll(5) < 2 { 0 } else { self.roll(STYLES.beards.len()) };
        let mut l = json!({
            "hair": hair,
            "hairColor": pick(self, &CHAR_HAIRS),
            "beardStyle": STYLES.beards[beard].id,
            "face": STYLES.faces[self.roll(STYLES.faces.len())].id,
            "skin": pick(self, &CHAR_SKINS),
            "eyes": pick(self, &CHAR_EYES),
            "brows": 0.8 + self.roll(7) as f64 * 0.1,
        });
        let part = |d: &mut Self| (d.roll(25) as f64 - 12.0) / 10.0;
        l["build"] = json!({ "eyes": part(self), "eyeSize": part(self), "brow": part(self), "mouth": part(self), "lips": part(self) });
        match self.roll(8) {
            0 => l["hairColor"] = json!(pick(self, &CHAR_DYES)),
            1 => l["hairTips"] = json!(pick(self, &CHAR_DYES)),
            2 => l["glasses"] = json!(true),
            3 => l["headband"] = json!(pick(self, &CHAR_BANDS)),
            _ => {}
        }
        l.as_object().cloned().unwrap_or_default()
    }

    /// Writes every change to disk as soon as the pointer is up, and remembers what was there before.
    fn keep(&mut self, root: &Path) -> std::io::Result<()> {
        if self.all == self.saved {
            return Ok(());
        }
        // typing a name is one change, not one a letter
        let only_name = self.saved.len() == self.all.len() && self.saved.iter().zip(&self.all).all(|(a, b)| a.look == b.look && a.player == b.player && a.id == b.id);
        let again = only_name && self.history.last().is_some_and(|h| h.len() == self.saved.len() && h.iter().zip(&self.saved).all(|(a, b)| a.look == b.look && a.player == b.player && a.id == b.id));
        if !again {
            self.history.push(self.saved.clone());
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
        }
        self.saved = self.all.clone();
        characters::save(root, &self.saved)
    }

    fn undo(&mut self, root: &Path) -> std::io::Result<()> {
        let Some(old) = self.history.pop() else { return Ok(()) };
        self.all = old;
        self.saved = self.all.clone();
        self.at = self.at.min(self.all.len().saturating_sub(1));
        characters::save(root, &self.saved)
    }
}

/// A character to start from.
fn fresh(all: &[Character]) -> Character {
    let id = characters::new_id(all);
    let name = format!("Character {}", id.trim_start_matches('c'));
    let look = json!({ "hair": "quiff", "hairColor": hex_of(CHAR_HAIRS[2]), "beardStyle": "none", "face": "round", "skin": hex_of(CHAR_SKINS[1]), "eyes": hex_of(CHAR_IRIS), "brows": 1.0, "build": {} });
    Character { id, name, look: look.as_object().cloned().unwrap_or_default(), player: None }
}

fn text<'a>(look: &'a Map<String, Value>, key: &str, or: &'a str) -> &'a str {
    look.get(key).and_then(Value::as_str).unwrap_or(or)
}

/// Where the picture of a style is; the first of the lists for a name nobody knows.
fn tile_of(lists: &[&[Style]], id: &str) -> usize {
    lists.iter().flat_map(|l| l.iter()).find(|s| s.id == id).unwrap_or(&lists[0][0]).tile
}

/// One picture of the sheet in `r`.
fn picture(p: &egui::Painter, sheet: Option<&egui::TextureHandle>, r: Rect, tile: usize, radius: u8) {
    let Some(t) = sheet else {
        p.rect_filled(r, radius as f32, BG_CONTROL);
        return;
    };
    let across = figure3d::TILES_ACROSS;
    let down = STYLES.tiles.div_ceil(across) as f32;
    let (x, y, w) = ((tile % across) as f32, (tile / across) as f32, 1.0 / across as f32);
    let uv = Rect::from_min_max(egui::pos2(x * w, y / down), egui::pos2((x + 1.0) * w, (y + 1.0) / down));
    p.add(egui::epaint::RectShape::filled(r, CornerRadius::same(radius), NO_TINT).with_texture(t.id(), uv));
}

fn cut(ui: &Ui, s: &str, font: egui::FontId, col: Color32, w: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_string(), font, col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(w);
    ui.painter().layout_job(job)
}

/// Rows of pictures with their names; the id of the one that was clicked.
fn tile_grid(ui: &mut Ui, sheet: Option<&egui::TextureHandle>, styles: &[&Style], now: &str) -> Option<String> {
    let k = text_scale_pct() as f32 / 100.0;
    let w = ui.available_width();
    let cols = layout::columns(w, 96.0, GAP);
    let cell = layout::column_w(w, cols, GAP);
    let mut hit = None;
    for row in styles.chunks(cols) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, cell + 24.0 * k), Sense::hover());
        for (i, s) in row.iter().enumerate() {
            let c = Rect::from_min_size(egui::pos2(r.left() + i as f32 * (cell + GAP), r.top()), Vec2::new(cell, r.height()));
            let resp = ui.interact(c, ui.scope_id().with(("style", &s.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = s.id == now;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &s.label));
            if !ui.is_rect_visible(c) {
                continue;
            }
            let pic = Rect::from_min_size(c.min, Vec2::splat(cell));
            picture(ui.painter(), sheet, pic, s.tile, CONTROL_RADIUS);
            let t = hover(ui, &resp);
            let line = if on { Stroke::new(3.0, ACCENT) } else { Stroke::new(1.0, mix(TEXT_SECONDARY, BORDER_SUBTLE, (t * 100.0) as u32)) };
            ui.painter().rect_stroke(pic, CONTROL_RADIUS as f32, line, egui::StrokeKind::Inside);
            let col = if on { ACCENT } else { TEXT_SECONDARY };
            let g = cut(ui, &s.label, if on { semi(12.0) } else { body(12.0) }, col, cell);
            ui.painter().galley(egui::pos2(c.center().x - g.size().x / 2.0, pic.bottom() + 4.0), g, col);
            if resp.clicked() {
                hit = Some(s.id.clone());
            }
        }
    }
    hit
}

/// A row of round colours. `none` adds a first one that takes the colour away.
fn swatches(ui: &mut Ui, id: &str, colours: &[Color32], now: Option<Color32>, none: Option<&str>) -> Option<Option<Color32>> {
    let size = 48.0;
    let w = ui.available_width();
    let cols = layout::columns(w, size, 2.0);
    let all: Vec<Option<Color32>> = none.iter().map(|_| None).chain(colours.iter().map(|c| Some(*c))).collect();
    let mut hit = None;
    for (y, row) in all.chunks(cols).enumerate() {
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, size), Sense::hover());
        for (x, c) in row.iter().enumerate() {
            let at = Rect::from_min_size(egui::pos2(r.left() + x as f32 * (size + 2.0), r.top()), Vec2::splat(size));
            let resp = ui.interact(at, ui.scope_id().with((id, y, x)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = *c == now;
            let label = c.map(|c| format!("{id} {}", hex_of(c))).unwrap_or_else(|| none.unwrap_or("").to_string());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
            let p = ui.painter();
            let t = hover(ui, &resp);
            match c {
                Some(c) => {
                    p.circle(at.center(), 16.0 + t, *c, Stroke::new(1.0, BORDER_SUBTLE));
                }
                None => {
                    p.circle(at.center(), 16.0 + t, BG_CONTROL, Stroke::new(1.0, BORDER_SUBTLE));
                    icon::paint(p, at.center(), icon::X, 14.0, false, TEXT_SECONDARY);
                }
            }
            if on {
                p.circle_stroke(at.center(), 21.0, Stroke::new(2.5, ACCENT));
            }
            if resp.clicked() {
                hit = Some(*c);
            }
        }
    }
    hit
}

/// The colours of one part of the look.
fn colour(ui: &mut Ui, look: &mut Map<String, Value>, title: &str, key: &str, sets: &[&[Color32]], or: Option<Color32>, none: Option<&str>) {
    section_title(ui, title, true);
    let now = look.get(key).and_then(Value::as_str).and_then(|h| Color32::from_hex(h).ok()).or(or);
    let mut all: Vec<Color32> = sets.concat();
    // a colour from a portrait is none of ours: it stays on offer while it is worn
    if let Some(c) = now.filter(|c| !all.contains(c)) {
        all.insert(0, c);
    }
    match swatches(ui, title, &all, now, none) {
        Some(Some(c)) => {
            look.insert(key.into(), hex_of(c).into());
        }
        Some(None) => {
            look.remove(key);
        }
        None => {}
    }
    ui.add_space(8.0);
}

/// One measure of the face, its two ends named.
fn measure(ui: &mut Ui, label: &str, ends: [&str; 2], v: &mut f64, range: std::ops::RangeInclusive<f64>, middle: f64) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.label(RichText::new(label).font(semi(14.0)).color(TEXT_PRIMARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{} to {}", ends[0], ends[1])).font(body(12.0)).color(TEXT_SECONDARY));
        });
    });
    ui.spacing_mut().slider_width = w;
    ui.spacing_mut().interact_size.y = 32.0;
    let r = ui.add(egui::Slider::new(v, range).step_by(0.05).show_value(false).trailing_fill(true));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, label));
    if r.double_clicked() {
        *v = middle;
    }
    ui.add_space(6.0);
}

/// Round button with an icon and its name on hover.
fn icon_button(ui: &mut Ui, icon: &str, label: &str, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let t = if enabled { hover(ui, &resp) } else { 0.0 };
    ui.painter().circle(r.center(), 23.0, mix(BG_LIFT, BG_CONTROL, (t * 100.0) as u32), Stroke::new(1.0, BORDER_SUBTLE));
    icon::paint(ui.painter(), r.center(), icon, 20.0, false, if enabled { TEXT_PRIMARY } else { TEXT_MUTED });
    let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    resp.on_hover_text(label).clicked()
}

impl App {
    pub fn designer_screen(&mut self, ui: &mut Ui) {
        figure3d::prepare(ui.ctx());
        if self.designer.tiles.is_none() {
            if let Some(i) = figure3d::sheet() {
                self.designer.tiles = Some(ui.ctx().load_texture("character styles", i.clone(), egui::TextureOptions::LINEAR));
            }
        }
        // the look of a real player has been read
        if let Some((id, rx)) = &self.designer.fetching {
            match rx.try_recv() {
                Ok(mut look) => {
                    look.entry("build").or_insert_with(|| json!({}));
                    let id = id.clone();
                    if let Some(c) = self.designer.all.iter_mut().find(|c| c.id == id) {
                        c.look = look;
                    }
                    self.designer.fetching = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.designer.fetching = None,
                Err(_) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(60)),
            }
        }
        self.designer.at = self.designer.at.min(self.designer.all.len() - 1);
        let phone = self.class == Class::Compact;
        let side_by_side = self.class == Class::Wide;
        let pad = if phone { 16 } else { 0 };
        egui::Frame::new().inner_margin(Margin { left: pad, right: pad, top: 0, bottom: 0 }).show(ui, |ui| {
            if top_bar(ui, "Design your own", "Characters") {
                self.back();
            }
            if side_by_side {
                self.character_strip(ui);
                ui.add_space(16.0);
                let area = ui.available_rect_before_wrap();
                let left = Rect::from_min_size(area.min, Vec2::new((area.width() * 0.42).min(560.0), area.height() - 16.0));
                let right = Rect::from_min_max(egui::pos2(left.right() + 28.0, area.top()), area.max);
                let mut l = ui.new_child(egui::UiBuilder::new().max_rect(left).id_salt("stage"));
                let h = left.height() - self.stage_controls_h(&l);
                self.character_stage(&mut l, h.max(260.0));
                let mut r = ui.new_child(egui::UiBuilder::new().max_rect(right).id_salt("options"));
                self.character_name(&mut r);
                self.character_tabs(&mut r);
                ScrollArea::vertical().id_salt(("options", self.designer.tab)).auto_shrink([false, false]).show(&mut r, |ui| {
                    ui.set_max_width(right.width() - 14.0);
                    self.character_options(ui);
                    ui.add_space(24.0);
                });
            } else {
                ScrollArea::vertical().id_salt("designer").auto_shrink([false, false]).show(ui, |ui| {
                    self.character_strip(ui);
                    ui.add_space(12.0);
                    let h = (ui.available_width() * 0.9).min(ui.ctx().content_rect().height() * 0.46);
                    self.character_stage(ui, h);
                    ui.add_space(12.0);
                    self.character_name(ui);
                    self.character_tabs(ui);
                    self.character_options(ui);
                    ui.add_space(32.0);
                });
            }
        });
        if !ui.input(|i| i.pointer.any_down()) {
            if let Err(e) = self.designer.keep(&self.root) {
                let msg = format!("The characters could not be saved: {e}");
                self.toast(ui.ctx(), &msg);
            }
        }
    }

    /// The saved characters, one card each.
    fn character_strip(&mut self, ui: &mut Ui) {
        let d = &mut self.designer;
        let mut open = None;
        let mut add = false;
        ScrollArea::horizontal().id_salt("characters").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (i, c) in d.all.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(196.0, 64.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let on = i == d.at;
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &c.name));
                    if on && ui.memory(|m| m.data.get_temp::<usize>(egui::Id::unique("character shown")) != Some(i)) {
                        ui.scroll_to_rect(r, None);
                        ui.memory_mut(|m| m.data.insert_temp(egui::Id::unique("character shown"), i));
                    }
                    if resp.clicked() {
                        open = Some(i);
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let t = hover(ui, &resp);
                    let fill = if on { BG_SELECTED } else { mix(BG_HOVER, BG_SURFACE, (t * 100.0) as u32) };
                    ui.painter().rect(r, CONTROL_RADIUS as f32, fill, Stroke::new(if on { 1.5 } else { 1.0 }, if on { ACCENT } else { BORDER_SUBTLE }), egui::StrokeKind::Inside);
                    let hair = text(&c.look, "hair", "short");
                    let tile = tile_of(&[&STYLES.hair, &STYLES.older], hair);
                    let pic = Rect::from_min_size(r.min + Vec2::splat(8.0), Vec2::splat(48.0));
                    picture(ui.painter(), d.tiles.as_ref(), pic, tile, TAG_RADIUS);
                    let w = r.right() - pic.right() - 22.0;
                    let name = cut(ui, if c.name.trim().is_empty() { "No name" } else { &c.name }, semi(14.0), TEXT_PRIMARY, w);
                    let who = c.player.as_ref().map(|p| p.name.as_str()).unwrap_or("Not on a player");
                    let who = cut(ui, who, body(12.0), TEXT_SECONDARY, w);
                    let y = r.center().y - (name.size().y + who.size().y) / 2.0;
                    let below = y + name.size().y;
                    ui.painter().galley(egui::pos2(pic.right() + 12.0, y), name, TEXT_PRIMARY);
                    ui.painter().galley(egui::pos2(pic.right() + 12.0, below), who, TEXT_SECONDARY);
                }
                let (r, resp) = ui.allocate_exact_size(Vec2::new(120.0, 64.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "New character"));
                let t = hover(ui, &resp);
                ui.painter().rect(r, CONTROL_RADIUS as f32, mix(BG_HOVER, BG_SURFACE, (t * 100.0) as u32), Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
                icon::paint(ui.painter(), egui::pos2(r.left() + 32.0, r.center().y), icon::PLUS, 20.0, false, ACCENT);
                ui.painter().text(egui::pos2(r.left() + 52.0, r.center().y), egui::Align2::LEFT_CENTER, "New", semi(14.0), TEXT_PRIMARY);
                add = resp.clicked();
            });
        });
        if let Some(i) = open {
            d.at = i;
        }
        if add {
            d.all.push(fresh(&d.all));
            d.at = d.all.len() - 1;
        }
    }

    /// Height of what stands under the figure: the note, the views and the expressions.
    fn stage_controls_h(&self, ui: &Ui) -> f32 {
        chip_h(ui) * 2.0 + 8.0 * 2.0 + ui.spacing().item_spacing.y * 4.0 + 8.0 + if self.designer_broken().is_some() { 44.0 } else { 0.0 }
    }

    fn designer_broken(&self) -> Option<String> {
        if self.gl_stage { self.designer.error() } else { Some("this window has no 3D".into()) }
    }

    fn character_stage(&mut self, ui: &mut Ui, h: f32) {
        let broken = self.designer_broken();
        let still = still();
        let now = self.now;
        let d = &mut self.designer;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The character. Drag to turn."));
        let look = &d.all[d.at].look;
        ui.painter().rect_filled(r, CARD_RADIUS as f32, BG_CONTROL);
        if broken.is_some() {
            // the pictures of his haircut and beard stand in for the figure
            let side = (r.height() - 32.0).min((r.width() - 48.0) / 2.0);
            let hair = tile_of(&[&STYLES.hair, &STYLES.older], text(look, "hair", "short"));
            let beard = tile_of(&[&STYLES.beards], text(look, "beardStyle", "none"));
            for (i, tile) in [hair, beard].into_iter().enumerate() {
                let x = r.center().x + (i as f32 - 0.5) * (side + 16.0);
                picture(ui.painter(), d.tiles.as_ref(), Rect::from_center_size(egui::pos2(x, r.center().y), Vec2::splat(side)), tile, CONTROL_RADIUS);
            }
        } else if !figure3d::ready() {
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Getting the figure ready", body(14.0), TEXT_SECONDARY);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        } else {
            if resp.dragged() {
                d.yaw += resp.drag_delta().x * 0.01;
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if resp.double_clicked() {
                d.yaw = YAW;
            }
            let whole = glide(ui.ctx(), resp.id.with("whole"), d.whole as u8 as f32, 0.35);
            // he looks at the pointer while it is near, and blinks
            let face_y = r.top() + r.height() * (0.45 - 0.23 * whole);
            let to = ui.input(|i| i.pointer.hover_pos()).filter(|_| !still).map(|p| Vec2::new((p.x - r.center().x) / r.width(), (face_y - p.y) / r.height()));
            let to = to.filter(|t| t.x.abs() < 2.4 && t.y.abs() < 1.2).unwrap_or(Vec2::new(-0.25, 0.0));
            let gaze = [glide(ui.ctx(), resp.id.with("gx"), to.x.clamp(-0.8, 0.8) - if to.x == -0.25 { 0.0 } else { 0.25 }, 0.18), glide(ui.ctx(), resp.id.with("gy"), to.y.clamp(-0.5, 0.5), 0.18)];
            let beat = now % 4.2;
            let lids = if still || beat > 0.17 { 1.0 } else { ((beat / 0.17 - 0.5).abs() * 2.0) as f32 };
            if !still {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(if beat < 0.2 { 0.016 } else { 4.2 - beat }));
            }
            let mood = Mood { name: MOODS[d.mood.min(MOODS.len() - 1)].1, lids, gaze };
            let opacity = ui.opacity();
            ui.painter().add(d.studio.paint(r, Portrait { look: look.clone(), mood, yaw: d.yaw, whole }, CARD_RADIUS as f32, opacity));
        }
        ui.painter().rect_stroke(r, CARD_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
        ui.add_space(8.0);
        if let Some(why) = broken {
            ui.label(RichText::new(format!("The 3D figure cannot be shown here ({why}). Everything you choose is saved all the same.")).font(body(12.0)).color(TEXT_SECONDARY));
            if self.gl_stage && ghost(ui, "Try 3D again", true) {
                self.designer.studio.retry();
            }
            return;
        }
        ui.horizontal(|ui| {
            for (whole, label) in [(false, "Face"), (true, "Whole body")] {
                if chip(ui, label, d.whole == whole, true) {
                    d.whole = whole;
                }
            }
            if d.yaw != YAW && chip(ui, "Turn back", false, true) {
                d.yaw = YAW;
            }
        });
        ui.add_space(8.0);
        ScrollArea::horizontal().id_salt("moods").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, (label, _)) in MOODS.iter().enumerate() {
                    if chip(ui, label, d.mood == i, true) {
                        d.mood = i;
                    }
                }
            });
        });
    }

    /// His name, and what can be done with the whole character.
    fn character_name(&mut self, ui: &mut Ui) {
        let root = self.root.clone();
        let mut failed = None;
        let d = &mut self.designer;
        let buttons = 4.0 * 48.0 + 4.0 * 8.0;
        let w = ui.available_width();
        let one_row = w >= 520.0;
        let field = if one_row { w - buttons } else { w };
        let mut acts = |ui: &mut Ui, d: &mut Designer| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if icon_button(ui, icon::DICE, "Random look", true) {
                d.all[d.at].look = d.random_look();
            }
            if icon_button(ui, icon::COPY, "Make a copy", true) {
                let mut c = d.all[d.at].clone();
                c.id = characters::new_id(&d.all);
                c.name = format!("{} copy", c.name);
                // a real player wears one look only
                c.player = None;
                d.at += 1;
                d.all.insert(d.at, c);
            }
            if icon_button(ui, icon::ARROW_LEFT, "Undo the last change", !d.history.is_empty()) {
                failed = d.undo(&root).err();
            }
            if icon_button(ui, icon::TRASH, "Delete (Undo brings it back)", true) {
                d.all.remove(d.at);
                if d.all.is_empty() {
                    d.all.push(fresh(&d.saved));
                }
                d.at = d.at.min(d.all.len() - 1);
            }
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.allocate_ui(Vec2::new(field, 48.0), |ui| {
                ui.set_width(field);
                let at = d.at;
                App::search_box(ui, &mut d.all[at].name, "Name", true);
            });
            if one_row {
                acts(ui, d);
            }
        });
        if !one_row {
            ui.add_space(8.0);
            ui.horizontal(|ui| acts(ui, d));
        }
        if let Some(e) = failed {
            let msg = format!("The characters could not be saved: {e}");
            self.toast(ui.ctx(), &msg);
        }
        ui.add_space(12.0);
    }

    fn character_tabs(&mut self, ui: &mut Ui) {
        if let Some(i) = tab_row(ui, &TABS, self.designer.tab) {
            self.designer.tab = i;
        }
        ui.add_space(12.0);
    }

    fn character_options(&mut self, ui: &mut Ui) {
        if self.designer.tab == 4 {
            return self.character_player(ui);
        }
        let d = &mut self.designer;
        let sheet = d.tiles.clone();
        let look = &mut d.all[d.at].look;
        match d.tab {
            0 => {
                colour(ui, look, "Hair colour", "hairColor", &[&CHAR_HAIRS, &CHAR_DYES], Some(CHAR_HAIR), None);
                colour(ui, look, "Dyed ends", "hairTips", &[&CHAR_DYES, &CHAR_HAIRS[6..8]], None, Some("No dyed ends"));
                let now = text(look, "hair", "short").to_string();
                // a first haircut that a known player wears is shown while he wears it
                let worn: Vec<&Style> = STYLES.older.iter().filter(|s| s.id == now).collect();
                let mut groups: Vec<(&str, Vec<&Style>)> = vec![];
                for s in &STYLES.hair {
                    // bald has no group of its own
                    let g = if s.group.is_empty() { "Short" } else { &s.group };
                    match groups.iter_mut().find(|x| x.0 == g) {
                        Some(x) => x.1.push(s),
                        None => groups.push((g, vec![s])),
                    }
                }
                if !worn.is_empty() {
                    groups.insert(0, ("Worn now", worn));
                }
                for (title, styles) in groups {
                    section_title(ui, title, true);
                    if let Some(id) = tile_grid(ui, sheet.as_ref(), &styles, &now) {
                        look.insert("hair".into(), id.into());
                    }
                    ui.add_space(8.0);
                }
            }
            1 => {
                let now = text(look, "beardStyle", "none").to_string();
                if let Some(id) = tile_grid(ui, sheet.as_ref(), &STYLES.beards.iter().collect::<Vec<_>>(), &now) {
                    look.insert("beardStyle".into(), id.into());
                }
                ui.add_space(8.0);
                ui.label(RichText::new("The beard has the colour of the hair.").font(body(13.0)).color(TEXT_SECONDARY));
            }
            2 => {
                section_title(ui, "Shape", true);
                let now = text(look, "face", "round").to_string();
                ui.horizontal(|ui| {
                    for f in &STYLES.faces {
                        if chip(ui, &f.label, f.id == now, true) {
                            look.insert("face".into(), f.id.clone().into());
                        }
                    }
                });
                ui.add_space(8.0);
                colour(ui, look, "Skin", "skin", &[&CHAR_SKINS], None, None);
                colour(ui, look, "Eye colour", "eyes", &[&CHAR_EYES], Some(CHAR_IRIS), None);
                section_title(ui, "Features", true);
                let mut brows = look.get("brows").and_then(Value::as_f64).unwrap_or(1.0);
                let was = brows;
                measure(ui, "Eyebrows", ["thin", "thick"], &mut brows, 0.6..=1.7, 1.0);
                if brows != was {
                    look.insert("brows".into(), json!(brows));
                }
                for (key, label, ends, to) in [("brow", "Brow height", ["low", "high"], 2.0), ("eyeSize", "Eye size", ["small", "large"], 2.0), ("eyes", "Eye distance", ["close", "wide"], 2.0), ("mouth", "Mouth", ["narrow", "wide"], 2.0), ("lips", "Lips", ["thin", "full"], 2.6)] {
                    let mut v = look.get("build").and_then(|b| b[key].as_f64()).unwrap_or(0.0).clamp(-2.0, to);
                    let was = v;
                    measure(ui, label, ends, &mut v, -2.0..=to, 0.0);
                    if v != was {
                        let b = look.entry("build").or_insert_with(|| json!({}));
                        if !b.is_object() {
                            *b = json!({});
                        }
                        b[key] = json!(v);
                    }
                }
            }
            _ => {
                let mut on = look.get("glasses").and_then(Value::as_bool).unwrap_or(false);
                if switch(ui, &mut on, "Glasses") {
                    if on { look.insert("glasses".into(), true.into()) } else { look.remove("glasses") };
                }
                ui.add_space(8.0);
                colour(ui, look, "Headband", "headband", &[&CHAR_BANDS], None, Some("No headband"));
            }
        }
    }

    /// Which real player wears this look in the recap videos.
    fn character_player(&mut self, ui: &mut Ui) {
        let root = self.root.clone();
        let who = self.designer.all[self.designer.at].player.clone();
        if let Some(p) = &who {
            section_title(ui, "Worn by", true);
            ui.label(RichText::new(&p.name).font(head(30.0)).color(TEXT_PRIMARY));
            ui.label(RichText::new("This player has the look in every recap video made from now on.").font(body(13.0)).color(TEXT_SECONDARY));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let d = &mut self.designer;
                if ghost(ui, "Start from the player's video look", true) && d.fetching.is_none() {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let (p, ctx) = (p.clone(), ui.ctx().clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(characters::look_of(&p.id, &p.name, &crate::portrait_fetch::dir(&root)));
                        ctx.request_repaint();
                    });
                    d.fetching = Some((d.all[d.at].id.clone(), rx));
                }
                if ghost(ui, "Take the look off", true) {
                    d.all[d.at].player = None;
                }
            });
            ui.add_space(16.0);
        }
        section_title(ui, if who.is_some() { "Give it to someone else" } else { "Give this look to a real player" }, true);
        Self::search_box(ui, &mut self.designer.query, "Player or club", true);
        ui.add_space(8.0);
        let key = plain(self.designer.query.trim());
        if key.chars().count() < 2 {
            ui.label(RichText::new("Type a name. The player then wears this look in the recap videos.").font(body(13.0)).color(TEXT_SECONDARY));
            return;
        }
        if self.designer.found.0 != key {
            self.designer.found = (key.clone(), self.players_named(&key));
        }
        let hits = self.designer.found.1.clone();
        if hits.is_empty() {
            ui.label(RichText::new("No player of that name in the season data or in your matches.").font(body(13.0)).color(TEXT_SECONDARY));
        }
        for f in &hits {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &f.name));
            let t = hover(ui, &resp);
            let on = who.as_ref().is_some_and(|w| w.id == f.id && w.name == f.name);
            ui.painter().rect_filled(r, CONTROL_RADIUS as f32, if on { BG_SELECTED } else { mix(BG_HOVER, BG_SURFACE, (t * 100.0) as u32) });
            let team = cut(ui, &f.team, body(13.0), TEXT_SECONDARY, r.width() * 0.4);
            let name = cut(ui, &f.name, semi(14.0), TEXT_PRIMARY, r.width() * 0.52);
            ui.painter().galley(egui::pos2(r.right() - 16.0 - team.size().x, r.center().y - team.size().y / 2.0), team, TEXT_SECONDARY);
            ui.painter().galley(egui::pos2(r.left() + 16.0, r.center().y - name.size().y / 2.0), name, TEXT_PRIMARY);
            if resp.clicked() {
                let d = &mut self.designer;
                for c in &mut d.all {
                    // one look for one player: the last choice counts
                    if c.player.as_ref().is_some_and(|w| w.id == f.id) {
                        c.player = None;
                    }
                }
                d.all[d.at].player = Some(Wearer { id: f.id.clone(), name: f.name.clone() });
            }
            ui.add_space(4.0);
        }
    }

    /// Players of the season data and of the built matches whose name or club holds `key`.
    fn players_named(&self, key: &str) -> Vec<Found> {
        let mut out: Vec<(bool, i64, Found)> = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut add = |id: u64, name: &str, team: &str, minutes: f64| {
            let n = plain(name);
            if (n.contains(key) || plain(team).contains(key)) && seen.insert(id) {
                out.push((!n.contains(key), -(minutes as i64), Found { id: id.to_string(), name: name.to_string(), team: team.to_string() }));
            }
        };
        for p in self.data.index.iter().chain(self.data.euro_index.values()).flat_map(|i| &i.players) {
            add(p.id, &p.name, &p.team, p.minutes as f64);
        }
        for e in &self.lib.entries {
            for p in &e.s.players {
                add(p.id, &p.name, if p.side == 0 { &e.s.home } else { &e.s.away }, p.minutes);
            }
        }
        out.sort_by_key(|x| (x.0, x.1));
        out.into_iter().take(10).map(|x| x.2).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("designer_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn changes_are_kept_and_can_be_undone() {
        let root = dir("undo");
        characters::save(&root, &[fresh(&[])]).unwrap();
        let mut d = Designer::open(&root);
        d.all[0].look.insert("hair".into(), "viking".into());
        d.keep(&root).unwrap();
        assert_eq!(characters::load(&root)[0].look["hair"], "viking");
        for n in ["A", "Ab", "Abe"] {
            d.all[0].name = n.into();
            d.keep(&root).unwrap();
        }
        d.undo(&root).unwrap();
        assert_eq!((d.all[0].name.as_str(), &d.all[0].look["hair"]), ("Character 1", &json!("viking")), "a typed name goes in one step");
        d.undo(&root).unwrap();
        assert_eq!(characters::load(&root)[0].look["hair"], "quiff");
        d.undo(&root).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn opening_the_page_writes_nothing_and_random_looks_are_offered_ones() {
        let root = dir("random");
        let mut d = Designer::open(&root);
        assert!(!characters::path(&root).exists());
        for _ in 0..500 {
            let l = d.random_look();
            assert!(STYLES.hair.iter().any(|s| l["hair"] == s.id.as_str()) && STYLES.beards.iter().any(|s| l["beardStyle"] == s.id.as_str()));
            assert!(l["build"].is_object() && Color32::from_hex(l["skin"].as_str().unwrap()).is_ok());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
