//! The action creator: a tactics board to draw a football move on, its timeline, and the 3D video made from it.
//! The move, its timing and the video's input are `matchhub::creator`; this file is the board and its controls.

use super::one_line;
use crate::style::*;
use crate::{icon, App};
use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use matchhub::creator::{self as mc, Body, Creation, Outcome, P2, Sim, Step, StepKind, Template};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    #[default]
    Move,
    Pass,
    Dribble,
    Run,
    Shot,
    Add(usize),
}
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Sel {
    #[default]
    None,
    Player(String),
    Step(usize),
}
/// What the pointer is doing on the board.
enum Drag {
    Player { id: String, off: P2 },
    Point { step: usize, at: usize },
    Line { player: String, pts: Vec<P2> },
}
/// Metres of felt round the pitch, and the wooden frame round that.
const RUNOFF: f32 = 3.5;
pub(super) const FRAME: f32 = 2.6;

#[derive(Default)]
pub struct CreatorUi {
    pub work: Option<Creation>,
    pub sim: Sim,
    pub tool: Tool,
    pub sel: Sel,
    pub t: f32,
    pub playing: bool,
    until: Option<f32>,
    pub tab: usize,
    undo: Vec<Creation>,
    redo: Vec<Creation>,
    /// what the last change was about: typing a name is one step back, not ten
    last: String,
    dirty_at: Option<f64>,
    drag: Option<Drag>,
    /// where the board was drawn last
    pub map: Option<Map>,
    grabbed_bar: Option<(usize, f32)>,
    saved: Vec<(String, String)>,
    /// designed characters: id and name
    cast: Vec<(String, String)>,
    felt: Option<egui::TextureHandle>,
    felt_job: Option<Arc<Mutex<Option<egui::ColorImage>>>>,
    #[cfg(not(target_os = "android"))]
    wide: Option<crate::recap_video::Format>,
    confirm: bool,
}

impl CreatorUi {
    pub fn pending(&self) -> bool {
        self.felt.is_none() && self.felt_job.is_some()
    }
    pub fn open(&mut self, c: Creation) {
        *self = CreatorUi { felt: self.felt.take(), felt_job: self.felt_job.take(), cast: std::mem::take(&mut self.cast), saved: std::mem::take(&mut self.saved), #[cfg(not(target_os = "android"))] wide: self.wide, ..Default::default() };
        self.sim = mc::simulate(&c);
        self.work = Some(c);
    }
    /// One change of the move: it can be undone, the timing is worked out again, and it is saved a moment later.
    pub fn edit(&mut self, about: &str, now: f64, f: impl FnOnce(&mut Creation)) {
        let Some(c) = &mut self.work else { return };
        let before = c.clone();
        f(c);
        c.normalise();
        if *c == before {
            return;
        }
        if about.is_empty() || about != self.last {
            self.undo.push(before);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last = about.into();
        self.dirty_at = Some(now);
        self.settle();
    }
    /// The board as a picture. It is painted on a worker the first time; None until then.
    pub(super) fn felt(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.felt.is_none() {
            match &self.felt_job {
                None => {
                    let slot: Arc<Mutex<Option<egui::ColorImage>>> = Default::default();
                    self.felt_job = Some(slot.clone());
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let img = felt();
                        *slot.lock().unwrap() = Some(img);
                        ctx.request_repaint();
                    });
                }
                Some(j) => {
                    if let Some(img) = j.lock().unwrap().take() {
                        self.felt = Some(ctx.load_texture("creator-felt", img, egui::TextureOptions::LINEAR));
                    }
                }
            }
        }
        self.felt.as_ref().map(|t| t.id())
    }

    fn settle(&mut self) {
        let Some(c) = &self.work else { return };
        self.sim = mc::simulate(c);
        self.t = self.t.min(self.sim.dur);
        self.confirm = false;
        match &self.sel {
            Sel::Player(id) if c.actor(id).is_none() => self.sel = Sel::None,
            Sel::Step(i) if *i >= c.steps.len() => self.sel = Sel::None,
            _ => {}
        }
    }
    fn step_back(&mut self, now: f64, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let (Some(c), Some(w)) = (from.pop(), self.work.as_mut()) {
            to.push(std::mem::replace(w, c));
            self.last.clear();
            self.dirty_at = Some(now);
            self.settle();
        }
    }
    fn pick(&mut self, tool: Tool) {
        self.tool = tool;
        self.playing = false;
        // the next touch happens where the ball is by then
        if matches!(tool, Tool::Pass | Tool::Dribble | Tool::Shot) {
            self.t = self.sim.free;
        }
    }
    /// Adds a step and plays just that one.
    fn add(&mut self, now: f64, s: Step) {
        let kind = s.kind;
        let n = self.work.as_ref().map_or(0, |c| c.steps.len());
        self.edit("", now, |c| c.steps.push(s));
        if self.work.as_ref().is_some_and(|c| c.steps.len() > n) {
            self.sel = Sel::Step(n);
            let (a, b) = self.sim.spans[n];
            self.t = a;
            self.until = Some(if kind == StepKind::Shot { self.sim.dur } else { b });
            self.playing = true;
            self.tab = 0;
        }
    }
    /// A pass to `q`: to the team-mate there, or into space for whoever is closest to it.
    pub fn pass_to(&mut self, now: f64, q: P2) {
        let Some(c) = &self.work else { return };
        let Some(owner) = c.owner_at_end() else { return };
        let side = c.actor(&owner).map_or(0, |p| p.side);
        let t = self.sim.free;
        let far = |i: usize| mc::dist(self.sim.pos(i, t), q);
        let others = || (0..c.players.len()).filter(|&i| c.players[i].id != owner);
        let hit = others().filter(|&i| far(i) < 2.6).min_by(|a, b| far(*a).total_cmp(&far(*b)));
        let mate = || others().filter(|&i| c.players[i].side == side && !c.players[i].keeper).min_by(|a, b| far(*a).total_cmp(&far(*b)));
        let Some(r) = hit.or_else(mate) else { return };
        let mut s = Step::new(StepKind::Pass, &owner);
        s.receiver = Some(c.players[r].id.clone());
        if hit.is_none() {
            s.path = vec![mc::on_pitch(q)];
        }
        // a man who just got the ball takes a moment before he passes it on
        if c.steps.iter().rev().find(|s| s.on_ball()).is_some_and(|s| s.kind == StepKind::Pass) {
            s.start = 0.3;
        }
        self.add(now, s);
    }
    pub fn shoot_at(&mut self, now: f64, q: P2) {
        let Some(c) = &self.work else { return };
        let Some(owner) = c.owner_at_end() else { return };
        let (Some(i), side) = (c.index(&owner), c.actor(&owner).map_or(0, |p| p.side)) else { return };
        let from = self.sim.pos(i, self.sim.free);
        let gx = if side == 0 { mc::L } else { 0.0 };
        // where the drawn line meets the goal line
        let dx = q[0] - from[0];
        let y = if dx.abs() > 0.5 && (gx - from[0]) / dx > 0.0 { from[1] + (q[1] - from[1]) * (gx - from[0]) / dx } else { q[1] };
        let u = (y - mc::W / 2.0) / 3.66 * if side == 0 { 1.0 } else { -1.0 };
        let mut s = Step::new(StepKind::Shot, &owner);
        if let Some(k) = &mut s.shot {
            k.u = u.clamp(-0.85, 0.85);
        }
        self.add(now, s);
    }
    pub fn line(&mut self, now: f64, player: &str, pts: &[P2], start: f32) {
        let Some(c) = &self.work else { return };
        let v = mc::simplify(pts, 0.7);
        if v.len() < 2 || mc::dist(v[0], *v.last().unwrap()) < 1.0 && v.len() == 2 {
            return;
        }
        // the man with the ball takes it along
        let kind = if self.tool == Tool::Dribble || (c.owner_at_end().as_deref() == Some(player) && start >= self.sim.free - 0.05) { StepKind::Dribble } else { StepKind::Run };
        let mut s = Step::new(kind, player);
        s.path = v[1..].to_vec();
        if kind == StepKind::Run {
            s.start = (start * 20.0).round() / 20.0;
        } else {
            s.pace = 2;
        }
        self.add(now, s);
    }
    fn dragging(&self, id: &str) -> bool {
        matches!(&self.drag, Some(Drag::Player { id: x, .. }) if x == id)
    }
}

