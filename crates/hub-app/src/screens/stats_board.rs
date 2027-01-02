//! The stats board: every board of the match report on one tactics board, the one of the action creator. The panel
//! on the right picks the stat, the line above the team, the time line below the part of the match.
//! What there is to show comes from `stats_data.rs`.

use super::creator::{self, Map, ASPECT, FRAME};
use super::hub::{area_mesh, note, wave};
use super::one_line;
use super::stats_data::*;
use crate::style::*;
use crate::{icon, library, App, Screen};
use egui::{epaint::Mesh, Align, Align2, Color32, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Seconds the whole match takes when it is played.
const PLAY: f32 = 16.0;

#[derive(Default)]
pub struct StatsUi {
    /// `View::key`; empty is the first one
    pub view: &'static str,
    /// one team, or both
    pub side: Option<usize>,
    pub part: usize,
    /// 0 the whole match, 1 and 2 its halves
    pub half: usize,
    /// where the time line stands, in minutes; None is the end
    pub t: Option<f32>,
    pub playing: bool,
    /// kinds of marks that are switched off, by view and name
    pub off: HashSet<(&'static str, &'static str)>,
    /// only this player's marks
    pub who: Option<u64>,
    /// where the board and the time line were drawn last
    pub board: Option<Rect>,
    pub line: Option<Rect>,
}
impl StatsUi {
    /// Another stat: what was chosen within the old one goes, the team and the half stay.
    pub fn open(&mut self, key: &'static str) {
        self.view = key;
        self.part = if key == "thirds" { 2 } else { 0 };
        self.who = None;
        self.t = None;
        self.playing = false;
    }
    /// Another match: only the chosen stat stays.
    pub fn reset(&mut self) {
        let key = self.view;
        *self = StatsUi::default();
        self.open(key);
    }
}

/// What is on the board right now.
struct Now {
    side: Option<usize>,
    from: f32,
    to: f32,
    part: usize,
    who: Option<u64>,
}
impl Now {
    fn time(&self, min: f32) -> bool {
        min >= self.from && min <= self.to
    }
    fn side(&self, k: usize) -> bool {
        self.side.is_none_or(|s| s == k)
    }
    fn mark(&self, m: &Mark) -> bool {
        self.side(m.side) && m.part == self.part && self.time(m.min)
    }
}

/// A team colour that would sink into the green or into the dark is lifted.
fn on_felt(c: Color32) -> Color32 {
    let green = c.g() as i32 > c.r() as i32 + 20 && c.g() as i32 > c.b() as i32 + 10;
    if green {
        mix(TEXT_PRIMARY, c, 55)
    } else if luminance(c) < 0.10 {
        mix(TEXT_PRIMARY, c, 42)
    } else {
        c
    }
}
fn team_col(side: usize) -> Color32 {
    on_felt(side_col(side))
}
fn ink(l: &Layer, side: usize) -> Color32 {
    match l.ink {
        Ink::Team => team_col(side),
        Ink::Chalk => BOARD_CHALK,
        Ink::Faint => alpha(mix(BOARD_CHALK, team_col(side), 30), 125),
    }
}

/// A filled shape of any outline, as a fan round its middle, with a dark edge.
fn blob(p: &egui::Painter, c: Pos2, pts: Vec<Pos2>, col: Color32, edge: Stroke) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, col);
    let n = pts.len() as u32;
    for q in &pts {
        mesh.colored_vertex(*q, col);
    }
    for i in 0..n {
        mesh.add_triangle(0, i + 1, (i + 1) % n + 1);
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::closed_line(pts, edge));
}

/// `rim`: the colour round the dot, which says the team where the dot itself is chalk.
fn dot(p: &egui::Painter, c: Pos2, r: f32, kind: Dot, col: Color32, rim: Color32) {
    let edge = Stroke::new((r * 0.2).clamp(1.0, 2.2), rim);
    let ring = |n: usize, turn: f32, r: f32| (0..n).map(|i| c + Vec2::angled(turn + i as f32 / n as f32 * std::f32::consts::TAU) * r).collect::<Vec<_>>();
    let up = -std::f32::consts::FRAC_PI_2;
    match kind {
        Dot::None => {}
        Dot::Disc => {
            p.circle(c, r, col, edge);
        }
        Dot::Ring => {
            p.circle_stroke(c, r, Stroke::new((r * 0.42).max(2.6), alpha(BG_BASE, 110)));
            p.circle_stroke(c, r, Stroke::new((r * 0.3).max(1.8), col));
        }
        Dot::Star => {
            let pts = (0..10).map(|i| c + Vec2::angled(up + i as f32 * std::f32::consts::PI / 5.0) * r * if i % 2 == 0 { 1.25 } else { 0.56 }).collect();
            blob(p, c, pts, col, edge);
        }
        Dot::Cross => {
            for (w, k) in [((r * 0.8).max(3.6), alpha(BG_BASE, 110)), ((r * 0.5).max(2.2), col)] {
                for d in [Vec2::new(0.75, 0.75), Vec2::new(0.75, -0.75)] {
                    p.line_segment([c - d * r, c + d * r], Stroke::new(w, k));
                }
            }
        }
        Dot::Square => blob(p, c, ring(4, up / 2.0, r * 1.2), col, edge),
        Dot::Diamond => blob(p, c, ring(4, up, r * 1.25), col, edge),
        Dot::Triangle => blob(p, c, ring(3, up, r * 1.3), col, edge),
    }
}

/// A line of a mark; returns where it ends.
fn stroke_line(p: &egui::Painter, a: Pos2, b: Pos2, k: f32, kind: Line, col: Color32, shade: bool) {
    let d = b - a;
    if d.length() < 1.0 || kind == Line::None {
        return;
    }
    let u = d.normalized();
    let w = match kind {
        Line::Thick => (0.5 * k).max(2.6),
        Line::Arrow => (0.26 * k).max(1.6),
        Line::Dash => (0.24 * k).max(1.5),
        _ => (0.17 * k).max(1.1),
    };
    let headed = kind != Line::Plain;
    let len = if headed { (1.35 * k).max(6.5).min(d.length() * 0.7) } else { 0.0 };
    let end = b - u * len * 0.7;
    if shade {
        p.line_segment([a, end], Stroke::new(w + 1.8, alpha(BG_BASE, 80)));
    }
    if kind == Line::Dash {
        p.extend(Shape::dashed_line(&[a, end], Stroke::new(w, col), (1.2 * k).max(4.0), (0.8 * k).max(3.0)));
    } else {
        p.line_segment([a, end], Stroke::new(w, col));
    }
    if headed {
        let n = Vec2::new(-u.y, u.x) * len * 0.5;
        p.add(Shape::convex_polygon(vec![b, b - u * len + n, b - u * len - n], col, Stroke::NONE));
    }
}

/// The dot of a pass or carry sits where it arrived, that of everything else where it happened.
fn dot_at(l: &Layer, m: &Mark, map: &Map) -> Pos2 {
    match (l.line, m.to) {
        (Line::Plain | Line::Arrow, Some(to)) if m.label.is_empty() => map.to(to),
        _ => map.to(m.from),
    }
}
fn draw_mark(p: &egui::Painter, map: &Map, l: &Layer, m: &Mark, shade: bool, dim: bool, lit: bool) {
    let mut col = ink(l, m.side);
    if dim {
        col = col.gamma_multiply(0.16);
    }
    if let Some(to) = m.to {
        stroke_line(p, map.to(m.from), map.to(to), map.k * if lit { 1.6 } else { 1.0 }, l.line, if lit { BOARD_CHALK } else { col }, shade && !dim);
    }
    let small = matches!(l.line, Line::Plain | Line::Arrow) && m.label.is_empty();
    let r = (m.r * map.k * if small { 0.8 } else { 1.0 }).max(if small { 1.6 } else { 3.6 });
    let c = dot_at(l, m, map);
    let arrow_only = l.line == Line::Arrow && l.dot == Dot::Disc && m.label.is_empty();
    if !arrow_only {
        let rim = if dim { Color32::TRANSPARENT } else if l.ink == Ink::Chalk && l.line == Line::None { team_col(m.side) } else { alpha(BG_BASE, if small { 90 } else { 170 }) };
        if m.r > 1.0 && !dim && l.line == Line::None {
            p.circle_filled(c + Vec2::new(r * 0.14, r * 0.22), r * 1.05, alpha(BG_BASE, 60));
        }
        dot(p, c, r, l.dot, col, rim);
    } else {
        dot(p, map.to(m.from), (0.42 * map.k).max(2.0), Dot::Disc, col, Color32::TRANSPARENT);
    }
    if !m.label.is_empty() {
        p.text(c, Align2::CENTER_CENTER, &m.label, bold((r * 1.05).max(8.0)), if dim { alpha(BG_BASE, 60) } else { on(col) });
    }
    if lit {
        p.circle_stroke(c, r + 3.5, Stroke::new(2.0, ACCENT));
    }
}

