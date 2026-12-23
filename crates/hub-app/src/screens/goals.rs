//! The goals page of the match hub: every goal and the best chances replayed, in 3D where the computer can
//! draw it and from above everywhere else.

use super::one_line;
use crate::library;
use crate::replay::Play;
use crate::stage3d::{Camera, Head, Kit, Shot, View};
use crate::style::*;
use crate::App;
use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Look {
    Stage(View),
    Above,
}

/// The state of the replay: which play, where in it, and from where it is seen.
pub struct GoalPlay {
    pub idx: usize,
    pub t: f32,
    pub playing: bool,
    look: Look,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    slow: bool,
    names: bool,
}

impl Default for GoalPlay {
    fn default() -> Self {
        GoalPlay { idx: 0, t: 0.0, playing: true, look: Look::Stage(View::Broadcast), yaw: 0.0, pitch: 0.0, zoom: 1.0, slow: false, names: true }
    }
}

impl GoalPlay {
    /// Stops the replay at a moment, seen from "stand", "goal", "ball" or "above" (for pictures of it).
    pub fn show(&mut self, idx: usize, view: &str, t: f32) {
        self.idx = idx;
        self.t = t;
        self.playing = false;
        self.look = match view {
            "goal" => Look::Stage(View::Goal),
            "ball" => Look::Stage(View::Chase),
            "above" => Look::Above,
            _ => Look::Stage(View::Broadcast),
        };
    }

    fn start(&mut self, idx: usize) {
        self.idx = idx;
        self.t = 0.0;
        self.playing = true;
    }
}