fn label(c: &Creation, s: &Step) -> String {
    let who = |id: &str| c.actor(id).map(|p| if p.name.starts_with("Player ") || p.name.is_empty() { format!("No. {}", p.number) } else { p.name.split_whitespace().last().unwrap_or("").to_string() }).unwrap_or_default();
    match s.kind {
        StepKind::Pass => format!("{} passes to {}", who(&s.player), s.receiver.as_deref().map(who).unwrap_or_default()),
        StepKind::Dribble => format!("{} dribbles", who(&s.player)),
        StepKind::Run => format!("{} runs", who(&s.player)),
        StepKind::Shot => format!("{} shoots", who(&s.player)),
    }
}
fn step_col(k: StepKind) -> Color32 {
    match k {
        StepKind::Pass => ACCENT,
        StepKind::Dribble => SERIES_D,
        StepKind::Run => TEXT_PRIMARY,
        StepKind::Shot => SERIES_B,
    }
}

/// The felt and its frame as a picture: mown stripes, fibres, a wooden rim, the warm pool of a desk lamp.
fn felt() -> egui::ColorImage {
    const K: f32 = 11.0;
    let (w, h) = (((mc::L + 2.0 * (RUNOFF + FRAME)) * K) as usize, ((mc::W + 2.0 * (RUNOFF + FRAME)) * K) as usize);
    let hash = |x: u32, y: u32| {
        let mut n = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
        n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let mut px = Vec::with_capacity(w * h);
    let edge = FRAME * K;
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let rim = fx.min(fy).min(w as f32 - 1.0 - fx).min(h as f32 - 1.0 - fy);
            let (dx, dy) = (fx / w as f32 - 0.32, fy / h as f32 - 0.22);
            let lamp = 1.16 - 0.62 * (dx * dx * 1.3 + dy * dy).sqrt();
            let (c, k) = if rim < edge {
                // long grain along each bar, lighter on the inner lip
                let flat = fy.min(h as f32 - 1.0 - fy) < fx.min(w as f32 - 1.0 - fx);
                let (a, b) = if flat { (x as u32 / 26, y as u32) } else { (y as u32 / 26, x as u32) };
                let grain = hash(a, b * 7) * 0.5 + hash(a / 3, b) * 0.5;
                let lip = if rim > edge - 3.0 { 0.55 } else { 1.0 };
                (mix(BOARD_WOOD, BOARD_WOOD_2, (grain * 100.0) as u32), lip * (0.9 + 0.1 * hash(x as u32, y as u32)))
            } else {
                let mx = fx / K - FRAME - RUNOFF;
                let stripe = ((mx / (mc::L / 18.0)).floor() as i32).rem_euclid(2) == 0;
                let fibre = hash(x as u32, y as u32 / 3) * 0.6 + hash(x as u32 / 3, y as u32) * 0.4;
                let shade = ((rim - edge) / (1.6 * K)).clamp(0.0, 1.0);
                (if stripe { BOARD_FELT } else { BOARD_FELT_2 }, (0.86 + fibre * 0.24) * (0.62 + 0.38 * shade))
            };
            let k = k * lamp;
            let f = |v: u8| (v as f32 * k).clamp(0.0, 255.0) as u8;
            px.push(Color32::from_rgb(f(c.r()), f(c.g()), f(c.b())));
        }
    }
    egui::ColorImage::new([w, h], px)
}

/// Pitch metres to the board on screen and back.
#[derive(Clone, Copy)]
pub struct Map {
    r: Rect,
    /// points per metre
    pub(super) k: f32,
}
impl Map {
    pub fn new(r: Rect) -> Map {
        Map { r, k: r.width() / (mc::L + 2.0 * (RUNOFF + FRAME)) }
    }
    pub fn to(&self, p: P2) -> Pos2 {
        let o = RUNOFF + FRAME;
        egui::pos2(self.r.left() + (p[0] + o) * self.k, self.r.bottom() - (p[1] + o) * self.k)
    }
    pub(super) fn from(&self, q: Pos2) -> P2 {
        let o = RUNOFF + FRAME;
        [(q.x - self.r.left()) / self.k - o, (self.r.bottom() - q.y) / self.k - o]
    }
}
pub(super) const ASPECT: f32 = (mc::W + 2.0 * (RUNOFF + FRAME)) / (mc::L + 2.0 * (RUNOFF + FRAME));

pub(super) fn chalk(p: &egui::Painter, m: &Map) {
    let line = Stroke::new((0.17 * m.k).max(1.2), alpha(BOARD_CHALK, 215));
    let bx = |x0: f32, x1: f32, w: f32| Rect::from_two_pos(m.to([x0, mc::W / 2.0 - w / 2.0]), m.to([x1, mc::W / 2.0 + w / 2.0]));
    p.rect_stroke(Rect::from_two_pos(m.to([0.0, 0.0]), m.to([mc::L, mc::W])), 0.0, line, egui::StrokeKind::Middle);
    p.line_segment([m.to([mc::L / 2.0, 0.0]), m.to([mc::L / 2.0, mc::W])], line);
    p.circle_stroke(m.to([mc::L / 2.0, mc::W / 2.0]), 9.15 * m.k, line);
    p.circle_filled(m.to([mc::L / 2.0, mc::W / 2.0]), 0.35 * m.k, line.color);
    for (g, s) in [(0.0, 1.0), (mc::L, -1.0f32)] {
        p.rect_stroke(bx(g, g + s * 16.5, 40.32), 0.0, line, egui::StrokeKind::Middle);
        p.rect_stroke(bx(g, g + s * 5.5, 18.32), 0.0, line, egui::StrokeKind::Middle);
        let goal = bx(g, g - s * 2.2, 7.32);
        for i in 1..8 {
            let x = egui::lerp(goal.x_range(), i as f32 / 8.0);
            p.line_segment([egui::pos2(x, goal.top()), egui::pos2(x, goal.bottom())], Stroke::new(0.7, alpha(BOARD_CHALK, 60)));
        }
        p.rect_stroke(goal, 1.0, Stroke::new(line.width * 1.5, BOARD_CHALK), egui::StrokeKind::Middle);
        p.circle_filled(m.to([g + s * 11.0, mc::W / 2.0]), 0.3 * m.k, line.color);
        let a = (5.5f32 / 9.15).acos();
        let pts: Vec<Pos2> = (0..=20).map(|i| -a + 2.0 * a * i as f32 / 20.0).map(|x| m.to([g + s * (11.0 + 9.15 * x.cos()), mc::W / 2.0 + 9.15 * x.sin()])).collect();
        p.add(egui::Shape::line(pts, line));
    }
}