fn seg_dist(q: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((q - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(q)
}

/// A name on a dark plate, as under the players of the creator.
fn plate(ui: &Ui, p: &egui::Painter, c: Pos2, text: &str, size: f32, max_w: f32) {
    let g = one_line(ui, text, semi(size), TEXT_PRIMARY, max_w);
    let r = Rect::from_center_size(c, g.size() + Vec2::new(10.0, 3.0));
    p.rect_filled(r, 6.0, alpha(BG_BASE, 165));
    p.galley(r.center() - g.size() / 2.0, g, TEXT_PRIMARY);
}

/// Moves discs that lie on each other apart until each can be read, as little as that takes.
fn spread(at: &mut [(Pos2, f32)], keep: f32) {
    for _ in 0..40 {
        let mut moved = false;
        for i in 0..at.len() {
            for j in i + 1..at.len() {
                let d = at[j].0 - at[i].0;
                let want = (at[i].1 + at[j].1) * keep;
                if d.length() < want - 0.1 {
                    // two on the very same spot part sideways, each pair its own way
                    let u = if d.length() < 0.01 { Vec2::angled(i as f32 * 2.4 + j as f32) } else { d.normalized() };
                    let push = u * (want - d.length()) / 2.0;
                    at[i].0 -= push;
                    at[j].0 += push;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// Names of discs, each under its own, or above or beside it when something lies there. `must`: how many are
/// written even where there is no free place.
fn names(ui: &Ui, p: &egui::Painter, discs: &[(Pos2, f32)], labels: &[(usize, String)], size: f32, must: usize) {
    let mut taken: Vec<Rect> = vec![];
    for (n, (i, text)) in labels.iter().enumerate() {
        let (c, r) = discs[*i];
        let s = one_line(ui, text, semi(size), TEXT_PRIMARY, 160.0).size() + Vec2::new(10.0, 3.0);
        let (dx, dy) = (r + s.x / 2.0 + 3.0, r + s.y / 2.0 + 2.0);
        let spots = [Vec2::new(0.0, dy), Vec2::new(0.0, -dy), Vec2::new(dx, 0.0), Vec2::new(-dx, 0.0), Vec2::new(dx * 0.7, dy), Vec2::new(-dx * 0.7, dy), Vec2::new(dx * 0.7, -dy), Vec2::new(-dx * 0.7, -dy)];
        let clear = |o: &Vec2| {
            let q = Rect::from_center_size(c + *o, s);
            !taken.iter().any(|t| t.intersects(q)) && !discs.iter().enumerate().any(|(j, d)| j != *i && q.distance_to_pos(d.0) < d.1 * 0.8)
        };
        let Some(o) = spots.iter().find(|o| clear(o)).or(if n < must { Some(&spots[0]) } else { None }) else { continue };
        plate(ui, p, c + *o, text, size, 160.0);
        taken.push(Rect::from_center_size(c + *o, s));
    }
}

/// A player as a puck of the tactics board.
fn man(p: &egui::Painter, c: Pos2, r: f32, col: Color32, n: u32, lit: bool) {
    p.circle_filled(c + Vec2::new(r * 0.16, r * 0.24), r * 1.06, alpha(BG_BASE, 120));
    p.circle_filled(c, r, mix(BG_BASE, col, 28));
    p.circle_filled(c - Vec2::new(0.0, r * 0.07), r * 0.93, BOARD_CHALK);
    p.circle_filled(c - Vec2::new(0.0, r * 0.07), r * 0.8, col);
    if n > 0 {
        p.text(c - Vec2::new(0.0, r * 0.05), Align2::CENTER_CENTER, n.to_string(), bold((r * 0.9).max(8.0)), on(col));
    }
    if lit {
        p.circle_stroke(c, r * 1.22, Stroke::new(2.5, ACCENT));
    }
}

/// A round upper end for an axis and the step between its lines.
pub(super) fn nice(max: f32) -> (f32, f32) {
    let raw = (max / 4.0).max(1e-6);
    let mag = 10f32.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|s| s * mag).find(|s| *s >= raw * 0.999).unwrap_or(raw);
    ((max / step).ceil().max(1.0) * step, step)
}
pub(super) fn tick(v: f32, step: f32) -> String {
    let d = if step >= 1.0 && step.fract() == 0.0 { 0 } else if step * 10.0 == (step * 10.0).round() { 1 } else { 2 };
    format!("{v:.d$}")
}

impl App {
    /// The page: the board with its tools and time line on the left, the panel on the right. One column on a phone.
    pub(super) fn hub_boards(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let slot = self.hub_side();
        let Some(d) = slot.get() else {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.5), Sense::hover());
            ui.painter().rect_filled(r, CARD_RADIUS as f32, alpha(BG_SURFACE, 120));
            return;
        };
        let d = &d.stats;
        if d.views.is_empty() {
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("This report was built without its event data").font(semi(15.0)).color(TEXT_PRIMARY));
                ui.label(RichText::new("Build the match again and its stats can be shown here.").font(body(13.0)).color(TEXT_SECONDARY));
            });
            return;
        }
        let mut s = std::mem::take(&mut self.stats);
        let at = d.views.iter().position(|v| v.key == s.view).unwrap_or_else(|| {
            s.open(d.views[0].key);
            0
        });
        self.stats_clock(ui, &mut s, d, at);
        let v = d.views.iter().find(|v| v.key == s.view).unwrap_or(&d.views[0]);
        s.part = s.part.min(v.parts.len().saturating_sub(1));
        let (from, to) = match s.half {
            1 => (0.0, d.half - 0.001),
            2 => (d.half, d.end + 1.0),
            _ => (0.0, d.end + 1.0),
        };
        let side = if !v.sided() { None } else if v.single { Some(s.side.unwrap_or(0)) } else { s.side };
        let now = if v.timed() { Now { side, from, to: s.t.map_or(to, |t| t.min(to)), part: s.part, who: s.who } } else { Now { side, from: 0.0, to: f32::MAX, part: s.part, who: s.who } };

        let avail = ui.available_width();
        if avail >= 700.0 {
            self.stats_head(ui, m, e, &s, v);
            let side_w = if avail > 1000.0 { 332.0 } else { 270.0 };
            let w = avail - side_w - 18.0;
            let h = (ui.clip_rect().bottom() - ui.cursor().top() - 34.0).max(420.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.allocate_ui_with_layout(Vec2::new(w, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(w);
                    pane_spacing(ui);
                    let top = ui.cursor().top();
                    self.stats_tools(ui, e, &mut s, v, side);
                    let room = h - (ui.cursor().top() - top) - 92.0;
                    let bw = w.min(room.max(240.0) / ASPECT);
                    ui.vertical_centered(|ui| self.stats_board(ui, e, &mut s, d, v, &now, Vec2::new(bw, bw * ASPECT)));
                    self.stats_time(ui, e, &mut s, d, v, (from, to));
                });
                ui.allocate_ui_with_layout(Vec2::new(side_w, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(side_w);
                    egui::ScrollArea::vertical().id_salt("stats_panel").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(side_w - 10.0);
                        self.stats_panel(ui, e, &mut s, d, v, &now);
                    });
                });
            });
        } else {
            self.stats_head(ui, m, e, &s, v);
            self.stats_tools(ui, e, &mut s, v, side);
            self.stats_board(ui, e, &mut s, d, v, &now, Vec2::new(avail, avail * ASPECT));
            self.stats_time(ui, e, &mut s, d, v, (from, to));
            ui.add_space(8.0);
            self.stats_panel(ui, e, &mut s, d, v, &now);
            ui.add_space(70.0);
        }
        self.stats = s;
    }

    /// Runs the time line and reads the keys: space plays, up and down step through the stats.
    fn stats_clock(&mut self, ui: &Ui, s: &mut StatsUi, d: &StatsData, at: usize) {
        if ui.ctx().egui_wants_keyboard_input() || self.finder.open {
            s.playing = false;
            return;
        }
        let key = |k| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if key(egui::Key::ArrowDown) && at + 1 < d.views.len() {
            s.open(d.views[at + 1].key);
        } else if key(egui::Key::ArrowUp) && at > 0 {
            s.open(d.views[at - 1].key);
        }
        let v = d.views.iter().find(|v| v.key == s.view).unwrap_or(&d.views[0]);
        if v.timed() && key(egui::Key::Space) {
            s.play(d);
        }
        if s.playing {
            let (a, b) = s.span(d);
            let t = s.t.unwrap_or(a) + ui.input(|i| i.stable_dt).min(0.05) * d.end / PLAY;
            s.t = (t < b).then_some(t);
            s.playing = t < b;
            ui.ctx().request_repaint();
        }
    }

    fn stats_head(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>, s: &StatsUi, v: &View) {
        let small = ui.available_width() < 620.0;
        // a narrow window keeps the scoreboard of the hub above the page
        if ui.available_width() >= 860.0 {
            eyebrow(ui, &format!("{} {}–{} {}", e.s.home, e.s.score[0], e.s.score[1], e.s.away));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(v.name).font(head(if small { 24.0 } else { 34.0 })).color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // the board of the report behind this view, with its export: the one of the chosen team and half
                for (start, name) in v.boards.iter().rev() {
                    let of: Vec<&library::BoardMeta> = e.s.boards.iter().filter(|b| b.id.starts_with(start) && !b.empty).collect();
                    let side = if s.side == Some(1) { "_away" } else { "_home" };
                    let half = if s.half == 2 { "_h2" } else { "_h1" };
                    let pick = of.iter().max_by_key(|b| (b.id.contains(side) as u8, b.id.ends_with(half) as u8, b.id.ends_with(&format!("_{}", s.part / 4 + 1)) as u8));
                    if let Some(b) = pick {
                        let label = if small || v.boards.len() == 1 { "Export".to_string() } else { format!("Export {}", name.to_lowercase()) };
                        if (!small || *start == v.boards[0].0) && ghost(ui, &label, true) {
                            self.push(Screen::Viewer { m, board: b.id.clone() });
                        }
                    }
                }
            });
        });
    }

    /// The team, the part of the match and the pages of a stat.
    fn stats_tools(&mut self, ui: &mut Ui, e: &Arc<library::Entry>, s: &mut StatsUi, v: &View, side: Option<usize>) {
        let teams = |ui: &mut Ui, s: &mut StatsUi| {
            if !v.sided() {
                return;
            }
            let room = if ui.available_width() > 620.0 { 20 } else { 10 };
            let short = |k: usize| {
                let (full, short) = if k == 0 { (&e.s.home, &e.s.home_short) } else { (&e.s.away, &e.s.away_short) };
                [full, short].into_iter().find(|n| n.chars().count() <= room).cloned().unwrap_or_else(|| fit_name(full, short, room))
            };
            if !v.single && chip(ui, "Both teams", side.is_none(), true) {
                (s.side, s.who) = (None, None);
            }
            for k in 0..2 {
                if chip(ui, &short(k), side == Some(k), true) {
                    (s.side, s.who) = (Some(k), None);
                }
            }
        };
        let halves = |ui: &mut Ui, s: &mut StatsUi, order: [usize; 3]| {
            for i in order {
                if chip(ui, ["Whole match", "1st half", "2nd half"][i], s.half == i, true) {
                    (s.half, s.t, s.playing) = (i, None, false);
                }
            }
        };
        if !v.sided() && !v.timed() {
            // the figures of both, over the whole match: nothing to choose
        } else if ui.available_width() > 620.0 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                teams(ui, s);
                if v.timed() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        halves(ui, s, [2, 1, 0]);
                    });
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                teams(ui, s);
            });
            if v.timed() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    halves(ui, s, [0, 1, 2]);
                });
            }
        }
        if v.parts.len() > 1 {
            let labels: Vec<&str> = v.parts.iter().map(String::as_str).collect();
            creator::chips(ui, &labels, s.part, |i| (s.part, s.who, s.t, s.playing) = (i, None, None, false));
        }
        ui.label(RichText::new(&v.about).font(body(12.5)).color(TEXT_SECONDARY));
        ui.add_space(4.0);
    }

    fn stats_board(&mut self, ui: &mut Ui, e: &Arc<library::Entry>, s: &mut StatsUi, d: &StatsData, v: &View, now: &Now, size: Vec2) {
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, v.name));
        s.board = Some(r);
        let map = Map::new(r);
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        match self.creator.felt(ui.ctx()) {
            Some(t) => {
                p.image(t, r, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), NO_TINT);
            }
            None => {
                p.rect_filled(r, 0.0, BOARD_FELT);
            }
        }
        let over = resp.hover_pos();
        // charts stand on the same board: the felt inside the frame goes dark, so thin lines read
        let inner = r.shrink(FRAME * map.k);
        if !matches!(v.body, Body::Pitch(_) | Body::Network { .. } | Body::Men(_)) {
            p.rect_filled(inner, 0.0, alpha(BG_BASE, 176));
        }
        let tip = match &v.body {
            Body::Pitch(f) => self.draw_field(ui, &p, &map, s, v, f, now, over),
            Body::Network { touches, passes } => {
                creator::chalk(&p, &map);
                draw_network(ui, &p, &map, d, touches, passes, now, over)
            }
            Body::Men(men) => {
                creator::chalk(&p, &map);
                draw_men(ui, &p, &map, d, men, now, over)
            }
            Body::Lines { series, unit, down, decimals } => draw_lines(&p, inner, e, d, series, unit, *down, *decimals, now, over),
            Body::Bars { rows, shared } => {
                draw_bars(ui, &p, inner, e, rows, *shared, now);
                None
            }
            Body::Scatter { pts, x, y } => draw_scatter(ui, &p, inner, pts, x, y, now, over),
            Body::Mouth { marks, layers, keepers } => draw_mouths(ui, &p, inner, map.k, s, v, marks, layers, keepers, now, over),
        };
        if let Some((at, tip, who)) = tip {
            note(&p, inner, at, &tip[0], &tip[1]);
            if who.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                s.who = if s.who == who { None } else { who };
            }
        } else if resp.clicked() {
            s.who = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_field(&self, ui: &Ui, p: &egui::Painter, map: &Map, s: &StatsUi, v: &View, f: &Field, now: &Now, over: Option<Pos2>) -> Tip {
        let area = |a: &[f32; 4]| Rect::from_two_pos(map.to([a[0], a[2]]), map.to([a[1], a[3]]));
        for c in f.cells.iter().filter(|c| c.side.is_none_or(|k| now.side(k))) {
            let k = c.side.unwrap_or((c.v < 0.0) as usize);
            p.rect_filled(area(&c.at).shrink(1.0), 3.0, alpha(team_col(k), (c.v.abs() * 205.0) as u8 + 12));
        }
        for (_, a, _) in f.zones.iter().filter(|z| now.side(z.0)) {
            let q = area(a);
            p.rect_filled(q, 0.0, alpha(BOARD_CHALK, 22));
            p.rect_stroke(q, 0.0, Stroke::new(1.0, alpha(BOARD_CHALK, 70)), egui::StrokeKind::Inside);
        }
        creator::chalk(p, map);
        for c in f.cells.iter().filter(|c| !c.text.is_empty() && c.side.is_none_or(|k| now.side(k))) {
            plate(ui, p, area(&c.at).center(), &c.text, (1.35 * map.k).clamp(8.0, 14.0), 80.0);
        }
        for (k, x, label) in f.cuts.iter().filter(|c| now.side(c.0)) {
            let (a, b) = (map.to([*x, 0.0]), map.to([*x, 68.0]));
            p.extend(Shape::dashed_line(&[a, b], Stroke::new(2.0, team_col(*k)), 9.0, 6.0));
            // outside the line, where no mark lies on it
            let at = if *k == 0 { b - Vec2::new(0.0, 13.0) } else { a + Vec2::new(0.0, 13.0) };
            if map.k > 5.0 {
                plate(ui, p, at, label, 11.0, 240.0);
            }
        }
        let on = |x: &Mark| !s.off.contains(&(v.key, f.layers[x.layer].name));
        // numbered touches close to each other move apart, so every number can be read
        let mut numbers: Vec<(Pos2, f32)> = f.marks.iter().filter(|x| now.mark(x) && !x.label.is_empty()).map(|x| (map.to(x.from), (x.r * map.k).max(3.6))).collect();
        spread(&mut numbers, 1.0);
        let moved: Vec<Mark> = f.marks.iter().filter(|x| now.mark(x) && !x.label.is_empty()).zip(numbers).map(|(x, q)| Mark { from: map.from(q.0), ..x.clone() }).collect();
        let shown: Vec<&Mark> = f.marks.iter().filter(|x| now.mark(x) && x.label.is_empty()).chain(&moved).filter(|x| on(x)).collect();
        let near = nearest(&f.layers, &shown, map, now, over);
        let shade = shown.len() < 260;
        // the ones left out go under, chalk goes on top
        for dim in [true, false] {
            for (i, x) in shown.iter().enumerate().filter(|(_, x)| now.who.is_some_and(|w| x.who != Some(w)) == dim) {
                if near != Some(i) {
                    draw_mark(p, map, &f.layers[x.layer], x, shade, dim, false);
                }
            }
        }
        for (k, a, name) in f.zones.iter().filter(|z| now.side(z.0) && map.k > 6.0 && !z.2.starts_with("Zone")) {
            let q = area(a);
            let y = if (*k == 0) == name.starts_with("Right") { q.bottom() + 11.0 } else { q.top() - 11.0 };
            plate(ui, p, egui::pos2(q.center().x, y), name, 10.5, 160.0);
        }
        if shown.is_empty() && f.cells.is_empty() {
            plate(ui, p, map.to([52.5, 34.0]), if f.marks.iter().any(|x| now.mark(x)) { "Everything is switched off" } else { "Nothing in this part of the match" }, 14.0, 400.0);
        }
        near.map(|i| {
            let x = shown[i];
            draw_mark(p, map, &f.layers[x.layer], x, true, false, true);
            (dot_at(&f.layers[x.layer], x, map), x.tip.clone(), x.who)
        })
    }

    /// Play, and the match as a line: the momentum of both sides, the goals, and where the board stands.
    fn stats_time(&mut self, ui: &mut Ui, e: &Arc<library::Entry>, s: &mut StatsUi, d: &StatsData, v: &View, (from, to): (f32, f32)) {
        ui.add_space(8.0);
        let live = v.timed();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), if live { Sense::click() } else { Sense::hover() });
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, live, if s.playing { "Pause" } else { "Play" }));
            let h = if live { hover(ui, &resp) } else { 0.0 };
            ui.painter().circle_filled(r.center(), 21.0, if live { mix(ACCENT_HOVER, ACCENT, (h * 100.0) as u32) } else { BG_CONTROL });
            icon::paint(ui.painter(), r.center(), if s.playing { icon::PAUSE } else { icon::PLAY }, 21.0, true, if live { ON_PRIMARY } else { TEXT_MUTED });
            if live {
                if resp.clicked() {
                    s.play(d);
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Space");
            }
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), if live { Sense::click_and_drag() } else { Sense::hover() });
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, live, "Time line"));
            s.line = Some(r);
            let p = ui.painter_at(r);
            p.rect_filled(r, CONTROL_RADIUS as f32, BG_SURFACE);
            let (x0, x1) = (r.left() + 16.0, r.right() - 16.0);
            let x = |t: f32| x0 + (t / d.end).clamp(0.0, 1.0) * (x1 - x0);
            for (t, name) in d.clock.ticks().into_iter().filter(|t| t.0 <= d.end) {
                p.line_segment([egui::pos2(x(t), r.top() + 20.0), egui::pos2(x(t), r.bottom() - 6.0)], Stroke::new(1.0, BORDER_SUBTLE));
                p.text(egui::pos2(x(t), r.top() + 11.0), Align2::CENTER_CENTER, if name == "0" || name == "HT" { name } else { format!("{name}'") }, body(10.5), TEXT_MUTED);
            }
            let mid = r.top() + 44.0;
            let waves = [wave(&e.s, 0), wave(&e.s, 1)];
            let top = waves.iter().flatten().copied().fold(0.01f32, f32::max);
            for (k, dir) in [(0, -1.0f32), (1, 1.0)] {
                let pts: Vec<Pos2> = waves[k].iter().enumerate().map(|(i, w)| egui::pos2(x(i as f32), mid + dir * w / top * 21.0)).collect();
                if pts.len() > 1 {
                    p.add(area_mesh(&pts, mid, alpha(side_col(k), if live { 150 } else { 80 })));
                }
            }
            let head = s.t.unwrap_or(to).min(d.end);
            if live {
                // what is not on the board lies in the dark
                for (a, b) in [(0.0, from), (head, d.end)] {
                    if b - a > 0.05 {
                        p.rect_filled(Rect::from_min_max(egui::pos2(x(a), r.top() + 20.0), egui::pos2(x(b), r.bottom() - 4.0)), 0.0, alpha(BG_SURFACE, 175));
                    }
                }
            }
            for (side, min, _) in &e.s.goals {
                let c = egui::pos2(x(*min), if *side == 0 { r.top() + 27.0 } else { r.bottom() - 11.0 });
                p.circle(c, 5.5, STAGE_BALL, Stroke::new(2.5, side_col(*side)));
            }
            if !live {
                plate(ui, &p, egui::pos2(r.center().x, mid), "This stat counts the whole match", 12.0, r.width());
                return;
            }
            let hx = x(head);
            p.line_segment([egui::pos2(hx, r.top() + 6.0), egui::pos2(hx, r.bottom() - 4.0)], Stroke::new(2.0, TEXT_PRIMARY));
            p.circle_filled(egui::pos2(hx, r.top() + 11.0), 6.0, TEXT_PRIMARY);
            if s.t.is_some() || resp.dragged() {
                let g = p.layout_no_wrap(d.clock.name(head), semi(11.0), BG_BASE);
                let at = Rect::from_center_size(egui::pos2(hx.clamp(r.left() + 26.0, r.right() - 26.0), r.top() + 11.0), g.size() + Vec2::new(14.0, 4.0));
                p.rect_filled(at, at.height() / 2.0, TEXT_PRIMARY);
                p.galley(at.center() - g.size() / 2.0, g, BG_BASE);
            }
            if let Some(q) = resp.interact_pointer_pos() {
                if resp.clicked() || resp.dragged() || resp.drag_started() {
                    let t = ((q.x - x0) / (x1 - x0) * d.end).clamp(0.0, d.end);
                    s.playing = false;
                    // a click outside the chosen half opens the whole match
                    if t < from || t > to {
                        s.half = 0;
                    }
                    s.t = (t < d.end - 0.2).then_some(t);
                }
            }
            resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        });
    }

    /// The right side: which stat, what is on the board, who did it, and the figures.
    fn stats_panel(&mut self, ui: &mut Ui, e: &Arc<library::Entry>, s: &mut StatsUi, d: &StatsData, v: &View, now: &Now) {
        // a section is offered when it has something to show
        let open: Vec<usize> = (0..SECTIONS.len()).filter(|i| d.views.iter().any(|v| v.section == *i)).collect();
        let labels: Vec<&str> = open.iter().map(|i| SECTIONS[*i]).collect();
        if let Some(i) = tab_row(ui, &labels, open.iter().position(|i| *i == v.section).unwrap_or(0)) {
            if let Some(first) = d.views.iter().find(|x| x.section == open[i] && open[i] != v.section) {
                s.open(first.key);
            }
        }
        ui.add_space(8.0);
        pane_spacing(ui);
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let here: Vec<&View> = d.views.iter().filter(|x| x.section == v.section).collect();
            let names: Vec<&str> = here.iter().map(|x| x.name).collect();
            creator::chips(ui, &names, here.iter().position(|x| x.key == v.key).unwrap_or(0), |i| s.open(here[i].key));
        });
        if !v.layers().is_empty() {
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("On the board").font(semi(15.0)).color(TEXT_PRIMARY));
                for (i, l) in v.layers().iter().enumerate() {
                    let n = v.marks().iter().filter(|x| x.layer == i && now.mark(x) && now.who.is_none_or(|w| x.who == Some(w))).count();
                    let k = (v.key, l.name);
                    let on = !s.off.contains(&k);
                    if key_row(ui, l, now.side.unwrap_or(0), n, on) && !s.off.remove(&k) {
                        s.off.insert(k);
                    }
                }
            });
        }
        let who = leaders(d, v, now, &s.off);
        if !who.is_empty() {
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 22.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.label(RichText::new("Players").font(semi(15.0)).color(TEXT_PRIMARY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if s.who.is_some() && ui.add(egui::Label::new(RichText::new("Show all").font(semi(12.0)).color(ACCENT)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            s.who = None;
                        }
                    });
                });
                for (id, n) in who {
                    let Some(x) = d.people.get(&id) else { continue };
                    let on = s.who == Some(id);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &x.name));
                    let h = hover(ui, &resp);
                    let p = ui.painter();
                    if on || h > 0.0 {
                        p.rect_filled(r, TAG_RADIUS as f32, if on { BG_SELECTED } else { alpha(BG_HOVER, (h * 255.0) as u8) });
                    }
                    man(p, egui::pos2(r.left() + 18.0, r.center().y), 12.0, team_col(x.side), x.shirt, false);
                    let g = one_line(ui, &x.name, semi(13.0), TEXT_PRIMARY, r.width() - 90.0);
                    p.galley(egui::pos2(r.left() + 40.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                    p.text(egui::pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, n.to_string(), fig(17.0), TEXT_PRIMARY);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        s.who = if on { None } else { Some(id) };
                    }
                }
            });
        }
        if !v.figures.is_empty() {
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Whole match").font(semi(15.0)).color(TEXT_PRIMARY));
                let w = ui.available_width();
                let col = 74.0;
                let (r, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
                for k in 0..2 {
                    let g = one_line(ui, if k == 0 { &e.s.home_short } else { &e.s.away_short }, semi(11.5), TEXT_SECONDARY, w / 2.0 - 20.0);
                    let x = if k == 0 { r.left() + 13.0 } else { r.right() - g.size().x };
                    ui.painter().circle_filled(egui::pos2(x - 9.0, r.center().y), 4.0, side_col(k));
                    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                }
                for (i, (label, x)) in v.figures.iter().enumerate() {
                    let mut job = egui::text::LayoutJob::simple(label.clone(), body(12.0), TEXT_SECONDARY, w - 2.0 * col);
                    job.halign = Align::Center;
                    let g = ui.painter().layout_job(job);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(w, (g.size().y + 12.0).max(30.0)), Sense::hover());
                    if i > 0 {
                        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, BORDER_SUBTLE));
                    }
                    ui.painter().galley(egui::pos2(r.center().x, r.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                    for (k, t) in x.iter().enumerate() {
                        let g = one_line(ui, t, fig(if t.chars().count() > 7 { 13.5 } else { 16.0 }), TEXT_PRIMARY, col);
                        let x = if k == 0 { r.left() } else { r.right() - g.size().x };
                        ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                    }
                }
            });
        }
    }
}