impl App {
    pub(super) fn hub_goals(&mut self, ui: &mut Ui, e: &Arc<library::Entry>) {
        let slot = self.hub_side();
        let Some(d) = slot.get() else {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.5), Sense::hover());
            ui.painter().rect_filled(r, CARD_RADIUS as f32, alpha(BG_SURFACE, 120));
            return;
        };
        if d.plays.is_empty() {
            card(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(if d.has_packet { "No goals and no big chances to replay" } else { "This report was built without its event data" }).font(semi(15.0)).color(TEXT_PRIMARY));
                if !d.has_packet {
                    ui.label(RichText::new("Build the match again and its goals can be replayed here.").font(body(13.0)).color(TEXT_SECONDARY));
                }
            });
            return;
        }
        let n = d.plays.len();
        self.goal_play.idx = self.goal_play.idx.min(n - 1);
        let play = d.plays[self.goal_play.idx].clone();
        self.goal_clock(ui, &play, n);

        let avail = ui.available_width();
        let wide = avail >= 900.0;
        let list_w = if wide { (avail * 0.26).clamp(260.0, 340.0) } else { avail };
        let stage_w = if wide { avail - list_w - 16.0 } else { avail };
        // the picture and its controls fit the window without scrolling
        let room = (ui.clip_rect().bottom() - ui.cursor().top() - if stage_w < 700.0 { 168.0 } else { 104.0 }).max(300.0);
        let stage_h = if wide { room.min(stage_w * 0.72) } else { stage_w * 0.62 }.max(220.0);
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.allocate_ui_with_layout(Vec2::new(stage_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(stage_w);
                    self.goal_stage(ui, e, &play, stage_h);
                });
                ui.allocate_ui_with_layout(Vec2::new(list_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(list_w);
                    self.goal_list(ui, e, &d.plays);
                });
            });
        } else {
            self.goal_stage(ui, e, &play, stage_h);
            ui.add_space(12.0);
            self.goal_list(ui, e, &d.plays);
        }
    }

    /// Runs the replay clock and reads the keys: space plays, the arrows step through plays.
    fn goal_clock(&mut self, ui: &Ui, play: &Play, n: usize) {
        let typing = ui.ctx().egui_wants_keyboard_input();
        let (dt, space, left, right) = ui.input(|i| {
            let plain = !typing && i.modifiers.is_none();
            (i.stable_dt.min(0.05), plain && i.key_pressed(egui::Key::Space), plain && i.key_pressed(egui::Key::ArrowLeft), plain && i.key_pressed(egui::Key::ArrowRight))
        });
        let g = &mut self.goal_play;
        if space {
            if g.t >= play.dur {
                g.t = 0.0;
                g.playing = true;
            } else {
                g.playing = !g.playing;
            }
        }
        if left && g.idx > 0 {
            g.start(g.idx - 1);
        } else if right && g.idx + 1 < n {
            g.start(g.idx + 1);
        } else if g.playing {
            g.t = (g.t + dt * play.rate(g.t) * if g.slow { 0.45 } else { 1.0 }).min(play.dur);
            if g.t >= play.dur {
                g.playing = false;
            }
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn kits(&self, e: &library::Entry) -> [Kit; 2] {
        let c = [hex(&e.s.colours[0]), hex(&e.s.colours[1])];
        let far = |a: Color32, b: Color32| (a.r() as i32 - b.r() as i32).abs() + (a.g() as i32 - b.g() as i32).abs() + (a.b() as i32 - b.b() as i32).abs();
        // two sides in the same colour: the away side changes into white, or black against white
        let away = if far(c[0], c[1]) < 110 { if luminance(c[0]) > 0.6 { STAGE_KEEPER_SHORTS } else { STAGE_LINE } } else { c[1] };
        [(c[0], 0usize), (away, 1)].map(|(shirt, i)| Kit { shirt, shorts: if luminance(shirt) > 0.45 { mix(BG_CONTROL, shirt, 82) } else { mix(STAGE_LINE, shirt, 88) }, keeper: STAGE_KEEPER[i] })
    }

    fn goal_stage(&mut self, ui: &mut Ui, e: &Arc<library::Entry>, play: &Arc<Play>, h: f32) {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
        let kits = self.kits(e);
        let broken = if self.gl_stage { self.stage.error() } else { Some(String::new()) };
        let look = if broken.is_some() { Look::Above } else { self.goal_play.look };
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        let t = self.goal_play.t;
        match look {
            Look::Stage(view) => {
                let g = &mut self.goal_play;
                if resp.dragged() {
                    let d = resp.drag_delta();
                    g.yaw -= d.x * 0.006;
                    g.pitch = (g.pitch + d.y * 0.005).clamp(-0.6, 1.0);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                // Ctrl and the wheel, or a pinch, comes closer; the plain wheel still scrolls the page
                if resp.hovered() {
                    let z = ui.input(|i| i.zoom_delta());
                    g.zoom = (g.zoom / z).clamp(0.45, 2.2);
                }
                // hair, beard and skin tone from the portraits on this device
                let heads = play.actors.iter().map(|a| self.faces.find(a.id, &a.full).and_then(|p| p.look.as_ref()).map(Head::of).unwrap_or_default()).collect();
                let g = &mut self.goal_play;
                let cam = Camera::of(play, t, view, g.yaw, g.pitch, g.zoom);
                p.rect_filled(r, CARD_RADIUS as f32, STAGE_FAR);
                p.add(self.stage.paint(r, Shot::new(play, t, cam, kits, heads), CARD_RADIUS as f32, 1.0));
                if self.goal_play.names {
                    self.name_tags(ui, &p, r, play, t, |q, z| cam.project(r, [q[0], q[1], z]));
                }
            }
            Look::Above => {
                above(ui, &p, r, play, t, &kits);
                if self.goal_play.names {
                    let map = above_map(r, play);
                    self.name_tags(ui, &p, r, play, t, |q, z| Some(map(q) - Vec2::new(0.0, z * 5.0)));
                }
            }
        }
        if resp.clicked() {
            if t >= play.dur {
                self.goal_play.t = 0.0;
                self.goal_play.playing = true;
            } else {
                self.goal_play.playing = !self.goal_play.playing;
            }
        }
        self.score_bug(ui, &p, r, e, play, t);
        p.rect_stroke(r, CARD_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
        ui.add_space(8.0);
        self.goal_controls(ui, play, broken.is_none());
        let why = match &broken {
            Some(b) if !b.is_empty() => format!("This graphics driver cannot draw the 3D view ({}), so the replay is shown from above. ", b.chars().take(80).collect::<String>()),
            _ => String::new(),
        };
        let line = if play.set != crate::replay::SetPiece::Open || play.ball.len() < 2 { "" } else { ", from their average position in this match" };
        let shot = if play.placed { "" } else { " Where in the goal the shot went is not recorded and is estimated." };
        ui.label(RichText::new(format!("{why}Every touch happens where it was recorded. Speed, the goalkeeper and the players off the ball are reconstructed{line}.{shot}")).font(body(12.0)).color(TEXT_MUTED));
        if !why.is_empty() && ghost(ui, "Try 3D again", true) {
            self.stage.retry();
        }
    }

    /// Names over the players of the move; the one on the ball in lime.
    fn name_tags(&self, ui: &Ui, p: &egui::Painter, r: Rect, play: &Play, t: f32, at: impl Fn([f32; 2], f32) -> Option<Pos2>) {
        let b = play.ball_at(t);
        let near = play.actors.iter().enumerate().filter(|(_, a)| a.involved).map(|(i, a)| (i, (a.at(t)[0] - b[0]).hypot(a.at(t)[1] - b[1]))).min_by(|x, y| x.1.total_cmp(&y.1)).filter(|x| x.1 < 2.2 && b[2] < 2.6).map(|x| x.0);
        // clear of the scoreboard and the caption
        let mut taken: Vec<Rect> = vec![Rect::from_min_size(r.min, Vec2::new(330.0, 50.0)), Rect::from_center_size(egui::pos2(r.center().x, r.bottom() - 34.0), Vec2::new(300.0, 40.0))];
        let mut order: Vec<usize> = (0..play.actors.len()).filter(|i| play.actors[*i].involved).collect();
        order.sort_by_key(|i| near != Some(*i));
        for i in order {
            let a = &play.actors[i];
            let Some(c) = at(a.at(t), 2.55) else { continue };
            let on = near == Some(i);
            let g = one_line(ui, &a.name, semi(if on { 13.0 } else { 11.0 }), if on { ON_PRIMARY } else { TEXT_PRIMARY }, 150.0);
            let plate = Rect::from_center_size(c - Vec2::new(0.0, 8.0), g.size() + Vec2::new(14.0, 6.0));
            // a tag that would cover another, or leave the picture, is left out
            if !r.shrink(8.0).contains_rect(plate) || taken.iter().any(|x| x.intersects(plate)) {
                continue;
            }
            taken.push(plate);
            p.rect_filled(plate, plate.height() / 2.0, if on { ACCENT } else { alpha(BG_BASE, 170) });
            let col = if on { ON_PRIMARY } else { TEXT_PRIMARY };
            p.galley(plate.center() - g.size() / 2.0, g, col);
        }
    }

    /// The scoreboard in the corner, and what happens right now at the foot of the picture.
    #[allow(clippy::too_many_arguments)]
    fn score_bug(&self, ui: &Ui, p: &egui::Painter, r: Rect, e: &library::Entry, play: &Play, t: f32) {
        // the score before this goal, one more once the ball is in
        let upto = self.goal_play.idx;
        let slot = self.hub_side();
        let plays = slot.get().map(|d| &d.plays[..]).unwrap_or_default();
        let in_net = play.goal && t >= play.hit_t;
        let line = if play.goal {
            let before = |side: usize| plays[..upto].iter().filter(|x| x.goal && x.side == side).count() + (in_net && play.side == side) as usize;
            // own goals are not among the plays: show the running score only when it is complete
            if plays.iter().filter(|x| x.goal).count() == e.s.goals.len() { format!("{} {}–{} {}", e.s.home_short, before(0), before(1), e.s.away_short) } else { format!("{} v {}", e.s.home_short, e.s.away_short) }
        } else {
            format!("{} v {}", e.s.home_short, e.s.away_short)
        };
        let a = p.layout_no_wrap(play.minute.clone(), semi(13.0), ON_PRIMARY);
        let b = one_line(ui, &line, semi(13.0), TEXT_PRIMARY, r.width() - 110.0);
        let bug = Rect::from_min_size(r.min + Vec2::splat(14.0), Vec2::new(a.size().x + b.size().x + 38.0, 30.0));
        p.rect_filled(bug, 15.0, alpha(BG_BASE, 215));
        let lime = Rect::from_min_size(bug.min, Vec2::new(a.size().x + 18.0, 30.0));
        p.rect_filled(lime, 15.0, ACCENT);
        p.galley(egui::pos2(lime.left() + 9.0, bug.center().y - a.size().y / 2.0), a.clone(), ON_PRIMARY);
        p.galley(egui::pos2(lime.right() + 9.0, bug.center().y - b.size().y / 2.0), b, TEXT_PRIMARY);
        if let Some(st) = play.steps.get(play.step_at(t)).filter(|s| t >= s.t) {
            let big = t >= play.hit_t;
            let k = if still() { 1.0 } else { ease_out((t - st.t) / 0.18) };
            let g = one_line(ui, &st.text, if big { head(30.0) } else { semi(15.0) }, TEXT_PRIMARY, r.width() - 60.0);
            let plate = Rect::from_center_size(egui::pos2(r.center().x, r.bottom() - 34.0 + (1.0 - k) * 6.0), g.size() + Vec2::new(32.0, 14.0));
            p.rect_filled(plate, plate.height() / 2.0, if big && play.goal { ACCENT } else { alpha(BG_BASE, 215) });
            let col = if big && play.goal { ON_PRIMARY } else { TEXT_PRIMARY };
            let g = one_line(ui, &st.text, if big { head(30.0) } else { semi(15.0) }, col, r.width() - 60.0);
            p.galley(plate.center() - g.size() / 2.0, g, col);
        }
        if !self.goal_play.playing && t <= 0.0 {
            let c = r.center();
            p.circle_filled(c, 34.0, alpha(BG_BASE, 190));
            triangle(p, c + Vec2::new(3.0, 0.0), 14.0, TEXT_PRIMARY);
        }
    }

    fn goal_controls(&mut self, ui: &mut Ui, play: &Play, stage: bool) {
        let g = &mut self.goal_play;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let ended = g.t >= play.dur;
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Space");
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if g.playing { "Pause" } else { "Play" }));
            let t = hover(ui, &resp);
            ui.painter().circle_filled(r.center(), 21.0, mix(ACCENT_HOVER, ACCENT, (t * 100.0) as u32));
            if g.playing {
                for x in [-5.0, 5.0] {
                    ui.painter().rect_filled(Rect::from_center_size(r.center() + Vec2::new(x, 0.0), Vec2::new(4.5, 15.0)), 1.5, ON_PRIMARY);
                }
            } else {
                triangle(ui.painter(), r.center() + Vec2::new(2.0, 0.0), 9.0, ON_PRIMARY);
            }
            if resp.clicked() {
                if ended {
                    g.t = 0.0;
                }
                g.playing = !g.playing || ended;
            }
            // the time line, with a mark for every step of the move
            let views: &[(Look, &str)] = if stage { &[(Look::Stage(View::Broadcast), "Stand"), (Look::Stage(View::Goal), "Goal"), (Look::Stage(View::Chase), "Ball"), (Look::Above, "Above")] } else { &[] };
            let compact = ui.available_width() < 640.0;
            let right_w = if compact { 0.0 } else { views.len() as f32 * 74.0 + 190.0 };
            let (bar, resp) = ui.allocate_exact_size(Vec2::new((ui.available_width() - right_w).max(120.0), 44.0), Sense::click_and_drag());
            let line = Rect::from_center_size(bar.center(), Vec2::new(bar.width() - 12.0, 6.0));
            ui.painter().rect_filled(line, 3.0, BG_CONTROL);
            let x = |t: f32| line.left() + t / play.dur * line.width();
            ui.painter().rect_filled(Rect::from_min_max(line.min, egui::pos2(x(g.t), line.bottom())), 3.0, ACCENT);
            for s in &play.steps {
                let shot = (s.t - play.hit_t).abs() < 0.01;
                ui.painter().circle_filled(egui::pos2(x(s.t.max(0.0)), line.center().y), if shot { 5.0 } else { 3.0 }, if s.t <= g.t { ACCENT } else { TEXT_MUTED });
            }
            ui.painter().circle_filled(egui::pos2(x(g.t), line.center().y), if resp.hovered() || resp.dragged() { 9.0 } else { 7.0 }, TEXT_PRIMARY);
            if let (true, Some(q)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
                g.t = ((q.x - line.left()) / line.width()).clamp(0.0, 1.0) * play.dur;
                g.playing = false;
            }
            if !compact {
                Self::goal_views(ui, g, views);
            }
        });
        if ui.available_width() < 700.0 {
            ui.horizontal(|ui| {
                let views: &[(Look, &str)] = if stage { &[(Look::Stage(View::Broadcast), "Stand"), (Look::Stage(View::Goal), "Goal"), (Look::Stage(View::Chase), "Ball"), (Look::Above, "Above")] } else { &[] };
                Self::goal_views(ui, g, views);
            });
        }
    }

    fn goal_views(ui: &mut Ui, g: &mut GoalPlay, views: &[(Look, &str)]) {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (look, label) in views {
            if chip(ui, label, g.look == *look, true) {
                g.look = *look;
                (g.yaw, g.pitch, g.zoom) = (0.0, 0.0, 1.0);
            }
        }
        if chip(ui, "Slow", g.slow, true) {
            g.slow = !g.slow;
        }
        if chip(ui, "Names", g.names, true) {
            g.names = !g.names;
        }
    }

    fn goal_list(&mut self, ui: &mut Ui, e: &library::Entry, plays: &[Arc<Play>]) {
        pane_spacing(ui);
        let mut chances = false;
        let kits = self.kits(e);
        for (i, x) in plays.iter().enumerate() {
            if !x.goal && !chances {
                chances = true;
                ui.add_space(6.0);
                ui.label(RichText::new("Best chances missed").font(semi(13.0)).color(TEXT_SECONDARY));
            }
            let on = i == self.goal_play.idx;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", x.scorer, x.minute)));
            let t = hover(ui, &resp);
            let p = ui.painter();
            p.rect_filled(r, CONTROL_RADIUS as f32, if on { BG_SELECTED } else { mix(BG_CONTROL, BG_SURFACE, (t * 100.0) as u32) });
            if on {
                p.rect_stroke(r, CONTROL_RADIUS as f32, Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside);
            }
            // the shirt they wear in the picture
            let col = kits[x.side].shirt;
            p.rect_filled(Rect::from_min_size(egui::pos2(r.left() + 12.0, r.top() + 14.0), Vec2::new(4.0, 32.0)), 2.0, col);
            let min = p.layout_no_wrap(x.minute.clone(), fig(if x.minute.len() > 4 { 13.5 } else { 18.0 }), TEXT_PRIMARY);
            p.galley(egui::pos2(r.left() + 26.0, r.center().y - min.size().y / 2.0), min, TEXT_PRIMARY);
            let max = r.width() - 88.0;
            let how = if x.goal {
                sentence_case(&x.label)
            } else {
                use matchhub::model::ShotOutcome::*;
                match x.outcome {
                    Saved => "Saved",
                    Woodwork => "Off the woodwork",
                    Blocked => "Blocked",
                    _ => "Off target",
                }
                .to_string()
            };
            let team = if x.side == 0 { &e.s.home_short } else { &e.s.away_short };
            let name = one_line(ui, &format!("{} · {team}", x.scorer), semi(14.0), TEXT_PRIMARY, max);
            let line = one_line(ui, &format!("{how} · xG {:.2}", x.xg), body(12.0), TEXT_SECONDARY, max);
            let nh = name.size().y;
            let y = r.center().y - (nh + line.size().y) / 2.0;
            ui.painter().galley(egui::pos2(r.left() + 74.0, y), name, TEXT_PRIMARY);
            ui.painter().galley(egui::pos2(r.left() + 74.0, y + nh), line, TEXT_SECONDARY);
            if resp.clicked() {
                self.goal_play.start(i);
            }
        }
        let own = e.s.goals.len().saturating_sub(plays.iter().filter(|p| p.goal).count());
        if own > 0 {
            ui.label(RichText::new(if own == 1 { "One goal has no replay: an own goal, or a gap in the event data." } else { "Some goals have no replay: own goals, or gaps in the event data." }).font(body(12.0)).color(TEXT_MUTED));
        }
    }
}