/// A step as coaches draw it: a pass is a straight line, a dribble a wavy one, a run dashed, a shot a thick arrow.
fn draw_step(p: &egui::Painter, m: &Map, kind: StepKind, pts: &[P2], lofted: bool, strong: bool, op: u8) {
    if pts.len() < 2 {
        return;
    }
    let col = alpha(step_col(kind), op);
    let w = (if kind == StepKind::Shot { 0.62 } else { 0.34 } * m.k).max(1.8) * if strong { 1.5 } else { 1.0 };
    let mut v: Vec<Pos2> = pts.iter().map(|q| m.to(*q)).collect();
    if lofted {
        // through the air: the line bends
        let (a, b) = (v[0], v[v.len() - 1]);
        let n = Vec2::new((b - a).y, -(b - a).x) * 0.13;
        let n = if n.y > 0.0 { -n } else { n };
        v = (0..=24).map(|i| i as f32 / 24.0).map(|k| a + (b - a) * k + n * 4.0 * k * (1.0 - k)).collect();
    }
    let n = v.len();
    // the head points along the last stretch, not along the last hair of a curve
    let tip = v[n - 1];
    let back = v.iter().rev().find(|q| (**q - tip).length() > 1.4 * m.k).copied().unwrap_or(v[0]);
    let d = (tip - back).normalized();
    let len = (1.5 * m.k).max(7.0) * if strong { 1.2 } else { 1.0 };
    v[n - 1] = tip - d * len * 0.6;
    let under = Stroke::new(w + 2.0, alpha(BG_BASE, op / 3));
    match kind {
        StepKind::Run => p.extend(egui::Shape::dashed_line(&v, Stroke::new(w, col), 1.3 * m.k, 0.9 * m.k)),
        StepKind::Dribble => {
            let mut at = 0.0;
            let mut o = vec![v[0]];
            for s in v.windows(2) {
                let (l, u) = ((s[1] - s[0]).length(), (s[1] - s[0]).normalized());
                for i in 1..=(l / 2.0).ceil().max(1.0) as usize {
                    let x = (i as f32 * 2.0).min(l);
                    o.push(s[0] + u * x + Vec2::new(-u.y, u.x) * ((at + x) / m.k * 2.4).sin() * 0.55 * m.k);
                }
                at += l;
            }
            p.add(egui::Shape::line(o.clone(), under));
            p.add(egui::Shape::line(o, Stroke::new(w, col)));
        }
        _ => {
            p.add(egui::Shape::line(v.clone(), under));
            p.add(egui::Shape::line(v, Stroke::new(w, col)));
        }
    }
    let side = Vec2::new(-d.y, d.x) * len * 0.55;
    p.add(egui::Shape::convex_polygon(vec![tip, tip - d * len + side, tip - d * len - side], col, Stroke::NONE));
}

fn puck(p: &egui::Painter, c: Pos2, r: f32, kit: &[String; 4], keeper: Option<Color32>, n: u32, glow: bool, chosen: bool) {
    let shirt = keeper.unwrap_or(hex(&kit[0]));
    let trim = if keeper.is_some() { BG_BASE } else { hex(&kit[1]) };
    p.circle_filled(c + Vec2::new(r * 0.16, r * 0.24), r * 1.06, alpha(BG_BASE, 120));
    if glow {
        p.circle_filled(c, r * 1.5, alpha(ACCENT, 70));
    }
    p.circle_filled(c, r, mix(BG_BASE, shirt, 28));
    p.circle_filled(c - Vec2::new(0.0, r * 0.07), r * 0.93, trim);
    p.circle_filled(c - Vec2::new(0.0, r * 0.07), r * 0.8, shirt);
    // light from the lamp on the upper left of the glaze
    p.add(egui::Shape::line((0..=10).map(|i| (200.0 + i as f32 * 6.0f32).to_radians()).map(|a| c - Vec2::new(0.0, r * 0.07) + Vec2::angled(a) * r * 0.68).collect(), Stroke::new((r * 0.09).max(1.0), alpha(TEXT_PRIMARY, 120))));
    p.text(c - Vec2::new(0.0, r * 0.05), egui::Align2::CENTER_CENTER, n.to_string(), bold((r * 0.92).max(8.0)), if keeper.is_some() { BG_BASE } else { trim });
    if chosen {
        p.circle_stroke(c, r * 1.22, Stroke::new(2.5, ACCENT));
    }
}