impl StatsUi {
    fn span(&self, d: &StatsData) -> (f32, f32) {
        match self.half {
            1 => (0.0, d.half),
            2 => (d.half, d.end),
            _ => (0.0, d.end),
        }
    }
    fn play(&mut self, d: &StatsData) {
        self.playing = !self.playing;
        if self.playing && self.t.is_none() {
            self.t = Some(self.span(d).0);
        }
    }
}

/// Where the pointer's mark is, what it says, and whose it is.
type Tip = Option<(Pos2, [String; 2], Option<u64>)>;

fn nearest(layers: &[Layer], shown: &[&Mark], map: &Map, now: &Now, over: Option<Pos2>) -> Option<usize> {
    let q = over?;
    let mut best: Option<(usize, f32)> = None;
    for (i, x) in shown.iter().enumerate().filter(|(_, x)| now.who.is_none_or(|w| x.who == Some(w))) {
        let l = &layers[x.layer];
        let mut far = (dot_at(l, x, map).distance(q) - x.r * map.k).max(0.0);
        if let Some(to) = x.to {
            // a line is a little harder to hit than a dot
            far = far.min(seg_dist(q, map.to(x.from), map.to(to)) + 2.0);
        }
        if far < 10.0 && best.is_none_or(|b| far < b.1) {
            best = Some((i, far));
        }
    }
    best.map(|b| b.0)
}