fn sentence_case(s: &str) -> String {
    let l = s.to_lowercase();
    let mut c = l.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn triangle(p: &egui::Painter, c: Pos2, k: f32, col: Color32) {
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-k * 0.7, -k), c + Vec2::new(k, 0.0), c + Vec2::new(-k * 0.7, k)], col, Stroke::NONE));
}

/// The attacking half (or the whole pitch when the move began deep) turned so the picture fills the card.
fn above_map(r: Rect, play: &Play) -> impl Fn([f32; 2]) -> Pos2 + use<> {
    let min = play.ball.iter().map(|b| if play.side == 0 { b[0] } else { 105.0 - b[0] }).fold(105.0f32, f32::min);
    let from = (min - 6.0).clamp(-3.0, 50.0);
    let k = (r.width() / (109.0 - from)).min(r.height() / 74.0);
    // a wide card shows more of the pitch instead of an empty strip beside it
    let seen = r.width() / k;
    let mid = if seen >= 113.0 { 52.5 } else { 109.0 - seen / 2.0 };
    let side = play.side;
    move |q| {
        // the attack always runs to the right
        let (x, y) = if side == 0 { (q[0], q[1]) } else { (105.0 - q[0], 68.0 - q[1]) };
        egui::pos2(r.center().x + (x - mid) * k, r.center().y - (y - 34.0) * k)
    }
}