impl App {
    pub(crate) fn creator_screen(&mut self, ui: &mut Ui) {
        let mut s = std::mem::take(&mut self.creator);
        self.creator_open(ui, &mut s);
        self.creator_clock(ui, &mut s);
        let compact = self.class == crate::layout::Class::Compact;
        if compact {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                    self.creator_head(ui, &mut s);
                    self.creator_tools(ui, &mut s);
                    let w = ui.available_width();
                    self.creator_board(ui, &mut s, Vec2::new(w, w * ASPECT));
                    self.creator_time(ui, &mut s);
                    self.creator_panel(ui, &mut s);
                    ui.add_space(90.0);
                });
            });
        } else {
            self.creator_head(ui, &mut s);
            ui.add_space(6.0);
            let side = if ui.available_width() > 1000.0 { 332.0 } else { 270.0 };
            let (w, h) = (ui.available_width() - side - 18.0, ui.available_height());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.allocate_ui_with_layout(Vec2::new(w, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(w);
                    self.creator_tools(ui, &mut s);
                    let room = ui.available_height() - 148.0;
                    let bw = w.min(room.max(220.0) / ASPECT);
                    ui.vertical_centered(|ui| self.creator_board(ui, &mut s, Vec2::new(bw, bw * ASPECT)));
                    self.creator_time(ui, &mut s);
                });
                ui.allocate_ui_with_layout(Vec2::new(side, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(side);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(side - 10.0);
                        self.creator_panel(ui, &mut s);
                        ui.add_space(20.0);
                    });
                });
            });
        }
        if s.dirty_at.is_some_and(|t| self.now - t > 0.7) {
            self.creator_save(ui.ctx(), &mut s);
        } else if s.dirty_at.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(750));
        }
        self.creator = s;
    }

    fn creator_save(&mut self, ctx: &egui::Context, s: &mut CreatorUi) {
        s.dirty_at = None;
        let Some(c) = &s.work else { return };
        if let Err(e) = mc::save(&self.root, c) {
            self.toast(ctx, &format!("The action could not be saved: {e}"));
        }
        match s.saved.iter_mut().find(|x| x.0 == c.id) {
            Some(x) => x.1 = c.name.clone(),
            None => s.saved.insert(0, (c.id.clone(), c.name.clone())),
        }
    }
    /// Writes what is still waiting to be saved: called when the screen is left and when the app closes.
    pub fn creator_flush(&mut self) {
        if self.creator.dirty_at.take().is_some() {
            if let Some(c) = &self.creator.work {
                let _ = mc::save(&self.root, c);
            }
        }
    }
    fn fresh_id(s: &CreatorUi) -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        (0..).map(|i| format!("action-{}", t + i)).find(|id| !s.saved.iter().any(|x| x.0 == *id)).unwrap()
    }

    fn creator_open(&mut self, ui: &Ui, s: &mut CreatorUi) {
        if s.work.is_none() {
            s.saved = mc::list(&self.root);
            let last = s.saved.first().and_then(|x| mc::load(&self.root, &x.0));
            // the first visit opens on a finished move, to play with
            s.open(last.unwrap_or_else(|| Creation::new(&Self::fresh_id(s), Template::Example)));
        }
        if self.now - self.screen_t0 < 0.2 || s.cast.is_empty() && self.now - self.screen_t0 < 1.0 {
            // the designer may have made someone new since
            s.cast = mc::characters(&self.root).and_then(|v| v["characters"].as_array().map(|a| a.iter().filter_map(|x| Some((x["id"].as_str()?.to_string(), x["name"].as_str()?.to_string()))).collect())).unwrap_or_default();
        }
        s.felt(ui.ctx());
    }

    fn creator_clock(&mut self, ui: &Ui, s: &mut CreatorUi) {
        let typing = ui.ctx().egui_wants_keyboard_input();
        let ctrl = |k: egui::Key, shift: bool| !typing && ui.input_mut(|i| i.consume_key(if shift { egui::Modifiers::COMMAND | egui::Modifiers::SHIFT } else { egui::Modifiers::COMMAND }, k));
        // the longer shortcut first: Ctrl Z alone would also match it
        if ctrl(egui::Key::Z, true) || ctrl(egui::Key::Y, false) {
            s.step_back(self.now, true);
        } else if ctrl(egui::Key::Z, false) {
            s.step_back(self.now, false);
        }
        if !typing && !self.finder.open {
            let key = |k| ui.input(|i| i.modifiers.is_none() && i.key_pressed(k));
            for (k, t) in [(egui::Key::V, Tool::Move), (egui::Key::P, Tool::Pass), (egui::Key::D, Tool::Dribble), (egui::Key::R, Tool::Run), (egui::Key::S, Tool::Shot)] {
                if key(k) {
                    s.pick(t);
                }
            }
            if key(egui::Key::Space) {
                self.creator_play(s);
            }
            if key(egui::Key::Delete) || key(egui::Key::Backspace) {
                self.creator_remove(s);
            }
        }
        if s.playing {
            s.t += ui.input(|i| i.stable_dt).min(0.05);
            let end = s.until.unwrap_or(s.sim.dur);
            if s.t >= end {
                s.t = end;
                s.playing = false;
                s.until = None;
            }
            ui.ctx().request_repaint();
        }
    }
    fn creator_play(&mut self, s: &mut CreatorUi) {
        s.until = None;
        s.playing = !s.playing;
        if s.playing && s.t >= s.sim.dur - 0.02 {
            s.t = 0.0;
        }
    }
    fn creator_remove(&mut self, s: &mut CreatorUi) {
        match s.sel.clone() {
            Sel::Step(i) => s.edit("", self.now, |c| {
                if i < c.steps.len() {
                    c.steps.remove(i);
                }
            }),
            Sel::Player(id) => s.edit("", self.now, |c| c.remove_player(&id)),
            Sel::None => return,
        }
        s.sel = Sel::None;
    }

    fn creator_head(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        let now = self.now;
        let small = ui.available_width() < 620.0;
        eyebrow(ui, "Draw a move on the board, then watch it in 3D");
        ui.horizontal(|ui| {
            let mut name = s.work.as_ref().map(|c| c.name.clone()).unwrap_or_default();
            let w = if small { ui.available_width() - 150.0 } else { (ui.available_width() - 480.0).clamp(200.0, 620.0) };
            let r = ui.add(egui::TextEdit::singleline(&mut name).font(head(if small { 24.0 } else { 34.0 })).frame(egui::Frame::NONE).text_color(TEXT_PRIMARY).desired_width(w).hint_text("Name of the move").char_limit(60));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the move"));
            if r.changed() {
                s.edit("name", now, |c| c.name = name);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !small && cta(ui, "Make 3D video", true) {
                    s.tab = 2;
                }
                egui::ComboBox::from_id_salt("creator_new").selected_text("New").width(84.0).show_ui(ui, |ui| {
                    for (t, l) in Template::ALL {
                        if ui.selectable_label(false, l).clicked() {
                            self.creator_save(ui.ctx(), s);
                            let id = Self::fresh_id(s);
                            s.open(Creation::new(&id, t));
                            s.dirty_at = Some(now);
                        }
                    }
                });
                if s.saved.len() > 1 && !small {
                    egui::ComboBox::from_id_salt("creator_saved").selected_text("Saved moves").width(130.0).show_ui(ui, |ui| {
                        for (id, name) in s.saved.clone() {
                            let on = s.work.as_ref().is_some_and(|c| c.id == id);
                            if ui.selectable_label(on, &name).clicked() && !on {
                                self.creator_save(ui.ctx(), s);
                                match mc::load(&self.root, &id) {
                                    Some(c) => s.open(c),
                                    None => self.toast(ui.ctx(), "This move could not be read"),
                                }
                            }
                        }
                    });
                }
            });
        });
    }

    fn creator_tools(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        let (now, room) = (self.now, ui.available_width());
        let sides = s.work.as_ref().map(|c| [c.teams[0].name.clone(), c.teams[1].name.clone()]).unwrap_or_default();
        let add = [format!("+ {}", sides[0].chars().take(12).collect::<String>()), format!("+ {}", sides[1].chars().take(12).collect::<String>())];
        let tools = [(Tool::Move, "Move"), (Tool::Pass, "Pass"), (Tool::Dribble, "Dribble"), (Tool::Run, "Run"), (Tool::Shot, "Shot"), (Tool::Add(0), &add[0]), (Tool::Add(1), &add[1])];
        let row = |ui: &mut Ui, s: &mut CreatorUi, part: &[(Tool, &str)]| {
            for (t, l) in part {
                if chip(ui, l, s.tool == *t, true) {
                    s.pick(*t);
                }
            }
        };
        let back = |ui: &mut Ui, s: &mut CreatorUi| {
            if chip(ui, "Undo", false, true) {
                s.step_back(now, false);
            }
            if chip(ui, "Redo", false, true) {
                s.step_back(now, true);
            }
        };
        if room > 620.0 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                row(ui, s, &tools);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if chip(ui, "Redo", false, true) {
                        s.step_back(now, true);
                    }
                    if chip(ui, "Undo", false, true) {
                        s.step_back(now, false);
                    }
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                row(ui, s, &tools[..5]);
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                row(ui, s, &tools[5..]);
                back(ui, s);
            });
        }
        let shot = s.work.as_ref().is_some_and(|c| c.has_shot());
        let text = match s.tool {
            Tool::Pass | Tool::Dribble | Tool::Shot if shot => "The move ends with its shot. Delete the shot to play on.",
            Tool::Move => "Drag players into place. Click a player or a line to change it.",
            Tool::Pass => "Click a team-mate, or an empty spot for a pass into space.",
            Tool::Dribble => "Draw the way the player with the ball takes.",
            Tool::Run => "Draw from a player. The run starts at the time shown on the time line.",
            Tool::Shot => "Click where in the goal the shot goes.",
            Tool::Add(_) => "Click where the new player stands.",
        };
        ui.label(RichText::new(text).font(body(12.5)).color(TEXT_SECONDARY));
        ui.add_space(4.0);
    }

    fn creator_board(&mut self, ui: &mut Ui, s: &mut CreatorUi, size: Vec2) {
        let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Tactics board"));
        let m = Map::new(r);
        s.map = Some(m);
        if let Some(q) = resp.interact_pointer_pos().or(resp.hover_pos()) {
            self.creator_pointer(ui, s, &resp, &m, m.from(q));
        }
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        match &s.felt {
            Some(t) => {
                p.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), NO_TINT);
            }
            None => {
                p.rect_filled(r, 0.0, BOARD_FELT);
            }
        }
        chalk(&p, &m);
        let Some(c) = &s.work else { return };
        let t = s.t;
        for (i, x) in c.steps.iter().enumerate() {
            let on = s.sel == Sel::Step(i);
            let (_, end) = s.sim.spans[i];
            // what is over steps back, what comes is clear
            let op = if on { 255 } else if s.playing && t > end { 70 } else { 185 };
            draw_step(&p, &m, x.kind, &s.sim.lines[i], x.lofted, on, op);
            if on && matches!(x.kind, StepKind::Run | StepKind::Dribble | StepKind::Pass) {
                let ends: Vec<P2> = if x.path.is_empty() { s.sim.lines[i].last().copied().into_iter().collect() } else { x.path.clone() };
                for q in ends {
                    p.circle(m.to(q), 6.0, BG_BASE, Stroke::new(2.0, step_col(x.kind)));
                }
            }
        }
        if let Some(Drag::Line { pts, .. }) = &s.drag {
            draw_step(&p, &m, if s.tool == Tool::Dribble { StepKind::Dribble } else { StepKind::Run }, pts, false, true, 255);
        }
        let ball = s.sim.ball_at(t);
        let on_ball = |i: usize| ball[2] < 0.05 && mc::dist(s.sim.pos(i, t), [ball[0], ball[1]]) < 0.4;
        let rad = (1.75 * m.k).max(8.0);
        // the ones on the ball lie on top
        let mut order: Vec<usize> = (0..c.players.len()).collect();
        order.sort_by_key(|&i| (on_ball(i), s.sel == Sel::Player(c.players[i].id.clone())));
        for i in order {
            let a = &c.players[i];
            let at = m.to(s.sim.pos(i, t));
            let keeper = a.keeper.then_some(STAGE_KEEPER[a.side]);
            puck(&p, at, rad * if s.dragging(&a.id) { 1.15 } else { 1.0 }, &c.teams[a.side].kit, keeper, a.number, on_ball(i), s.sel == Sel::Player(a.id.clone()));
            if !a.name.starts_with("Player ") && !a.name.is_empty() && m.k > 5.0 {
                let g = one_line(ui, a.name.split_whitespace().last().unwrap_or(""), semi(10.5), TEXT_PRIMARY, 90.0);
                let plate = Rect::from_center_size(at + Vec2::new(0.0, rad + 9.0), g.size() + Vec2::new(8.0, 2.0));
                p.rect_filled(plate, 6.0, alpha(BG_BASE, 150));
                p.galley(plate.center() - g.size() / 2.0, g, TEXT_PRIMARY);
            }
        }
        // the ball sits at the edge of the puck that has it
        let held = (0..c.players.len()).find(|&i| on_ball(i));
        let b = m.to([ball[0], ball[1]]) + if held.is_some() { Vec2::new(rad * 0.95, -rad * 0.6) } else { Vec2::ZERO };
        let br = (0.75 * m.k).max(4.5);
        p.circle_filled(b + Vec2::new(1.0 + ball[2] * 2.0, 2.0 + ball[2] * 2.0), br, alpha(BG_BASE, 130));
        let bc = b - Vec2::new(0.0, ball[2] * m.k * 0.6);
        p.circle(bc, br * (1.0 + ball[2] * 0.09), STAGE_BALL, Stroke::new(1.0, BG_BASE));
        p.circle_filled(bc, br * 0.36, BG_BASE);
        // his own words, while the step is on
        if let Some((_, x)) = c.steps.iter().enumerate().filter(|(i, x)| !x.note.trim().is_empty() && t >= s.sim.spans[*i].0 && t < s.sim.spans[*i].1.max(s.sim.spans[*i].0 + 1.6)).last().filter(|_| s.playing) {
            let g = one_line(ui, x.note.trim(), semi(14.0), TEXT_PRIMARY, r.width() * 0.7);
            let plate = Rect::from_center_size(egui::pos2(r.center().x, r.bottom() - FRAME * m.k - 24.0), g.size() + Vec2::new(26.0, 12.0));
            p.rect_filled(plate, plate.height() / 2.0, alpha(BG_BASE, 215));
            p.galley(plate.center() - g.size() / 2.0, g, TEXT_PRIMARY);
        }
    }

    fn creator_pointer(&mut self, ui: &Ui, s: &mut CreatorUi, resp: &egui::Response, m: &Map, q: P2) {
        let now = self.now;
        let Some(c) = &s.work else { return };
        // where the press began: a drag is only noticed some points later
        let start = ui.input(|i| i.pointer.press_origin()).map(|o| m.from(o)).unwrap_or(q);
        let reach = 2.6f32.max(14.0 / m.k);
        let near = |at: P2, t: f32| nearest(c, &s.sim, at, t, reach);
        let inside = q[0] > -RUNOFF && q[0] < mc::L + RUNOFF && q[1] > -RUNOFF && q[1] < mc::W + RUNOFF;
        if s.tool == Tool::Move {
            if near(q, s.t).is_some() || resp.dragged() {
                ui.ctx().set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
        } else if inside {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if resp.drag_started() {
            s.last.clear();
            s.playing = false;
            match s.tool {
                Tool::Move => {
                    // a handle of the chosen line, or a player
                    if let Sel::Step(i) = s.sel {
                        let x = &c.steps[i];
                        let hs: Vec<P2> = if x.path.is_empty() { s.sim.lines[i].last().copied().into_iter().collect() } else { x.path.clone() };
                        if let (true, Some(at)) = (x.kind != StepKind::Shot, hs.iter().position(|h| mc::dist(*h, start) < reach * 0.7)) {
                            s.drag = Some(Drag::Point { step: i, at });
                        }
                    }
                    if let (None, Some(i)) = (&s.drag, near(start, s.t)) {
                        // players are put where the move begins
                        let (id, at) = (c.players[i].id.clone(), s.sim.pos(i, s.t));
                        let off = [at[0] - start[0], at[1] - start[1]];
                        if s.t > 0.0 && mc::dist(at, c.players[i].at) > 0.3 {
                            s.t = 0.0;
                            self.toast(ui.ctx(), "Players are placed at the start of the move");
                        } else {
                            s.sel = Sel::Player(id.clone());
                            s.drag = Some(Drag::Player { id, off });
                        }
                    }
                }
                Tool::Run => {
                    if let Some(i) = near(start, s.t) {
                        s.drag = Some(Drag::Line { player: c.players[i].id.clone(), pts: vec![s.sim.pos(i, s.t)] });
                    }
                }
                Tool::Dribble => {
                    if let Some(i) = c.owner_at_end().and_then(|o| c.index(&o)) {
                        s.drag = Some(Drag::Line { player: c.players[i].id.clone(), pts: vec![s.sim.pos(i, s.sim.free)] });
                    }
                }
                _ => {}
            }
        }
        if resp.dragged() {
            match &mut s.drag {
                Some(Drag::Line { pts, .. }) => {
                    if mc::dist(*pts.last().unwrap(), q) > 0.6 {
                        pts.push(mc::on_pitch(q));
                    }
                }
                Some(Drag::Player { id, off }) => {
                    let (id, at) = (id.clone(), mc::on_pitch([q[0] + off[0], q[1] + off[1]]));
                    s.edit("drag", now, |c| {
                        if let Some(p) = c.players.iter_mut().find(|p| p.id == id) {
                            p.at = at;
                        }
                    });
                }
                Some(Drag::Point { step, at }) => {
                    let (i, k) = (*step, *at);
                    s.edit("drag", now, |c| {
                        if let Some(x) = c.steps.get_mut(i) {
                            if x.path.is_empty() {
                                x.path.push(q);
                            } else if let Some(p) = x.path.get_mut(k) {
                                *p = q;
                            }
                        }
                    });
                }
                None => {}
            }
        }
        let (clicked, dropped) = (resp.clicked(), resp.drag_stopped());
        if dropped {
            match s.drag.take() {
                Some(Drag::Line { player, pts }) => return s.line(now, &player, &pts, s.t),
                Some(Drag::Point { step, .. }) => return self.creator_dropped(s, step, q),
                Some(_) => return,
                None => {}
            }
        }
        if !(clicked || dropped && matches!(s.tool, Tool::Pass | Tool::Shot | Tool::Add(_))) {
            return;
        }
        match s.tool {
            Tool::Pass if inside => s.pass_to(now, q),
            Tool::Shot => s.shoot_at(now, q),
            Tool::Dribble if inside => {
                if let Some(i) = s.work.as_ref().and_then(|c| c.index(&c.owner_at_end()?)) {
                    let (id, from) = (s.work.as_ref().unwrap().players[i].id.clone(), s.sim.pos(i, s.sim.free));
                    s.line(now, &id, &[from, q], s.sim.free);
                }
            }
            Tool::Add(side) if inside => {
                let mut id = None;
                s.edit("", now, |c| id = c.add_player(side, q));
                match id {
                    Some(id) => s.sel = Sel::Player(id),
                    None => self.toast(ui.ctx(), "This side already has eleven players"),
                }
            }
            Tool::Move | Tool::Run => {
                let Some(c) = &s.work else { return };
                let hit = nearest(c, &s.sim, q, s.t, reach).map(|i| c.players[i].id.clone());
                let line = || {
                    (0..c.steps.len()).filter_map(|i| s.sim.lines[i].windows(2).map(|w| seg_dist(q, w[0], w[1])).min_by(f32::total_cmp).map(|d| (i, d))).filter(|x| x.1 < 1.4f32.max(8.0 / m.k)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
                };
                s.sel = match hit {
                    Some(id) => Sel::Player(id),
                    None => line().map(Sel::Step).unwrap_or_default(),
                };
                if s.sel != Sel::None {
                    s.tab = 0;
                }
            }
            _ => {}
        }
    }
    /// The end of a pass let go over a player goes to his feet.
    fn creator_dropped(&mut self, s: &mut CreatorUi, i: usize, q: P2) {
        let Some(c) = &s.work else { return };
        let Some(x) = c.steps.get(i).filter(|x| x.kind == StepKind::Pass) else { return };
        let t = s.sim.spans[i].0;
        let near = (0..c.players.len()).filter(|&k| c.players[k].id != x.player).map(|k| (k, mc::dist(s.sim.pos(k, t), q))).filter(|x| x.1 < 2.6).min_by(|a, b| a.1.total_cmp(&b.1)).map(|k| c.players[k.0].id.clone());
        if let Some(id) = near {
            s.edit("drag", self.now, |c| {
                c.steps[i].receiver = Some(id);
                c.steps[i].path.clear();
            });
        }
    }

    /// Play, the clock, and every step as a bar: the ball in the first row, the runs under it.
    fn creator_time(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        ui.add_space(8.0);
        let now = self.now;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Space");
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if s.playing { "Pause" } else { "Play" }));
            let h = hover(ui, &resp);
            ui.painter().circle_filled(r.center(), 21.0, mix(ACCENT_HOVER, ACCENT, (h * 100.0) as u32));
            icon::paint(ui.painter(), r.center(), if s.playing { icon::PAUSE } else { icon::PLAY }, 21.0, true, ON_PRIMARY);
            if resp.clicked() {
                self.creator_play(s);
            }
            let Some(c) = s.work.clone() else { return };
            // runs share a row as long as they do not overlap
            let mut ends = [0.0f32; 3];
            let mut rows = vec![0usize; c.steps.len()];
            let mut runs: Vec<usize> = (0..c.steps.len()).filter(|&i| !c.steps[i].on_ball()).collect();
            runs.sort_by(|a, b| s.sim.spans[*a].0.total_cmp(&s.sim.spans[*b].0));
            for i in runs {
                let (a, b) = s.sim.spans[i];
                let k = (0..3).find(|&k| ends[k] <= a + 0.01).unwrap_or(2);
                ends[k] = b;
                rows[i] = k + 1;
            }
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 122.0), Sense::click_and_drag());
            let p = ui.painter_at(r);
            p.rect_filled(r, CONTROL_RADIUS as f32, BG_SURFACE);
            let span = s.sim.dur.max(6.0);
            let (x0, x1) = (r.left() + 14.0, r.right() - 14.0);
            let x = |t: f32| x0 + t / span * (x1 - x0);
            let every = if span > 20.0 { 5 } else { 1 };
            for i in (0..=span as usize).step_by(every) {
                p.line_segment([egui::pos2(x(i as f32), r.top() + 20.0), egui::pos2(x(i as f32), r.bottom() - 6.0)], Stroke::new(1.0, BORDER_SUBTLE));
                p.text(egui::pos2(x(i as f32), r.top() + 11.0), egui::Align2::CENTER_CENTER, format!("{i} s"), body(10.5), TEXT_MUTED);
            }
            let bar = |i: usize| {
                let (a, b) = s.sim.spans[i];
                Rect::from_min_max(egui::pos2(x(a), r.top() + 23.0 + rows[i] as f32 * 24.0), egui::pos2(x(b).max(x(a) + 10.0), r.top() + 23.0 + rows[i] as f32 * 24.0 + 20.0))
            };
            for (i, k) in c.steps.iter().enumerate() {
                let q = bar(i);
                let on = s.sel == Sel::Step(i);
                p.rect_filled(q, 6.0, mix(step_col(k.kind), BG_BASE, if on { 100 } else { 62 }));
                if on {
                    p.rect_stroke(q, 6.0, Stroke::new(2.0, TEXT_PRIMARY), egui::StrokeKind::Inside);
                }
                if q.width() > 34.0 {
                    let n = c.actor(&k.player).map_or(0, |a| a.number);
                    let word = match k.kind { StepKind::Pass => "Pass", StepKind::Dribble => "Dribble", StepKind::Run => "Run", StepKind::Shot => "Shot" };
                    let g = one_line(ui, &format!("{n} {word}"), semi(11.0), BG_BASE, q.width() - 8.0);
                    p.galley(egui::pos2(q.left() + 6.0, q.center().y - g.size().y / 2.0), g, BG_BASE);
                }
            }
            let hx = x(s.t);
            p.line_segment([egui::pos2(hx, r.top() + 6.0), egui::pos2(hx, r.bottom() - 4.0)], Stroke::new(2.0, TEXT_PRIMARY));
            p.circle_filled(egui::pos2(hx, r.top() + 11.0), 6.0, TEXT_PRIMARY);

            let to_t = |q: Pos2| ((q.x - x0) / (x1 - x0) * span).clamp(0.0, s.sim.dur);
            let hit = |q: Pos2| (0..c.steps.len()).rev().find(|&i| bar(i).expand(2.0).contains(q));
            if let Some(q) = resp.hover_pos() {
                if hit(q).is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }
            if let Some(q) = resp.interact_pointer_pos() {
                let t = to_t(q);
                if resp.drag_started() || resp.clicked() {
                    s.playing = false;
                    s.last.clear();
                    let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(q);
                    let on = hit(from);
                    if let Some(i) = on {
                        s.sel = Sel::Step(i);
                        s.tab = 0;
                        s.grabbed_bar = resp.drag_started().then_some((i, to_t(from) - c.steps[i].start));
                    }
                    if on.is_none() || resp.clicked() {
                        s.t = on.filter(|_| resp.clicked()).map_or(t, |i| s.sim.spans[i].0);
                    }
                }
                if resp.dragged() {
                    match s.grabbed_bar {
                        // later or earlier: a run by itself, a touch of the ball together with all that follow
                        Some((i, off)) => {
                            let v = (((q.x - x0) / (x1 - x0) * span - off).max(0.0) * 20.0).round() / 20.0;
                            s.edit("bar", now, |c| c.steps[i].start = v);
                        }
                        None => s.t = t,
                    }
                }
            }
            if resp.drag_stopped() {
                s.grabbed_bar = None;
            }
        });
    }

    fn creator_panel(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        if let Some(i) = tab_row(ui, &["Steps", "Teams", "Video"], s.tab) {
            s.tab = i;
        }
        ui.add_space(8.0);
        pane_spacing(ui);
        match s.tab {
            0 => self.creator_move(ui, s),
            1 => self.creator_teams(ui, s),
            _ => self.creator_video(ui, s),
        }
    }

    fn creator_move(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        let now = self.now;
        let Some(c) = s.work.clone() else { return };
        match s.sel.clone() {
            Sel::Step(i) if i < c.steps.len() => {
                let mut x = c.steps[i].clone();
                card(true).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(label(&c, &x)).font(semi(16.0)).color(TEXT_PRIMARY));
                    for (_, w) in s.sim.warnings.iter().filter(|w| w.0 == i) {
                        ui.label(RichText::new(w).font(body(12.0)).color(RATING_MID));
                    }
                    if x.kind != StepKind::Shot {
                        chips(ui, &Step::paces(x.kind), x.pace as usize, |k| x.pace = k as u8);
                    }
                    if x.kind == StepKind::Pass {
                        chips(ui, &["On the ground", "In the air"], x.lofted as usize, |k| x.lofted = k == 1);
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if x.kind == StepKind::Run { "Starts at" } else { "Pause before" }).font(body(13.0)).color(TEXT_SECONDARY));
                        ui.add(egui::DragValue::new(&mut x.start).speed(0.05).range(0.0..=60.0).fixed_decimals(2).suffix(" s"));
                    });
                    if let Some(k) = x.shot.as_mut() {
                        goal_mouth(ui, k);
                        let on = Outcome::ALL.iter().position(|o| o.0 == k.outcome).unwrap_or(0);
                        chips(ui, &Outcome::ALL.map(|o| o.1), on, |i| k.outcome = Outcome::ALL[i].0);
                        let bodies = [Body::Right, Body::Left, Body::Head];
                        chips(ui, &["Right foot", "Left foot", "Header"], bodies.iter().position(|b| *b == k.body).unwrap_or(0), |i| k.body = bodies[i]);
                    }
                    ui.label(RichText::new("In your words").font(body(12.0)).color(TEXT_SECONDARY));
                    let hint = match x.kind {
                        StepKind::Pass => "e.g. chipped over the top, first time",
                        StepKind::Shot => "e.g. left foot, top far corner",
                        _ => "e.g. sprints past the last defender",
                    };
                    let r = ui.add(egui::TextEdit::multiline(&mut x.note).desired_rows(2).desired_width(f32::INFINITY).font(body(14.0)).hint_text(hint).char_limit(90));
                    if r.lost_focus() {
                        let side = c.actor(&x.player).map_or(0, |a| a.side);
                        mc::read_note(&mut x, side, s.sim.lines[i].first().copied().unwrap_or_default());
                    }
                    ui.label(RichText::new("Shown in the video. Common words also set the step, such as sprint, chipped, first time, left foot, far post, saved.").font(body(11.5)).color(TEXT_MUTED));
                    if ghost(ui, "Delete step", true) {
                        self.creator_remove(s);
                    }
                });
                if s.sel == Sel::Step(i) && x != c.steps[i] {
                    s.edit(&format!("step{i}"), now, |c| {
                        if let Some(o) = c.steps.get_mut(i) {
                            *o = x;
                        }
                    });
                }
            }
            Sel::Player(id) if c.actor(&id).is_some() => {
                let mut a = c.actor(&id).cloned().unwrap();
                let before = a.clone();
                let mut owner = false;
                card(true).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut a.number).range(1..=99).speed(0.1));
                        ui.add(egui::TextEdit::singleline(&mut a.name).desired_width(ui.available_width() - 4.0).font(semi(15.0)).align(egui::Align2::LEFT_CENTER).hint_text("Name").char_limit(40));
                    });
                    ui.label(RichText::new("Character").font(body(12.0)).color(TEXT_SECONDARY));
                    let plain = if a.look.is_some() { "Own look" } else { "Standard look" };
                    let cur = a.character.as_ref().map(|id| s.cast.iter().find(|x| x.0 == *id).map(|x| x.1.clone()).unwrap_or("No longer there".into())).unwrap_or(plain.into());
                    egui::ComboBox::from_id_salt("creator_character").selected_text(cur).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
                        if ui.selectable_label(a.character.is_none(), plain).clicked() {
                            a.character = None;
                        }
                        for (id, name) in &s.cast {
                            if ui.selectable_label(a.character.as_ref() == Some(id), name).clicked() {
                                a.character = Some(id.clone());
                            }
                        }
                    });
                    if s.cast.is_empty() {
                        ui.label(RichText::new("Characters you design appear in this list.").font(body(11.5)).color(TEXT_MUTED));
                    }
                    switch(ui, &mut a.keeper, "Goalkeeper");
                    if c.owner == a.id {
                        ui.label(RichText::new("Starts with the ball").font(semi(13.0)).color(ACCENT));
                    } else if ghost(ui, "Give this player the ball", true) {
                        owner = true;
                    }
                    if ghost(ui, "Remove player", true) {
                        self.creator_remove(s);
                    }
                });
                if a != before || owner {
                    s.edit(&format!("player{id}"), now, |c| {
                        if a.keeper && !before.keeper {
                            c.players.iter_mut().filter(|p| p.side == a.side).for_each(|p| p.keeper = false);
                        }
                        if owner {
                            c.owner = id.clone();
                        }
                        if let Some(p) = c.players.iter_mut().find(|p| p.id == id) {
                            *p = a;
                        }
                    });
                }
            }
            _ => {}
        }
        let Some(c) = &s.work else { return };
        if c.steps.is_empty() {
            ui.label(RichText::new("Nothing drawn yet. Choose Pass, Dribble, Run or Shot above the board.").font(body(13.0)).color(TEXT_SECONDARY));
            return;
        }
        let mut order: Vec<usize> = (0..c.steps.len()).collect();
        order.sort_by(|a, b| s.sim.spans[*a].0.total_cmp(&s.sim.spans[*b].0));
        let mut go = None;
        for i in order {
            let x = &c.steps[i];
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label(c, x)));
            let h = hover(ui, &resp);
            let on = s.sel == Sel::Step(i);
            ui.painter().rect_filled(r, 12.0, if on { BG_SELECTED } else { mix(BG_CONTROL, BG_SURFACE, (h * 100.0) as u32) });
            ui.painter().rect_filled(Rect::from_min_size(r.min + Vec2::new(10.0, 10.0), Vec2::new(4.0, 18.0)), 2.0, step_col(x.kind));
            let warn = s.sim.warnings.iter().any(|w| w.0 == i);
            let g = one_line(ui, &label(c, x), semi(13.0), if warn { RATING_MID } else { TEXT_PRIMARY }, r.width() - 80.0);
            ui.painter().galley(egui::pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
            ui.painter().text(egui::pos2(r.right() - 12.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{:.1} s", s.sim.spans[i].0), body(12.0), TEXT_SECONDARY);
            if resp.clicked() {
                go = Some(i);
            }
        }
        if let Some(i) = go {
            s.sel = Sel::Step(i);
            s.t = s.sim.spans[i].0;
            s.playing = false;
        }
    }

    fn creator_teams(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        let now = self.now;
        let Some(c) = s.work.clone() else { return };
        for side in 0..2 {
            let mut t = c.teams[side].clone();
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(if side == 0 { "Attacks to the right" } else { "Attacks to the left" }).font(body(12.0)).color(TEXT_SECONDARY));
                ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(ui.available_width() - 4.0).font(semi(15.0)).align(egui::Align2::LEFT_CENTER).hint_text("Team name").char_limit(30));
                let cols = ((ui.available_width() + 6.0) / 38.0).floor().max(4.0) as usize;
                for part in mc::KITS.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (name, k) in part {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*name);
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
                            ui.painter().circle(r.center(), 13.0, hex(k[0]), Stroke::new(3.0, hex(k[1])));
                            if t.kit[0] == k[0] {
                                ui.painter().circle_stroke(r.center(), 15.5, Stroke::new(2.0, ACCENT));
                            }
                            if resp.clicked() {
                                // a team that still carries the name of its colour takes the new one
                                if mc::KITS.iter().any(|x| x.0 == t.name) {
                                    t.name = name.to_string();
                                }
                                t.kit = k.map(String::from);
                            }
                        }
                    });
                }
            });
            if t != c.teams[side] {
                s.edit(&format!("team{side}"), now, |c| c.teams[side] = t);
            }
        }
        let matches: Vec<(String, PathBuf)> = self.lib.entries.iter().map(|e| (format!("{} {}-{} {}", e.s.home_short, e.s.score[0], e.s.score[1], e.s.away_short), e.dir.join("recap_input.json"))).collect();
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Players from a match").font(semi(14.0)).color(TEXT_PRIMARY));
            ui.label(RichText::new("Names, numbers, kits and looks of both line-ups go onto the players on the board. The drawn move stays.").font(body(12.0)).color(TEXT_SECONDARY));
            if matches.is_empty() {
                ui.label(RichText::new("Open a match in Data Hub first.").font(body(12.0)).color(TEXT_MUTED));
                return;
            }
            egui::ComboBox::from_id_salt("creator_match").selected_text("Choose a match").width(ui.available_width() - 8.0).show_ui(ui, |ui| {
                for (name, file) in &matches {
                    if ui.selectable_label(false, name).clicked() {
                        let v = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
                        match v {
                            Some(v) => s.edit("", now, |c| {
                                c.take_match(&v);
                            }),
                            None => self.toast(ui.ctx(), "This match was built before recap videos: open it again to rebuild it"),
                        }
                    }
                }
            });
        });
        let mut shape = c.shape;
        switch(ui, &mut shape, "Other players move with the ball");
        if shape != c.shape {
            s.edit("", now, |c| c.shape = shape);
        }
    }

    #[cfg(target_os = "android")]
    fn creator_video(&mut self, ui: &mut Ui, _s: &mut CreatorUi) {
        ui.label(RichText::new("Videos are made in Data Hub on a computer.").font(body(13.0)).color(TEXT_SECONDARY));
    }
    #[cfg(not(target_os = "android"))]
    fn creator_video(&mut self, ui: &mut Ui, s: &mut CreatorUi) {
        use crate::recap_video::{self, Format};
        let now = self.now;
        let Some(c) = s.work.clone() else { return };
        let st = self.recap_job.lock().unwrap().clone();
        let mine = st.match_id == c.id;
        card(true).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("3D video").font(semi(16.0)).color(TEXT_PRIMARY));
            ui.label(RichText::new("The whole move is played by the 3D players as you drew it, then a replay and the reaction. It is made on this computer and takes a while.").font(body(12.5)).color(TEXT_SECONDARY));
            if mine && st.running {
                ui.add(egui::ProgressBar::new(st.frac).animate(st.frac == 0.0).desired_height(6.0).fill(ACCENT));
                ui.label(RichText::new(&st.line).font(body(12.0)).color(TEXT_SECONDARY));
                if ghost(ui, "Cancel", true) {
                    self.recap_job.lock().unwrap().cancel = true;
                }
                return;
            }
            if let (true, Some(e)) = (mine, &st.error) {
                ui.label(RichText::new(e.chars().take(300).collect::<String>()).font(body(12.0)).color(RATING_LOW));
            }
            let wide = s.wide.unwrap_or(Format::Wide);
            chips(ui, &["Wide 16:9", "Vertical 9:16"], (wide == Format::Vertical) as usize, |i| s.wide = Some([Format::Wide, Format::Vertical][i]));
            let mut board = c.board_first;
            switch(ui, &mut board, "Show it on the board first");
            if board != c.board_first {
                s.edit("", now, |c| c.board_first = board);
            }
            if let Some(why) = recap_video::missing_once() {
                ui.label(RichText::new(why).font(body(12.0)).color(TEXT_SECONDARY));
            } else if !c.steps.iter().any(|x| x.on_ball()) {
                ui.label(RichText::new("Draw at least one pass, dribble or shot first.").font(body(12.0)).color(TEXT_SECONDARY));
            } else if st.running {
                ui.label(RichText::new("Another video is being made.").font(body(12.0)).color(TEXT_SECONDARY));
            } else if cta(ui, "Make 3D video", true) {
                self.creator_save(ui.ctx(), s);
                recap_video::spawn_created(&self.root, &c, wide, &self.recap_job, ui.ctx());
            }
            let done = recap_video::out_path(&self.root, &c.id, wide);
            if done.is_file() {
                ui.horizontal(|ui| {
                    if ghost(ui, "Play video", true) {
                        recap_video::play(&done);
                    }
                    if ghost(ui, "Show in folder", true) {
                        super::reveal_in_file_manager(&done);
                    }
                });
            }
        });
        if s.saved.iter().any(|x| x.0 == c.id) && ghost(ui, if s.confirm { "Click again to delete" } else { "Delete this move" }, true) {
            if !std::mem::replace(&mut s.confirm, true) {
                return;
            }
            mc::delete(&self.root, &c.id);
            // what is open now is gone: the next one is read, or the example
            s.dirty_at = None;
            s.work = None;
        }
    }
}