/// The players with the most of what is on the board.
fn leaders(d: &StatsData, v: &View, now: &Now, off: &HashSet<(&'static str, &'static str)>) -> Vec<(u64, usize)> {
    let mut n: HashMap<u64, usize> = HashMap::new();
    match &v.body {
        Body::Network { passes, .. } => {
            for (_, _, a, b) in passes.iter().filter(|x| now.side(x.0) && now.time(x.1)) {
                *n.entry(*a).or_default() += 1;
                *n.entry(*b).or_default() += 1;
            }
        }
        _ if v.key == "goals" => {}
        _ => {
            for x in v.marks().iter().filter(|x| now.mark(x) && !off.contains(&(v.key, v.layers()[x.layer].name))) {
                if let Some(w) = x.who {
                    *n.entry(w).or_default() += 1;
                }
            }
        }
    }
    let mut out: Vec<_> = n.into_iter().filter(|x| d.people.contains_key(&x.0)).collect();
    out.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    // the chosen one stays in the list when others pass them
    let mine = now.who.and_then(|w| out.iter().position(|x| x.0 == w)).filter(|i| *i >= 6).map(|i| out[i]);
    out.truncate(6);
    out.extend(mine);
    out
}

/// One line of the key: the mark as it looks, its name, how many there are. A click switches it.
fn key_row(ui: &mut Ui, l: &Layer, side: usize, n: usize, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, on, l.name));
    let h = hover(ui, &resp);
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(r, TAG_RADIUS as f32, alpha(BG_HOVER, (h * 255.0) as u8));
    }
    let tile = Rect::from_min_size(egui::pos2(r.left() + 2.0, r.center().y - 12.0), Vec2::new(44.0, 24.0));
    p.rect_filled(tile, 8.0, if on { mix(BOARD_FELT, BG_BASE, 75) } else { BG_CONTROL });
    let col = if on { ink(l, side) } else { TEXT_MUTED };
    let (a, b) = (tile.left_center() + Vec2::new(8.0, 0.0), tile.right_center() - Vec2::new(8.0, 0.0));
    if l.line == Line::None {
        dot(p, tile.center(), 6.0, l.dot, col, alpha(BG_BASE, 170));
    } else {
        stroke_line(p, a, b, 6.0, l.line, col, false);
        match l.line {
            Line::Plain => dot(p, b, 3.5, l.dot, col, alpha(BG_BASE, 120)),
            Line::Arrow if l.dot != Dot::Disc => dot(p, b, 4.0, l.dot, col, alpha(BG_BASE, 120)),
            _ => dot(p, a, 3.5, l.dot, col, alpha(BG_BASE, 120)),
        }
    }
    let ink = if on { TEXT_PRIMARY } else { TEXT_MUTED };
    let g = one_line(ui, l.name, body(13.0), ink, r.width() - 100.0);
    let y = r.center().y - g.size().y / 2.0;
    let gw = g.size().x;
    p.galley(egui::pos2(r.left() + 56.0, y), g, ink);
    if !on {
        p.line_segment([egui::pos2(r.left() + 56.0, r.center().y), egui::pos2(r.left() + 56.0 + gw, r.center().y)], Stroke::new(1.0, TEXT_MUTED));
    }
    p.text(egui::pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, n.to_string(), fig(17.0), ink);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if on { "Click to hide" } else { "Click to show" }).clicked()
}