/// The replay seen from above, drawn flat.
fn above(ui: &Ui, p: &egui::Painter, r: Rect, play: &Play, t: f32, kits: &[Kit; 2]) {
    let _ = ui;
    p.rect_filled(r, CARD_RADIUS as f32, mix(STAGE_GRASS, BG_BASE, 62));
    let map = above_map(r, play);
    let at = |x: f32, y: f32| map(if play.side == 0 { [x, y] } else { [105.0 - x, 68.0 - y] });
    let k = (at(1.0, 0.0).x - at(0.0, 0.0).x).abs();
    let line = Stroke::new((0.12 * k).max(1.2), alpha(STAGE_LINE, 150));
    let rect = |a: Pos2, b: Pos2| Rect::from_two_pos(a, b);
    // mown stripes
    for i in (0..20).step_by(2) {
        let x = i as f32 * 5.25;
        p.rect_filled(rect(at(x, 0.0), at(x + 5.25, 68.0)).intersect(r), 0.0, alpha(STAGE_GRASS_2, 60));
    }
    p.rect_stroke(rect(at(0.0, 0.0), at(105.0, 68.0)), 0.0, line, egui::StrokeKind::Middle);
    p.line_segment([at(52.5, 0.0), at(52.5, 68.0)], line);
    p.circle_stroke(at(52.5, 34.0), 9.15 * k, line);
    for g in [0.0f32, 105.0] {
        let s = if g == 0.0 { 1.0 } else { -1.0 };
        p.rect_stroke(rect(at(g, 34.0 - 20.16), at(g + s * 16.5, 34.0 + 20.16)), 0.0, line, egui::StrokeKind::Middle);
        p.rect_stroke(rect(at(g, 34.0 - 9.16), at(g + s * 5.5, 34.0 + 9.16)), 0.0, line, egui::StrokeKind::Middle);
        p.rect_filled(rect(at(g, 30.34), at(g - s * 1.8, 37.66)), 2.0, alpha(STAGE_LINE, 90));
        p.circle_filled(at(g + s * 11.0, 34.0), 0.25 * k, line.color);
    }
    let n = (t * crate::replay::FPS) as usize;
    let trail: Vec<Pos2> = play.ball.iter().take(n + 1).map(|b| map([b[0], b[1]])).collect();
    p.add(egui::Shape::line(trail, Stroke::new((0.22 * k).max(1.5), alpha(ACCENT, 170))));
    for a in &play.actors {
        let c = map(a.at(t));
        let kit = &kits[a.side];
        let fill = if a.keeper { kit.keeper } else { kit.shirt };
        let rad = (1.15 * k).clamp(6.0, 14.0);
        p.circle_filled(c + Vec2::new(1.0, 2.0), rad, alpha(BG_BASE, 120));
        p.circle(c, rad, fill, Stroke::new(if a.involved { 2.0 } else { 1.0 }, if a.involved { STAGE_LINE } else { alpha(STAGE_LINE, 110) }));
        p.text(c, egui::Align2::CENTER_CENTER, a.shirt.to_string(), semi(rad.min(11.0)), on(fill));
    }
    let b = play.ball_at(t);
    let c = map([b[0], b[1]]);
    p.circle_filled(c + Vec2::new(0.0, b[2] * 1.5), (0.4 * k).max(3.0), alpha(BG_BASE, 130));
    p.circle(c - Vec2::new(0.0, b[2] * 2.0), (0.5 * k).max(4.0) * (1.0 + b[2] * 0.08), STAGE_BALL, Stroke::new(1.0, BG_BASE));
}