/// A row of choices, broken over lines by width.
pub(super) fn chips(ui: &mut Ui, labels: &[&str], on: usize, mut pick: impl FnMut(usize)) {
    let max = ui.available_width();
    let wide = |ui: &Ui, l: &str| ui.painter().layout_no_wrap(l.to_string(), semi(scale::SMALL), TEXT_PRIMARY).size().x + 2.0 * ui.spacing().button_padding.x + 7.0;
    let mut i = 0;
    while i < labels.len() {
        let (mut j, mut w) = (i, 0.0);
        while j < labels.len() && (j == i || w + wide(ui, labels[j]) <= max) {
            w += wide(ui, labels[j]);
            j += 1;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for k in i..j {
                if chip(ui, labels[k], k == on, true) {
                    pick(k);
                }
            }
        });
        i = j;
    }
}

/// The goal as the shooter sees it: click where the ball goes.
fn goal_mouth(ui: &mut Ui, k: &mut mc::Shot) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, w * 0.42), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::Crosshair);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Where in the goal"));
    let p = ui.painter_at(r);
    p.rect_filled(r, 12.0, mix(BOARD_FELT, BG_BASE, 45));
    let gw = r.width() * 0.76;
    let gh = gw / 3.0;
    let g = Rect::from_min_max(egui::pos2(r.center().x - gw / 2.0, r.bottom() - 14.0 - gh), egui::pos2(r.center().x + gw / 2.0, r.bottom() - 14.0));
    for i in 1..16 {
        let x = egui::lerp(g.x_range(), i as f32 / 16.0);
        p.line_segment([egui::pos2(x, g.top()), egui::pos2(x, g.bottom())], Stroke::new(0.7, alpha(BOARD_CHALK, 60)));
    }
    for i in 1..6 {
        let y = egui::lerp(g.y_range(), i as f32 / 6.0);
        p.line_segment([egui::pos2(g.left(), y), egui::pos2(g.right(), y)], Stroke::new(0.7, alpha(BOARD_CHALK, 60)));
    }
    p.add(egui::Shape::line(vec![g.left_bottom(), g.left_top(), g.right_top(), g.right_bottom()], Stroke::new(4.0, BOARD_CHALK)));
    // the shooter's left is +1
    let at = egui::pos2(g.center().x - k.u * gw / 2.0, g.bottom() - k.z * gh);
    p.circle(at, 8.0, STAGE_BALL, Stroke::new(2.0, BG_BASE));
    if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
        k.u = ((g.center().x - q.x) / gw * 2.0).clamp(-1.28, 1.28);
        k.z = ((g.bottom() - q.y) / gh).clamp(0.0, 1.35);
        // a ball put outside the frame misses, one put back inside is a goal again
        let out = k.u.abs() > 1.06 || k.z > 1.06;
        if out && k.outcome != Outcome::OffTarget {
            k.outcome = Outcome::OffTarget;
        } else if !out && k.outcome == Outcome::OffTarget {
            k.outcome = Outcome::Goal;
        }
    }
}

fn nearest(c: &Creation, sim: &Sim, at: P2, t: f32, reach: f32) -> Option<usize> {
    (0..c.players.len()).map(|i| (i, mc::dist(sim.pos(i, t), at))).filter(|x| x.1 < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

fn seg_dist(p: P2, a: P2, b: P2) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let k = if l > 1e-6 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    mc::dist(p, [a[0] + dx * k, a[1] + dy * k])
}