#[allow(clippy::too_many_arguments)]
fn draw_network(ui: &Ui, p: &egui::Painter, map: &Map, d: &StatsData, touches: &[(usize, f32, u64, P2)], passes: &[(usize, f32, u64, u64)], now: &Now, over: Option<Pos2>) -> Tip {
    let mut at: HashMap<u64, (f32, f32, f32)> = HashMap::new();
    for (_, _, id, q) in touches.iter().filter(|x| now.side(x.0) && now.time(x.1)) {
        let e = at.entry(*id).or_default();
        *e = (e.0 + q[0], e.1 + q[1], e.2 + 1.0);
    }
    let mut pairs: HashMap<(u64, u64), usize> = HashMap::new();
    for (_, _, a, b) in passes.iter().filter(|x| now.side(x.0) && now.time(x.1)) {
        *pairs.entry((*a.min(b), *a.max(b))).or_default() += 1;
    }
    let max = at.values().map(|v| v.2).fold(1.0, f32::max);
    // the order must not change from frame to frame
    let mut ids: Vec<u64> = at.keys().copied().collect();
    ids.sort_by_key(|id| (at[id].2 as u32, *id));
    let mut discs: Vec<(Pos2, f32)> = ids.iter().map(|id| (map.to([at[id].0 / at[id].2, at[id].1 / at[id].2]), ((1.5 + 0.9 * (at[id].2 / max).sqrt()) * map.k).max(8.0))).collect();
    spread(&mut discs, 0.95);
    let pos = |id: u64| ids.iter().position(|x| *x == id).map(|i| discs[i].0);
    let name = |id: u64| d.people.get(&id).map_or("", |x| x.name.as_str());
    let most = pairs.values().copied().max().unwrap_or(1) as f32;
    let mut links: Vec<_> = pairs.into_iter().filter(|x| x.1 >= 2).filter_map(|((a, b), n)| Some((a, b, n, pos(a)?, pos(b)?))).collect();
    links.sort_by_key(|x| (x.2, x.0, x.1));
    let men: Vec<(u64, Pos2, f32)> = ids.iter().zip(&discs).map(|(id, d)| (*id, d.0, d.1)).collect();
    let hit = over.and_then(|q| men.iter().rev().find(|x| x.1.distance(q) < x.2.max(9.0) + 2.0)).copied();
    let link = over.filter(|_| hit.is_none()).and_then(|q| links.iter().map(|x| (x, seg_dist(q, x.3, x.4))).filter(|x| x.1 < 6.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| *x.0));
    for x in &links {
        let k = x.2 as f32 / most;
        let mine = now.who.is_none_or(|w| x.0 == w || x.1 == w);
        let lit = link.is_some_and(|l| (l.0, l.1) == (x.0, x.1));
        let w = (0.12 + 0.95 * k) * map.k;
        if mine {
            p.line_segment([x.3, x.4], Stroke::new(w + 2.0, alpha(BG_BASE, 50)));
        }
        p.line_segment([x.3, x.4], Stroke::new(w.max(1.0), if lit { ACCENT } else { alpha(BOARD_CHALK, if mine { 70 + (150.0 * k) as u8 } else { 14 }) }));
    }
    for (id, c, r) in &men {
        let (side, shirt) = d.people.get(id).map_or((0, 0), |x| (x.side, x.shirt));
        man(p, *c, r.max(8.0), team_col(side), shirt, now.who == Some(*id) || hit.is_some_and(|h| h.0 == *id));
    }
    if map.k > 5.0 {
        let labels: Vec<(usize, String)> = ids.iter().enumerate().rev().map(|(i, id)| (i, name(*id).to_string())).collect();
        names(ui, p, &discs, &labels, 10.5, labels.len());
    }
    if let Some((id, c, _)) = hit {
        let n: usize = links.iter().filter(|x| x.0 == id || x.1 == id).map(|x| x.2).sum();
        return Some((c, [name(id).to_string(), format!("{:.0} touches · {n} passes given and received", at[&id].2)], Some(id)));
    }
    link.map(|x| (over.unwrap_or(x.3), [format!("{} and {}", name(x.0), name(x.1)), format!("{} passes between them", x.2)], None))
}

fn draw_men(ui: &Ui, p: &egui::Painter, map: &Map, d: &StatsData, men: &[Man], now: &Now, over: Option<Pos2>) -> Tip {
    let mut on: Vec<(&Man, Pos2, f32)> = men.iter().filter(|x| now.side(x.side)).map(|x| (x, map.to(x.at), ((1.0 + 2.2 * x.size) * map.k).max(6.0))).collect();
    // small ones on top, so none is lost under a big one
    on.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut discs: Vec<(Pos2, f32)> = on.iter().map(|x| (x.1, x.2)).collect();
    spread(&mut discs, 0.95);
    for (x, d) in on.iter_mut().zip(&discs) {
        x.1 = d.0;
    }
    let hit = over.and_then(|q| on.iter().rev().find(|x| x.1.distance(q) < x.2 + 2.0)).copied();
    for (x, c, r) in &on {
        let lit = hit.is_some_and(|h| h.0.id == x.id) || now.who == Some(x.id);
        man(p, *c, *r, team_col(x.side), if *r > 9.0 { d.people.get(&x.id).map_or(0, |x| x.shirt) } else { 0 }, lit);
    }
    // the best keep their name, as long as the plates do not lie on each other
    let labels: Vec<(usize, String)> = on.iter().take(if map.k > 5.0 { 16 } else { 5 }).enumerate().map(|(i, x)| (i, format!("{} {}", d.people.get(&x.0.id).map_or("", |x| x.name.as_str()), x.0.text))).collect();
    names(ui, p, &discs, &labels, 10.5, 0);
    hit.map(|(x, c, _)| (c, x.tip.clone(), Some(x.id)))
}

/// The frame of a chart inside the wood: room for the names on the left and below.
fn plot(inner: Rect) -> Rect {
    let k = inner.width() / 900.0;
    Rect::from_min_max(inner.min + Vec2::new((58.0 * k).max(34.0), (54.0 * k).max(34.0)), inner.max - Vec2::new((86.0 * k).max(44.0), (46.0 * k).max(28.0)))
}
fn text_size(inner: Rect) -> f32 {
    (inner.width() / 68.0).clamp(9.5, 14.0)
}

#[allow(clippy::too_many_arguments)]
fn draw_lines(p: &egui::Painter, inner: Rect, e: &library::Entry, d: &StatsData, series: &[Series], unit: &str, down: bool, decimals: usize, now: &Now, over: Option<Pos2>) -> Tip {
    let r = plot(inner);
    let f = text_size(inner);
    let grid = Stroke::new(1.0, alpha(BOARD_CHALK, 36));
    let wave = series.iter().any(|s| s.curve == Curve::Wave);
    let here: Vec<&Series> = series.iter().filter(|s| s.part == now.part && s.side.is_none_or(|k| now.side(k))).collect();
    // the scale is that of both sides, so it holds still when one is switched off
    let vals = || series.iter().filter(|s| s.part == now.part).flat_map(|s| s.pts.iter().filter_map(|q| q.1));
    let (lo, hi, step) = if unit == "%" {
        (0.0, 100.0, 25.0)
    } else {
        let (h, st) = nice(vals().fold(0.01, f32::max));
        (0.0, h, st)
    };
    let (t0, t1) = (now.from, if now.to > d.end || now.from > 0.0 || now.to >= d.half - 0.01 { if now.to < d.half && now.from == 0.0 && now.to >= d.half - 0.01 { d.half } else { d.end } } else { d.end });
    let x = |t: f32| r.left() + ((t - t0) / (t1 - t0).max(1.0)).clamp(0.0, 1.0) * r.width();
    let y = |v: f32| {
        let k = ((v - lo) / (hi - lo)).clamp(-1.0, 1.0);
        if wave { r.center().y - k * r.height() / 2.0 } else if down { r.top() + k * r.height() } else { r.bottom() - k * r.height() }
    };
    if wave {
        p.line_segment([r.left_center(), r.right_center()], Stroke::new(1.5, alpha(BOARD_CHALK, 120)));
    } else {
        let mut v = lo;
        while v <= hi + step * 0.01 {
            p.line_segment([egui::pos2(r.left(), y(v)), egui::pos2(r.right(), y(v))], grid);
            p.text(egui::pos2(r.left() - 8.0, y(v)), Align2::RIGHT_CENTER, tick(v, step), body(f), alpha(BOARD_CHALK, 190));
            v += step;
        }
        p.text(egui::pos2(r.left() - 8.0, r.top() - f * 1.6), Align2::LEFT_CENTER, unit, semi(f), alpha(BOARD_CHALK, 210));
    }
    for (t, name) in d.clock.ticks().into_iter().filter(|t| t.0 >= t0 && t.0 <= t1) {
        p.line_segment([egui::pos2(x(t), r.top()), egui::pos2(x(t), r.bottom())], grid);
        p.text(egui::pos2(x(t), r.bottom() + f * 1.3), Align2::CENTER_CENTER, if name == "HT" || name == "0" { name } else { format!("{name}'") }, body(f), alpha(BOARD_CHALK, 190));
    }
    for (side, min, text) in e.s.goals.iter().filter(|g| g.1 >= t0 && g.1 <= t1 && g.1 <= now.to) {
        let col = team_col(*side);
        p.line_segment([egui::pos2(x(*min), r.top()), egui::pos2(x(*min), r.bottom())], Stroke::new(1.2, alpha(col, 150)));
        let g = p.layout_no_wrap(text.rsplit(' ').next().unwrap_or("").to_string(), semi(f * 0.92), on(col));
        let q = Rect::from_center_size(egui::pos2(x(*min), r.top() - f * 0.9), g.size() + Vec2::new(12.0, 4.0));
        p.rect_filled(q, q.height() / 2.0, col);
        p.galley(q.center() - g.size() / 2.0, g, on(col));
    }
    let mut ends: Vec<(f32, String, Color32)> = vec![];
    for s in &here {
        let col = s.side.map_or(alpha(BOARD_CHALK, 200), team_col);
        let sign = if s.curve == Curve::Wave && s.side == Some(1) { -1.0 } else { 1.0 };
        let w = (inner.width() / 300.0).clamp(1.8, 3.4);
        // whole stretches: a window without a value is a gap
        let mut runs: Vec<Vec<(f32, f32)>> = vec![vec![]];
        let mut last: Option<(f32, f32)> = None;
        for (t, v) in &s.pts {
            let Some(v) = v.map(|v| v * sign) else {
                runs.push(vec![]);
                last = None;
                continue;
            };
            let run = runs.last_mut().unwrap();
            let step = s.curve == Curve::Step;
            if *t > now.to || *t > t1 + 0.5 {
                // up to where the time line stands
                if let Some((a, b)) = last {
                    let cut = now.to.min(t1);
                    if cut > a {
                        run.push((cut, if step { b } else { b + (v - b) * (cut - a) / (t - a).max(1e-3) }));
                    }
                }
                break;
            }
            if *t >= t0 {
                if let (true, Some((a, b))) = (run.is_empty(), last) {
                    run.push((t0, if step { b } else { b + (v - b) * (t0 - a) / (t - a).max(1e-3) }));
                }
                if let (true, Some(q)) = (step, run.last().copied()) {
                    run.push((*t, q.1));
                }
                run.push((*t, v));
            }
            last = Some((*t, v));
        }
        for run in runs.iter().filter(|q| !q.is_empty()) {
            let pts: Vec<Pos2> = run.iter().map(|q| egui::pos2(x(q.0), y(q.1))).collect();
            if pts.len() == 1 {
                p.circle_filled(pts[0], w * 1.4, col);
                continue;
            }
            match s.curve {
                Curve::Wave => {
                    p.add(area_mesh(&pts, r.center().y, alpha(col, 190)));
                }
                Curve::Step => {
                    p.add(area_mesh(&pts, r.bottom(), alpha(col, 34)));
                }
                _ => {}
            }
            if s.curve == Curve::Dashed {
                p.extend(Shape::dashed_line(&pts, Stroke::new(w * 0.7, col), 7.0, 5.0));
            } else {
                p.add(Shape::line(pts.clone(), Stroke::new(w, col)));
            }
            if run.len() < 9 && s.curve == Curve::Line {
                for q in &pts {
                    p.circle(*q, w * 1.7, col, Stroke::new(1.5, BG_BASE));
                }
            }
        }
        if let Some(q) = runs.iter().rev().find_map(|q| q.last()) {
            let at = if wave { r.center().y - sign * r.height() * 0.42 } else { y(q.1) };
            ends.push((at, if wave { s.name.clone() } else { format!("{} {:.decimals$}", s.name, q.1).trim().to_string() }, col));
        }
    }
    // names at the right end, pushed apart where the lines meet
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    // a long club name takes two lines
    let room = inner.right() - r.right() - 12.0;
    let longest = ends.iter().map(|x| x.1.split(' ').count()).max().unwrap_or(1);
    let gap = f * if longest > 2 { 3.6 } else { 2.5 };
    for i in 1..ends.len() {
        ends[i].0 = ends[i].0.max(ends[i - 1].0 + gap);
    }
    // back up from the lower edge, moving only those that need it
    let mut low = r.bottom();
    for x in ends.iter_mut().rev() {
        x.0 = x.0.min(low);
        low = x.0 - gap;
    }
    if let Some(x) = ends.first_mut() {
        x.0 = x.0.max(r.top());
    }
    for (at, name, col) in ends {
        let (n, v) = name.rsplit_once(' ').filter(|_| !wave).unwrap_or((&name, ""));
        let widest = n.split(' ').map(|w| p.layout_no_wrap(w.into(), semi(f * 0.9), col).size().x).fold(1.0, f32::max);
        let g = p.layout(n.into(), semi(f * 0.9 * (room / widest).min(1.0)), col, room);
        let gh = g.size().y;
        p.galley(egui::pos2(r.right() + 8.0, at - if v.is_empty() { gh / 2.0 } else { gh }), g, col);
        if !v.is_empty() {
            // the scale of pressing ends at 30
            let v = if down && v == "30" { "30+" } else { v };
            p.text(egui::pos2(r.right() + 8.0, at), Align2::LEFT_TOP, v, bold(f * 1.1), col);
        }
    }
    // the values under the pointer
    let q = over.filter(|q| r.expand(4.0).contains(*q))?;
    let t = (t0 + (q.x - r.left()) / r.width() * (t1 - t0)).clamp(t0, now.to.min(t1));
    p.line_segment([egui::pos2(x(t), r.top()), egui::pos2(x(t), r.bottom())], Stroke::new(1.0, BOARD_CHALK));
    let value = |s: &Series| {
        let i = s.pts.iter().rposition(|q| q.0 <= t);
        if s.curve == Curve::Step { i.and_then(|i| s.pts[i].1) } else {
            let j = s.pts.iter().position(|q| q.0 >= t);
            match (i, j) {
                (Some(i), Some(j)) => s.pts[if t - s.pts[i].0 < s.pts[j].0 - t { i } else { j }].1,
                (i, j) => i.or(j).and_then(|i| s.pts[i].1),
            }
        }
    };
    let line = here.iter().map(|s| format!("{} {}", s.name, value(s).map_or("–".into(), |v| format!("{v:.decimals$}")))).collect::<Vec<_>>().join(" · ");
    Some((egui::pos2(x(t), q.y), [d.clock.name(t), line], None))
}

fn draw_bars(ui: &Ui, p: &egui::Painter, inner: Rect, e: &library::Entry, rows: &[Bar], shared: bool, now: &Now) {
    let rows: Vec<&Bar> = rows.iter().filter(|r| r.part == now.part).collect();
    let k = inner.width() / 900.0;
    let r = inner.shrink2(Vec2::new(26.0 * k + 6.0, 18.0 * k + 6.0));
    let head_h = (44.0 * k).max(24.0);
    let mid_w = (r.width() * 0.25).max(104.0);
    let arm = (r.width() - mid_w) / 2.0;
    for side in 0..2 {
        let g = one_line(ui, if side == 0 { &e.s.home } else { &e.s.away }, semi((17.0 * k).clamp(11.0, 19.0)), TEXT_PRIMARY, arm - 20.0);
        let x = if side == 0 { r.left() + arm - g.size().x } else { r.right() - arm };
        let c = egui::pos2(if side == 0 { x - 12.0 } else { x + g.size().x + 12.0 }, r.top() + head_h / 2.0);
        p.circle_filled(c, 5.0, team_col(side));
        p.galley(egui::pos2(x, c.y - g.size().y / 2.0), g, TEXT_PRIMARY);
    }
    let h = ((r.height() - head_h) / rows.len().max(1) as f32).min(92.0 * k.max(0.6));
    let top = r.top() + head_h + ((r.height() - head_h) - h * rows.len() as f32) / 2.0;
    let f = (h * 0.36).clamp(9.5, 17.0 * k.max(0.75));
    let most = rows.iter().flat_map(|r| r.v).fold(0.0001f32, f32::max);
    // the figure stands at the outer end of its bar and must not leave the board
    let texts: Vec<[_; 2]> = rows.iter().map(|b| [0, 1].map(|i| p.layout_no_wrap(b.text[i].clone(), fig(f * 1.15), TEXT_PRIMARY))).collect();
    let room = texts.iter().flatten().map(|g| g.size().x).fold(0.0, f32::max) + 14.0;
    for (i, (b, text)) in rows.iter().zip(texts).enumerate() {
        let y = top + (i as f32 + 0.5) * h;
        if i > 0 {
            p.line_segment([egui::pos2(r.left(), y - h / 2.0), egui::pos2(r.right(), y - h / 2.0)], Stroke::new(1.0, alpha(BOARD_CHALK, 26)));
        }
        let x = r.center().x;
        // every line of a broken name in the middle
        let mut job = egui::text::LayoutJob::simple(b.label.clone(), semi(f), BOARD_CHALK, mid_w - 16.0);
        job.halign = Align::Center;
        let g = p.layout_job(job);
        if g.size().y > h {
            // no room for a second line
            let g = one_line(ui, &b.label, semi(f * 0.9), BOARD_CHALK, mid_w - 6.0);
            p.galley(egui::pos2(x - g.size().x / 2.0, y - g.size().y / 2.0), g, BOARD_CHALK);
        } else {
            p.galley(egui::pos2(x, y - g.size().y / 2.0), g, BOARD_CHALK);
        }
        let top = if shared { most } else { b.v[0].max(b.v[1]).max(0.0001) };
        for (side, g) in text.into_iter().enumerate() {
            let dir = if side == 0 { -1.0 } else { 1.0 };
            let from = x + dir * mid_w / 2.0;
            let len = (b.v[side] / top) * (arm - room);
            let bar = |l: f32| Rect::from_two_pos(egui::pos2(from, y - h * 0.24), egui::pos2(from + dir * l.max(3.0), y + h * 0.24));
            let col = team_col(side);
            // the lower figure steps back
            let quiet = b.v[side] < b.v[1 - side];
            p.rect_filled(bar(len), 5.0, alpha(col, if b.solid.is_some() { 90 } else if quiet { 150 } else { 255 }));
            if let Some(v) = b.solid {
                p.rect_filled(bar(v[side] / top * (arm - room)), 5.0, col);
            }
            let tx = from + dir * (len.max(3.0) + 9.0) - if side == 0 { g.size().x } else { 0.0 };
            let ink = if quiet { TEXT_SECONDARY } else { TEXT_PRIMARY };
            p.galley_with_override_text_color(egui::pos2(tx, y - g.size().y / 2.0), g, ink);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_scatter(ui: &Ui, p: &egui::Painter, inner: Rect, pts: &[Point], xl: &str, yl: &str, now: &Now, over: Option<Pos2>) -> Tip {
    let mut r = plot(inner);
    r.max.x = inner.right() - 30.0;
    let f = text_size(inner);
    r.max.y -= f * 1.4;
    let max = |i: usize| nice(pts.iter().map(|q| q.at[i]).fold(0.01, f32::max) * 1.04);
    let ((mx, sx), (my, sy)) = (max(0), max(1));
    // points on the axes stay whole
    let pad = f * 2.2;
    let at = |q: P2| egui::pos2(r.left() + pad + q[0] / mx * (r.width() - pad), r.bottom() - pad - q[1] / my * (r.height() - pad));
    let grid = Stroke::new(1.0, alpha(BOARD_CHALK, 36));
    let ink = alpha(BOARD_CHALK, 190);
    let mut v = 0.0;
    while v <= mx + sx * 0.01 {
        let x = at([v, 0.0]).x;
        p.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], grid);
        p.text(egui::pos2(x, r.bottom() + f), Align2::CENTER_CENTER, tick(v, sx), body(f), ink);
        v += sx;
    }
    v = 0.0;
    while v <= my + sy * 0.01 {
        let y = at([0.0, v]).y;
        p.line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], grid);
        p.text(egui::pos2(r.left() - 8.0, y), Align2::RIGHT_CENTER, tick(v, sy), body(f), ink);
        v += sy;
    }
    for i in 0..2 {
        let mut v: Vec<f32> = pts.iter().map(|q| q.at[i]).collect();
        v.sort_by(f32::total_cmp);
        if let Some(m) = v.get(v.len() / 2) {
            let line = if i == 0 { [egui::pos2(at([*m, 0.0]).x, r.top()), egui::pos2(at([*m, 0.0]).x, r.bottom())] } else { [egui::pos2(r.left(), at([0.0, *m]).y), egui::pos2(r.right(), at([0.0, *m]).y)] };
            p.extend(Shape::dashed_line(&line, Stroke::new(1.2, alpha(BOARD_CHALK, 120)), 6.0, 5.0));
        }
    }
    p.text(egui::pos2(r.center().x, r.bottom() + f * 2.6), Align2::CENTER_CENTER, xl, semi(f), BOARD_CHALK);
    p.text(egui::pos2(r.left() - 8.0, r.top() - f * 1.6), Align2::LEFT_CENTER, yl, semi(f), BOARD_CHALK);
    let shown: Vec<&Point> = pts.iter().filter(|q| q.side.is_none_or(|k| now.side(k))).collect();
    let rad = |q: &Point| if q.big { f * 0.62 } else { f * 0.38 };
    let near = over.and_then(|o| shown.iter().enumerate().map(|(i, q)| (i, at(q.at).distance(o))).filter(|x| x.1 < 12.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0));
    for (i, q) in shown.iter().enumerate() {
        let col = q.side.map_or(alpha(BOARD_CHALK, 90), team_col);
        p.circle(at(q.at), rad(q), col, Stroke::new(if near == Some(i) { 2.5 } else { 1.2 }, if near == Some(i) { ACCENT } else { alpha(BG_BASE, 170) }));
    }
    // names where there is room, the best first
    let mut named: Vec<&&Point> = shown.iter().filter(|q| !q.name.is_empty()).collect();
    named.sort_by(|a, b| (b.at[0] / mx + b.at[1] / my).total_cmp(&(a.at[0] / mx + a.at[1] / my)));
    let mut taken: Vec<Rect> = shown.iter().filter(|q| q.big).map(|q| Rect::from_center_size(at(q.at), Vec2::splat(rad(q) * 1.6))).collect();
    for q in named {
        let g = one_line(ui, &q.name, semi(f * 0.92), TEXT_PRIMARY, 140.0);
        let c = at(q.at);
        let d = rad(q) + 3.0;
        let spots = [Vec2::new(-g.size().x / 2.0, -d - g.size().y), Vec2::new(-g.size().x / 2.0, d), Vec2::new(d, -g.size().y / 2.0), Vec2::new(-d - g.size().x, -g.size().y / 2.0)];
        // a crowd on one spot: the names stand on top of each other above it
        let above = (1..5).map(|n| Vec2::new(-g.size().x / 2.0, -d - g.size().y * (n as f32 + 1.0)));
        let fit = spots.into_iter().chain(above).map(|o| Rect::from_min_size(c + o, g.size())).find(|t| r.expand2(Vec2::new(16.0, 0.0)).intersect(Rect::everything_right_of(r.left())).contains_rect(*t) && !taken.iter().any(|x| x.intersects(*t)));
        if let Some(t) = fit {
            p.galley(t.min, g, TEXT_PRIMARY);
            taken.push(t);
        }
    }
    near.map(|i| (at(shown[i].at), shown[i].tip.clone(), None))
}

#[allow(clippy::too_many_arguments)]
fn draw_mouths(ui: &Ui, p: &egui::Painter, inner: Rect, k: f32, s: &StatsUi, v: &View, marks: &[Mark], layers: &[Layer], keepers: &[String; 2], now: &Now, over: Option<Pos2>) -> Tip {
    // the team that is chosen is the one that shoots, as its colour says
    let sides: Vec<usize> = (0..2).filter(|k| now.side(*k)).collect();
    let mut tip = None;
    let h = inner.height() / sides.len() as f32;
    for (row, side) in sides.iter().enumerate() {
        let q = Rect::from_min_size(egui::pos2(inner.left(), inner.top() + row as f32 * h), Vec2::new(inner.width(), h)).shrink2(Vec2::new(20.0, 8.0));
        let f = text_size(inner) * 1.1;
        let line_y = q.bottom() - f * 1.2;
        // a goal is three times as wide as it is high; shots past it need room too
        let gw = ((line_y - q.top() - f * 2.4) / 1.8 * 3.0).min(q.width() / 1.75);
        let gh = gw / 3.0;
        let g = Rect::from_min_max(egui::pos2(q.center().x - gw / 2.0, line_y - gh), egui::pos2(q.center().x + gw / 2.0, line_y));
        p.rect_filled(Rect::from_min_max(egui::pos2(q.left(), line_y), egui::pos2(q.right(), line_y + 3.0)), 0.0, mix(BOARD_FELT, BOARD_CHALK, 70));
        for i in 1..18 {
            let x = egui::lerp(g.x_range(), i as f32 / 18.0);
            p.line_segment([egui::pos2(x, g.top()), egui::pos2(x, g.bottom())], Stroke::new(0.8, alpha(BOARD_CHALK, 44)));
        }
        for i in 1..6 {
            let y = egui::lerp(g.y_range(), i as f32 / 6.0);
            p.line_segment([egui::pos2(g.left(), y), egui::pos2(g.right(), y)], Stroke::new(0.8, alpha(BOARD_CHALK, 44)));
        }
        p.add(Shape::line(vec![g.left_bottom(), g.left_top(), g.right_top(), g.right_bottom()], Stroke::new((0.6 * k).max(3.0), BOARD_CHALK)));
        let at = |m: &Mark| egui::pos2(g.center().x - m.from[0] * gw / 2.0, (g.bottom() - m.from[1] * gh).max(q.top() + f * 2.4));
        let shown: Vec<&Mark> = marks.iter().filter(|x| x.side == *side && now.time(x.min) && !s.off.contains(&(v.key, layers[x.layer].name))).collect();
        let rad = |m: &Mark| (m.r * k).max(5.0);
        let mine = |m: &Mark| now.who.is_none_or(|w| m.who == Some(w));
        let near = over.and_then(|o| shown.iter().enumerate().filter(|(_, m)| mine(m)).map(|(i, m)| (i, at(m).distance(o) - rad(m))).filter(|x| x.1 < 6.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0));
        for (i, m) in shown.iter().enumerate() {
            let l = &layers[m.layer];
            let col = if mine(m) { ink(l, m.side) } else { ink(l, m.side).gamma_multiply(0.16) };
            let rim = if !mine(m) { Color32::TRANSPARENT } else if l.ink == Ink::Chalk { team_col(m.side) } else { alpha(BG_BASE, 170) };
            dot(p, at(m), rad(m), l.dot, col, rim);
            if near == Some(i) {
                p.circle_stroke(at(m), rad(m) + 4.0, Stroke::new(2.0, ACCENT));
                tip = Some((at(m), m.tip.clone(), m.who));
            }
        }
        let name = &keepers[1 - side];
        p.circle_filled(egui::pos2(q.left() + 5.0, q.top() + f), 4.5, team_col(1 - side));
        let t = one_line(ui, &format!("{} in goal", if name.is_empty() { "Goalkeeper" } else { name }), semi(f), TEXT_PRIMARY, q.width() - 20.0);
        p.galley(egui::pos2(q.left() + 16.0, q.top() + f - t.size().y / 2.0), t, TEXT_PRIMARY);
    }
    tip
}
