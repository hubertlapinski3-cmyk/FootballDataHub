//! The match hub: one screen that answers "what happened in this match" in six cards, then lets the eye
//! go to the three pitches on the right.
//!
//! Every figure is read from the built match: `summary.json` (score, xG, PPDA, box entries, goals, players)
//! and `analysis.json` (momentum, box-entry lanes). The three right-hand pitches and the cumulative xG
//! steps are drawn from the match packet, which the data store still holds; when the packet is missing those
//! elements are left out rather than faked.

use super::stats_data::StatsData;
use super::{avatar_disc, one_line};
use crate::library;
use crate::style::*;
use crate::{App, Screen};
use egui::{Align, Color32, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use crate::replay::Play;
use matchhub::model::{Kind, Match, ShotOutcome};
use std::sync::Arc;

/// The three pages of the hub; `Boards` is the stats board.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum HubTab {
    #[default]
    Overview,
    Goals,
    Boards,
}

/// Everything the hub reads for one match, worked out once on a worker thread.
#[derive(Default)]
pub struct HubData {
    pub has_packet: bool,
    /// one arrow per goal: side, where the move started, where the shot was taken
    arrows: Vec<(usize, (f64, f64), (f64, f64))>,
    shots: Vec<ShotDot>,
    entries: [Vec<(f64, f64)>; 2],
    /// share of the box entries through the left, the middle and the right
    lanes: [f32; 3],
    clock: Clock,
    xg: Option<XgSteps>,
    /// the views of the stats board
    pub stats: StatsData,
    /// the goals and the best chances as replays
    pub plays: Vec<Arc<Play>>,
}

struct ShotDot {
    side: usize,
    x: f64,
    y: f64,
    xg: f64,
    goal: bool,
    who: String,
    minute: String,
}

/// The place a worker puts the hub's data in when it is ready.
pub type HubSlot = Arc<std::sync::OnceLock<HubData>>;

impl HubData {
    fn read(dir: &std::path::Path, packet: Option<std::path::PathBuf>, store: &std::path::Path) -> HubData {
        let analysis: Option<serde_json::Value> = std::fs::read(dir.join("analysis.json")).ok().and_then(|t| serde_json::from_slice(&t).ok());
        // the packet saved with the report, else the one in the data store
        let own = dir.join(library::PACKET_FILE);
        let m = Some(own).filter(|p| p.exists()).or(packet).and_then(|p| matchhub::catalog::read_packet(&p).ok());
        let a = analysis.as_ref();
        let lanes = lane_split(a);
        let Some(m) = m else { return HubData { lanes, ..Default::default() } };
        let shots = m
            .events
            .iter()
            .filter(|e| e.kind == Kind::Shot && e.period <= 4)
            .filter_map(|e| {
                let s = e.shot.as_ref()?;
                Some(ShotDot { side: e.side.idx(), x: e.x, y: e.y, xg: s.xg_headline(), goal: s.outcome == ShotOutcome::Goal && !s.own_goal, who: m.player_name(e.side, e.player), minute: e.label_minute() })
            })
            .collect();
        HubData { has_packet: true, arrows: goal_arrows(&m, a), shots, entries: entry_points(&m, a), lanes, clock: Clock::of(&m), xg: cumulative_xg(&m), stats: StatsData::read(&m, a, store), plays: crate::replay::plays(&m, a).into_iter().map(Arc::new).collect() }
    }
}

impl App {
    /// The hub: the result on top, then one of three pages. Wide windows get two columns on the overview;
    /// Regular and Compact stack the same cards in one.
    pub fn hub(&mut self, ui: &mut Ui, m: usize) {
        if m >= self.lib.entries.len() {
            self.go_home();
            return;
        }
        self.hub_load(ui.ctx(), m);
        let e = self.lib.entries[m].clone();
        set_sides(self.kits(&e).map(|k| k.shirt));
        let top = format!("{} · {}", if e.s.competition.is_empty() { "Match" } else { &e.s.competition }, super::home::day_text(&e.s.date, self.data.today()));
        let compact = self.class == crate::layout::Class::Compact;
        let side_pad = if compact { 16 } else { 8 };
        egui::Frame::new().inner_margin(egui::Margin::symmetric(side_pad, 0)).show(ui, |ui| {
            let tabs = [HubTab::Overview, HubTab::Goals, HubTab::Boards];
            let labels = if compact { ["Overview", "Goals 3D", "Stats"] } else { ["Overview", "Goals in 3D", "Stats board"] };
            let cur = tabs.iter().position(|t| *t == self.hub_tab).unwrap_or(0);
            let mut next = None;
            // where there is room the pages and the ways on share the top line, so the match starts higher
            let one_row = ui.available_width() >= 1080.0;
            if one_row {
                ui.horizontal(|ui| {
                    ui.set_min_height(64.0);
                    if back_button(ui, TEXT_PRIMARY).clicked() {
                        self.back();
                    }
                    let title_w = ((ui.available_width() - 420.0) / 2.0 - 20.0).max(120.0);
                    seg(ui, title_w, 48.0, Layout::left_to_right(Align::Center), |ui| {
                        ui.label(one_line(ui, &top, semi(15.0), TEXT_SECONDARY, ui.available_width()));
                    });
                    seg(ui, 380.0, 48.0, Layout::left_to_right(Align::Center), |ui| next = tab_row(ui, &labels, cur));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.hub_ways(ui, m));
                });
            } else if hub_top_bar(ui, &top) {
                self.back();
            }
            ScrollArea::vertical().id_salt(("hub", self.hub_tab as u8)).show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                // the replay and the stats board name the match themselves: on a computer they get the whole height
                if !(one_row && self.hub_tab != HubTab::Overview) {
                    self.hub_header(ui, m, &e, self.hub_tab != HubTab::Overview);
                    ui.add_space(12.0);
                }
                if compact {
                    next = tab_row(ui, &labels, cur);
                    ui.add_space(12.0);
                } else if ui.available_width() < 760.0 {
                    // a turned phone: the pages on one line, the ways on under them
                    next = tab_row(ui, &labels, cur);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| self.hub_ways(ui, m));
                    ui.add_space(12.0);
                } else if !one_row {
                    ui.horizontal(|ui| {
                        seg(ui, 380.0, 48.0, Layout::left_to_right(Align::Center), |ui| next = tab_row(ui, &labels, cur));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.hub_ways(ui, m));
                    });
                    ui.add_space(12.0);
                }
                if let Some(i) = next {
                    self.hub_tab = tabs[i];
                    self.hub_tab_t0 = self.now;
                }
                // the page that was chosen comes in with a short fade
                let k = ease_out((self.now - self.hub_tab_t0) as f32 / ARRIVE);
                if k < 1.0 && !still() {
                    ui.multiply_opacity(k);
                    ui.ctx().request_repaint();
                }
                match self.hub_tab {
                    HubTab::Overview => self.hub_overview(ui, m, &e),
                    HubTab::Goals => self.hub_goals(ui, &e),
                    HubTab::Boards => self.hub_boards(ui, m, &e),
                }
                ui.add_space(28.0);
            });
        });
    }

    /// The screens beside this one, right to left.
    fn hub_ways(&mut self, ui: &mut Ui, m: usize) {
        if cta(ui, "Match report", true) {
            self.push(Screen::Report(m));
        }
        if ghost(ui, "Compare teams", false) {
            self.compare.left = Some((m, 0));
            self.compare.right = Some((m, 1));
            self.compare.players_mode = false;
            self.push(Screen::Compare);
        }
        if ghost(ui, "Players", false) {
            self.push(Screen::Players(m));
        }
    }

    fn hub_overview(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let wide = self.class == crate::layout::Class::Wide;
        // until the worker is done the right column keeps its place, so nothing jumps when it fills in
        let right = self.hub_side().get().is_none_or(|d| d.has_packet);
        let avail = ui.available_width();
        let right_w = (avail * 0.32).clamp(320.0, 420.0);
        let gap = 16.0;
        let left_w = avail - right_w - gap;
        // two columns need room for both: a narrow Wide window stacks the same cards instead of
        // pushing the right column off the edge
        if wide && right && left_w >= 560.0 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (w, left) in [(left_w, true), (right_w, false)] {
                    ui.allocate_ui_with_layout(Vec2::new(w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(w);
                        pane_spacing(ui);
                        ui.set_max_width(w);
                        if left {
                            self.hub_left(ui, m, e, false)
                        } else {
                            self.hub_right(ui, e);
                            ui.add_space(12.0);
                            self.hub_players(ui, m, e);
                        }
                    });
                }
            });
        } else {
            self.hub_left(ui, m, e, true);
            if right {
                ui.add_space(12.0);
                self.hub_right(ui, e);
            }
        }
    }

    /// Start reading the analysis and the packet of a match; the cards fill in when the worker is done.
    fn hub_load(&mut self, ctx: &egui::Context, m: usize) {
        let e = self.lib.entries[m].clone();
        if self.hub_data.as_ref().is_some_and(|d| d.0 == e.dir && d.1 == e.s.built_at) {
            return;
        }
        let packet = self.hub_packet_path(&e.s.id);
        let slot = HubSlot::default();
        // the same match built again keeps the page that is open
        if self.hub_data.as_ref().is_none_or(|d| d.0 != e.dir) {
            self.hub_tab = HubTab::Overview;
        }
        self.hub_data = Some((e.dir.clone(), e.s.built_at.clone(), slot.clone()));
        self.goal_play = Default::default();
        self.stats.reset();
        let store = self.root.join("cache").join("team_match.jsonl");
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = slot.set(HubData::read(&e.dir, packet, &store));
            ctx.request_repaint();
        });
    }

    /// The hub still waits for its worker (tests and screenshots wait with it).
    pub fn hub_pending(&self) -> bool {
        self.hub_data.as_ref().is_some_and(|d| d.2.get().is_none())
    }

    pub(crate) fn hub_side(&self) -> HubSlot {
        self.hub_data.as_ref().map(|d| d.2.clone()).unwrap_or_default()
    }

    /// The packet file of a match in the data store, when it is on the device.
    fn hub_packet_path(&self, id: &str) -> Option<std::path::PathBuf> {
        let cat = self.data.catalog.clone()?;
        cat.leagues.iter().find_map(|l| l.matches.iter().find(|x| x.id == id)).and_then(|cm| self.data.store.packet_file(cm))
    }

    // ---------------------------------------------------------------- left column
    fn hub_left(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>, players: bool) {
        let s = &e.s;
        self.hub_narrative(ui, s);
        ui.add_space(12.0);
        self.hub_metrics(ui, s);
        ui.add_space(12.0);
        self.hub_chart(ui, s);
        if players {
            ui.add_space(12.0);
            self.hub_players(ui, m, e);
        }
        #[cfg(not(target_os = "android"))]
        if !crate::phone() {
            ui.add_space(12.0);
            self.recap_video_card(ui, e);
            ui.add_space(12.0);
            self.match_clips_card(ui, e);
        }
    }

    /// The recap video: this match as a short: tactics board, then 3D finishes (video/, rendered on this computer).
    #[cfg(not(target_os = "android"))]
    fn recap_video_card(&mut self, ui: &mut Ui, e: &Arc<library::Entry>) {
        use crate::recap_video::{self, Format};
        let ctx = ui.ctx().clone();
        let id = e.s.id.clone();
        let st = self.recap_job.lock().unwrap().clone();
        let mine = st.match_id == id;
        card(false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, "RECAP VIDEO");
            ui.label(RichText::new("This match as a short: each big moment built up on a tactics board, then the finish in 3D with cartoon players, a replay, the celebration, and stadium sound and music. Runs and dives are reconstructed from the event data. It renders on this computer.").font(body(12.0)).color(sub()));
            if mine && st.running {
                ui.add(egui::ProgressBar::new(st.frac).animate(st.frac == 0.0).desired_height(6.0).fill(accent()));
                ui.label(RichText::new(&st.line).font(body(12.0)).color(sub()));
                if ghost(ui, "Cancel", false) {
                    self.recap_job.lock().unwrap().cancel = true;
                }
                return;
            }
            if mine {
                if let Some(err) = &st.error {
                    ui.label(RichText::new(err.chars().take(300).collect::<String>()).font(body(12.0)).color(RATING_LOW));
                }
                if let Some(p) = &st.done {
                    ui.label(RichText::new(format!("Saved {}", p.display())).font(semi(12.0)).color(fg()));
                    ui.horizontal(|ui| {
                        if cta(ui, "Play video", true) {
                            recap_video::play(p);
                        }
                        if ghost(ui, "Show in folder", false) {
                            crate::screens::reveal_in_file_manager(p);
                        }
                    });
                }
            }
            let busy = st.running;
            let mut fmt = if mine { st.format } else { Format::Vertical };
            ui.horizontal(|ui| {
                for (f, label) in [(Format::Vertical, "Vertical 9:16"), (Format::Wide, "Wide 16:9")] {
                    if chip(ui, label, fmt == f, false) && !busy {
                        fmt = f;
                        let mut g = self.recap_job.lock().unwrap();
                        g.format = f;
                        g.match_id = id.clone();
                    }
                }
            });
            if let Some(why) = recap_video::missing_once() {
                ui.label(RichText::new(why).font(body(12.0)).color(sub()));
                return;
            }
            if busy {
                ui.label(RichText::new("Another recap video is rendering.").font(body(12.0)).color(sub()));
            } else if cta(ui, "Make recap video", true) {
                let packet = self.hub_packet_path(&id);
                recap_video::spawn(&self.root, &id, &e.dir, packet, fmt, &self.recap_job, &ctx);
            }
        });
    }

    /// Match clips: the person's own recording of this match, cut down to its big moments (`matchhub::clips`).
    #[cfg(not(target_os = "android"))]
    fn match_clips_card(&mut self, ui: &mut Ui, e: &Arc<library::Entry>) {
        use crate::{match_clips, recap_video};
        use matchhub::clips::{clock::Placed, cut::Frame};
        let ctx = ui.ctx().clone();
        let id = e.s.id.clone();
        if self.clips_form.match_id != id {
            self.clips_form = match_clips::Form { match_id: id.clone(), ..Default::default() };
        }
        // a recording dropped on the window
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| match_clips::is_video(p))) {
            self.clips_form.path = p.display().to_string();
        }
        let job = self.clips_job.clone();
        let mut g = job.lock().unwrap();
        let mine = g.match_id == id;
        let packet = Some(e.dir.join(library::PACKET_FILE)).filter(|p| p.exists()).or_else(|| self.hub_packet_path(&id));
        card(false).show(ui, |ui| {
            ui.set_width(ui.available_width());
            eyebrow(ui, "MATCH CLIPS");
            ui.label(RichText::new("Your own recording of this match, cut down to its goals, big chances, saves and cards. The moments come from the match data, the match clock on the picture says where they are in the file. Clips are 8 to 15 seconds with a title, ready for TikTok, Reels and Shorts. Use footage you have the rights to.").font(body(12.0)).color(sub()));
            if g.running {
                let what = if mine { g.line.clone() } else { "Another match is being cut.".into() };
                ui.add(egui::ProgressBar::new(g.frac).animate(g.frac == 0.0).desired_height(6.0).fill(accent()));
                ui.label(RichText::new(what).font(body(12.0)).color(sub()));
                if mine && ghost(ui, "Cancel", false) {
                    g.cancel = true;
                }
                return;
            }
            let form = &mut self.clips_form;
            ui.add_space(4.0);
            ui.add(egui::TextEdit::singleline(&mut form.path).hint_text("Path of the recording, or drop the file here").font(body(14.0)).margin(egui::Margin::symmetric(14, 12)).desired_width(f32::INFINITY));
            ui.horizontal_wrapped(|ui| {
                if match_clips::CAN_PICK && ghost(ui, "Choose file", false) {
                    if let Some(p) = match_clips::pick() {
                        form.path = p.display().to_string();
                    }
                }
                if cta(ui, "Find the moments", packet.is_some() && !form.path.trim().is_empty()) {
                    match_clips::find(&mut g, &job, form, packet.clone().unwrap_or_default(), &ctx);
                }
            });
            if packet.is_none() {
                ui.label(RichText::new("The events of this match are not on this computer: open it from the match list to fetch them.").font(body(12.0)).color(sub()));
            }
            if mine {
                if let Some(err) = &g.error {
                    ui.label(RichText::new(err.chars().take(300).collect::<String>()).font(body(12.0)).color(RATING_LOW));
                }
            }
            if mine && g.ask_kick_offs || !form.kick_offs.is_empty() {
                ui.label(RichText::new("Kick-off of each half in the file, for a recording without a clock").font(body(12.0)).color(sub()));
                ui.add(egui::TextEdit::singleline(&mut form.kick_offs).hint_text("12:30, 1:14:05").font(body(14.0)).margin(egui::Margin::symmetric(14, 12)).desired_width(260.0));
            }
            if !mine {
                return;
            }
            let Some(found) = g.found.clone() else { return };
            ui.add_space(6.0);
            for (i, s) in found.spots.iter().enumerate() {
                let place = match (s.at, s.placed) {
                    (Some(t), how) => format!("at {}{}", match_clips::time(t), if how == Some(Placed::Estimated) { ", estimated" } else { "" }),
                    _ => "not in this file".into(),
                };
                let line = format!("{}  {}\n{:.1}/10, {}, {:.0} s, {place}", s.m.minute, s.m.title[0], s.m.mark, s.m.why, s.m.length());
                let mut on = g.ticks[i] && s.at.is_some();
                if switch(ui, &mut on, &line) && s.at.is_some() {
                    g.ticks[i] = on;
                }
            }
            if !found.left_out.is_empty() {
                ui.label(RichText::new(format!("Left out: {}.", found.left_out.join(", "))).font(body(12.0)).color(sub()));
            }
            ui.horizontal_wrapped(|ui| {
                for (f, label) in [(Frame::Vertical, "9:16"), (Frame::Close, "9:16 close"), (Frame::Wide, "16:9")] {
                    if chip(ui, label, form.frame == f, false) {
                        form.frame = f;
                    }
                }
            });
            let n = g.ticks.iter().zip(&found.spots).filter(|(t, s)| **t && s.at.is_some()).count();
            if cta(ui, &format!("Cut {n} {}", if n == 1 { "clip" } else { "clips" }), n > 0) {
                match_clips::cut(&mut g, &job, form.frame, match_clips::out_dir(&self.root, &id), &ctx);
            }
            if let Some(d) = g.done.clone() {
                ui.label(RichText::new(format!("{} clips saved in {}", d.clips.len(), d.dir.display())).font(semi(12.0)).color(fg()));
                for c in d.clips.iter().filter(|c| !c.problems.is_empty()) {
                    ui.label(RichText::new(format!("{}: {}", c.title, c.problems.join(", "))).font(body(12.0)).color(RATING_LOW));
                }
                ui.label(RichText::new("Size, length, picture and loudness of every file are checked. Listen to each clip before you post it.").font(body(12.0)).color(sub()));
                ui.horizontal_wrapped(|ui| {
                    if let Some(r) = &d.reel {
                        if ghost(ui, "Play all in one", false) {
                            recap_video::play(r);
                        }
                    }
                    if let Some(c) = d.clips.first() {
                        if ghost(ui, "Show in folder", false) {
                            crate::screens::reveal_in_file_manager(&c.file);
                        }
                    }
                });
            }
        });
    }

    /// The result: both sides around the score, who scored under each.
    /// `slim` leaves the scorers out and saves the height for the replay under it.
    fn hub_header(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>, slim: bool) {
        let s = e.s.clone();
        let w = ui.available_width();
        // larger text: the crest goes over the name sooner, which leaves the name the whole half
        let narrow = w < 560.0 * text_scale_pct() as f32 / 100.0;
        let slim = slim && !narrow;
        let roomy = w >= 900.0 && !slim;
        let crest = if narrow || slim { 44.0 } else if roomy { 84.0 } else { 64.0 };
        let name_font = head(if narrow { 20.0 } else if roomy { 38.0 } else { 28.0 });
        let score_font = head(if narrow || slim { 44.0 } else if roomy { 84.0 } else { 64.0 });
        // the scorers of a side, one line per player: "Oyarzabal 47', 86'"
        let scorers: [Vec<String>; 2] = [0, 1].map(|side| {
            let mut v: Vec<(String, Vec<String>)> = vec![];
            for (_, _, text) in s.goals.iter().filter(|g| g.0 == side) {
                let (who, min) = text.rsplit_once(' ').unwrap_or((text, ""));
                match v.iter_mut().find(|x| x.0 == who) {
                    Some(x) => x.1.push(min.to_string()),
                    None => v.push((who.to_string(), vec![min.to_string()])),
                }
            }
            v.into_iter().map(|(who, mins)| format!("{who} {}", mins.join(", "))).collect()
        });
        let scorers = if slim { [vec![], vec![]] } else { scorers };
        let lines = scorers[0].len().max(scorers[1].len());
        let k = text_scale_pct() as f32 / 100.0;
        let line_h = 18.0 * k;
        let top_h = if narrow { crest + 30.0 * k } else if slim { crest } else { crest.max(72.0) };
        let pad = if slim { 12.0 } else { 20.0 };
        let h = pad + top_h + if lines > 0 { 10.0 + lines as f32 * line_h } else { 0.0 } + pad;
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, PANEL_RADIUS as f32, BG_SURFACE);
        // a breath of each side's chart colour from its edge
        for (side, x0, x1) in [(0usize, r.left(), r.left() + w * 0.34), (1, r.right(), r.right() - w * 0.34)] {
            wash(&p, r, x0, x1, alpha(side_col(side), 44));
        }
        p.rect_stroke(r, PANEL_RADIUS as f32, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
        let score = p.layout_no_wrap(format!("{}–{}", s.score[0], s.score[1]), score_font, TEXT_PRIMARY);
        let mid = r.top() + pad + top_h / 2.0;
        let sw = score.size().x;
        p.galley(egui::pos2(r.center().x - sw / 2.0, mid - score.size().y / 2.0), score, TEXT_PRIMARY);
        let half = (w - sw) / 2.0 - 20.0;
        for side in [0usize, 1] {
            let out = if side == 0 { -1.0 } else { 1.0 };
            let inner = r.center().x + out * (sw / 2.0 + if narrow { 10.0 } else { 28.0 });
            let (full, short) = if side == 0 { (&s.home, &s.home_short) } else { (&s.away, &s.away_short) };
            let series = side_col(side);
            let fit = |ui: &Ui, max: f32| {
                let g = one_line(ui, full, name_font.clone(), TEXT_PRIMARY, 4000.0);
                if g.size().x <= max || short.is_empty() { one_line(ui, full, name_font.clone(), TEXT_PRIMARY, max) } else { one_line(ui, short, name_font.clone(), TEXT_PRIMARY, max) }
            };
            let text_x;
            if narrow {
                let cx = r.center().x + out * (sw / 2.0 + half / 2.0 + 8.0);
                let cr = Rect::from_center_size(egui::pos2(cx, r.top() + 20.0 + crest / 2.0), Vec2::splat(crest));
                self.crest(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), m, side, crest);
                let g = fit(ui, half);
                p.galley(egui::pos2(cx - g.size().x / 2.0, cr.bottom() + 6.0), g, TEXT_PRIMARY);
                text_x = cx;
            } else {
                let cr = Rect::from_center_size(egui::pos2(inner + out * crest / 2.0, mid), Vec2::splat(crest));
                self.crest(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), m, side, crest);
                let edge = inner + out * (crest + 18.0);
                let g = fit(ui, (half - crest - 40.0).max(40.0));
                let gx = if side == 0 { edge - g.size().x } else { edge };
                // the bar under the name is this side's colour in every chart below
                let y = mid - g.size().y / 2.0;
                p.rect_filled(Rect::from_min_size(egui::pos2(if side == 0 { edge - 40.0 } else { edge }, y + g.size().y + 2.0), Vec2::new(40.0, 4.0)), 2.0, series);
                p.galley(egui::pos2(gx, y - 4.0), g, TEXT_PRIMARY);
                text_x = inner;
            }
            for (i, l) in scorers[side].iter().enumerate() {
                let y = r.top() + 20.0 + top_h + 10.0 + i as f32 * line_h;
                let g = one_line(ui, l, semi(13.0), TEXT_SECONDARY, if narrow { half } else { half - 20.0 });
                let x = if narrow { text_x - g.size().x / 2.0 } else if side == 0 { text_x - g.size().x - 14.0 } else { text_x + 14.0 };
                if !narrow {
                    p.circle_filled(egui::pos2(text_x + out * 4.0, y + g.size().y / 2.0), 3.0, series);
                }
                p.galley(egui::pos2(x, y), g, TEXT_SECONDARY);
            }
        }
    }

    /// Card 02: the headline, its caption, and the box-entry funnel with the conversion.
    fn hub_narrative(&mut self, ui: &mut Ui, s: &library::Summary) {
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.spacing_mut().item_spacing.x = 0.0;
            let show_funnel = s.teams.iter().any(|t| t.box_entries > 0);
            let headline = |ui: &mut Ui, width: f32| {
                seg(ui, width, 0.0, Layout::top_down(Align::Min), |ui| {
                    ui.label(RichText::new(&s.headline).font(head(if width < 420.0 { 22.0 } else { 26.0 })).color(TEXT_PRIMARY));
                    ui.add_space(4.0);
                    ui.label(RichText::new("How often each side reached the box, and how often a shot followed in the same possession").font(body(12.0)).color(TEXT_SECONDARY));
                });
            };
            if show_funnel && w >= 620.0 {
                ui.horizontal_top(|ui| {
                    headline(ui, (w * 0.6).max(240.0));
                    let fw = (w - (w * 0.6).max(240.0)).max(200.0);
                    seg(ui, fw, 84.0, Layout::top_down(Align::Min), |ui| box_rows(ui, s));
                });
            } else {
                // narrow: the funnel gets its own full-width row under the headline
                headline(ui, w);
                if show_funnel {
                    ui.add_space(10.0);
                    seg(ui, w, 84.0, Layout::top_down(Align::Min), |ui| box_rows(ui, s));
                }
            }
        });
    }

    /// Card 03: the split metrics, each two values over a proportional two-colour bar.
    /// The grid drops to two cards a row below 600 pt and stacks a card's two values when even that is tight,
    /// so the numbers never share a line they cannot both fit on.
    fn hub_metrics(&mut self, ui: &mut Ui, s: &library::Summary) {
        let pv = self.ppda_variant();
        let ppda = [s.ppda_for(pv, 0), s.ppda_for(pv, 1)];
        let poss = [s.teams[0].possession, s.teams[1].possession];
        let mut items: Vec<(&str, [Option<f64>; 2], Box<dyn Fn(f64) -> String>)> = vec![
            ("npxG", [Some(s.npxg[0]), Some(s.npxg[1])], Box::new(|v: f64| format!("{v:.2}"))),
            ("xPts", [Some(s.xpts[0]), Some(s.xpts[1])], Box::new(|v: f64| format!("{v:.1}"))),
        ];
        if ppda.iter().any(|v| v.is_some()) {
            items.push(("PPDA", ppda, Box::new(|v: f64| format!("{v:.1}"))));
        }
        if poss.iter().any(|v| *v > 0.0) {
            items.push(("Possession", [Some(poss[0]), Some(poss[1])], Box::new(|v: f64| format!("{:.0}%", v * 100.0))));
        }
        let w = ui.available_width();
        let gap = 12.0;
        // four in a row or two by two, never three and one
        let cols = match crate::layout::columns(w, 150.0, gap) {
            0 | 1 => 1,
            n if n >= items.len() => items.len(),
            _ => 2,
        };
        let cw = crate::layout::column_w(w, cols, gap);
        for (row_i, chunk) in items.chunks(cols).enumerate() {
            if row_i > 0 {
                ui.add_space(gap);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, vals, fmt) in chunk {
                    seg(ui, cw, 0.0, Layout::top_down(Align::Min), |ui| {
                        card(false).show(ui, |ui| {
                            let iw = ui.available_width();
                            ui.set_width(iw);
                            pane_spacing(ui);
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.label(RichText::new(*label).font(semi(12.0)).color(TEXT_SECONDARY));
                            ui.add_space(2.0);
                            // measure the two values: they share a line only when both fit with the leader between
                            let (t0, t1) = (vals[0].map(&fmt).unwrap_or_else(|| "–".into()), vals[1].map(&fmt).unwrap_or_else(|| "–".into()));
                            let wid = |s: &str| ui.painter().layout_no_wrap(s.to_string(), fig(22.0), TEXT_PRIMARY).size().x;
                            let (w0, w1) = (wid(&t0), wid(&t1));
                            let stacked = w0 + w1 + 16.0 > iw;
                            let value = |ui: &mut Ui, v: Option<f64>, col: Color32, size: f32| {
                                match v {
                                    Some(v) => ui.label(RichText::new(fmt(v)).font(fig(size)).color(col)),
                                    None => ui.label(RichText::new("–").font(fig(size)).color(TEXT_MUTED)),
                                };
                            };
                            if stacked {
                                // home over away: two lines, each one value wide
                                value(ui, vals[0], side_col(0), 20.0);
                                value(ui, vals[1], side_col(1), 20.0);
                                ui.add_space(6.0);
                            } else {
                                let half = iw * 0.5;
                                let row = ui.horizontal(|ui| {
                                    seg(ui, half, 26.0, Layout::left_to_right(Align::Center), |ui| {
                                        value(ui, vals[0], side_col(0), 22.0);
                                    });
                                    seg(ui, iw - half, 26.0, Layout::right_to_left(Align::Center), |ui| {
                                        value(ui, vals[1], side_col(1), 22.0);
                                    });
                                });
                                let (y, rr) = (row.response.rect.center().y, row.response.rect);
                                // the leader keeps clear of both figures, however wide they are
                                let (x0, x1) = ((rr.left() + half * 0.62).max(rr.left() + w0 + 8.0), (rr.left() + half * 1.38).min(rr.left() + iw - w1 - 8.0));
                                if x1 > x0 {
                                    ui.painter().line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(1.0, BORDER_SUBTLE));
                                }
                                ui.add_space(8.0);
                            }
                            let (br, _) = ui.allocate_exact_size(Vec2::new(iw, 7.0), Sense::hover());
                            let (a, b) = (vals[0].unwrap_or(0.0).max(0.0), vals[1].unwrap_or(0.0).max(0.0));
                            split_bar(ui, br, a, b);
                        });
                    });
                }
            });
        }
    }

    /// The course of the match: momentum above and below a midline, the chances adding up under it, and a
    /// cursor that reads out any minute.
    fn hub_chart(&mut self, ui: &mut Ui, s: &library::Summary) {
        let slot = self.hub_side();
        let xg = slot.get().and_then(|d| d.xg.as_ref());
        // while the worker reads, keep the height the chart will have
        let two = xg.is_some() || slot.get().is_none();
        if s.momentum[0].len() < 2 && !two {
            return;
        }
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            let k = text_scale_pct() as f32 / 100.0;
            let title = RichText::new(if two && w > 290.0 * k { "Momentum and chances" } else { "Momentum" }).font(semi(15.0)).color(TEXT_PRIMARY);
            // the two names go below the title when they would run into it
            let narrow = w < 210.0 * k;
            if narrow {
                ui.label(title.clone());
            }
            ui.horizontal(|ui| {
                if !narrow {
                    ui.label(title);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (name, col) in [(&s.away_short, side_col(1)), (&s.home_short, side_col(0))] {
                        ui.label(RichText::new(name).font(body(12.0)).color(TEXT_SECONDARY));
                        dot8(ui, col);
                        ui.add_space(4.0);
                    }
                });
            });
            ui.add_space(8.0);
            let h = if w < 520.0 { 190.0 } else { 260.0 } * if two { 1.0 } else { 0.62 };
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let p = ui.painter().clone();
            let plot = Rect::from_min_max(r.min, egui::pos2(r.right(), r.bottom() - 22.0));
            let end = (s.momentum[0].len() as f32 - 1.0).max(xg.map(|x| x.home.len() as f32 - 1.0).unwrap_or(0.0)).max(90.0);
            let c = Course { r: plot, split: if two { plot.top() + plot.height() * 0.6 } else { plot.bottom() }, end, clock: slot.get().map(|d| d.clock).unwrap_or_default() };
            c.draw(&p, s, xg);
            if let Some(q) = resp.hover_pos() {
                c.cursor(&p, s, xg, q.x);
            }
        });
    }

    /// The best player of each side, and where the numbers came from.
    fn hub_players(&mut self, ui: &mut Ui, m: usize, e: &Arc<library::Entry>) {
        let s = &e.s;
        let compact = self.class == crate::layout::Class::Compact;
        let mut open = None;
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.label(RichText::new("Best on the ball").font(semi(15.0)).color(TEXT_PRIMARY)).on_hover_text("The highest VAEP of each side: how much every touch changed the chance of scoring and conceding");
            ui.add_space(6.0);
            let cols = if w < 560.0 { 1 } else { 2 };
            let cw = crate::layout::column_w(w, cols, 12.0);
            let top: Vec<&library::PlayerMeta> = [0usize, 1].iter().filter_map(|side| best_player(s, *side)).collect();
            for row in top.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for p in row {
                        let face = self.face_tex(p.id, &p.name);
                        if player_block(ui, p, cw, side_col(p.side), face.as_ref()) {
                            open = Some(p.id);
                        }
                    }
                });
            }
            if compact {
                ui.add_space(8.0);
                if cta(ui, "Match report", true) {
                    self.push(Screen::Report(m));
                }
                ui.horizontal_wrapped(|ui| {
                    if ghost(ui, "Players", false) {
                        self.push(Screen::Players(m));
                    }
                    if ghost(ui, "Compare teams", false) {
                        self.compare.left = Some((m, 0));
                        self.compare.right = Some((m, 1));
                        self.compare.players_mode = false;
                        self.push(Screen::Compare);
                    }
                });
            }
        });
        if !s.fallbacks.is_empty() {
            ui.add_space(4.0);
            let n = s.fallbacks.len();
            ui.label(RichText::new(format!("{n} {} replaced by another source", if n == 1 { "figure was" } else { "figures were" })).font(body(12.0)).color(TEXT_MUTED)).on_hover_text(s.fallbacks.join("\n"));
        }
        if let Some(id) = open {
            self.push(Screen::Player { m, id });
        }
    }

    // ---------------------------------------------------------------- right column
    fn hub_right(&mut self, ui: &mut Ui, e: &Arc<library::Entry>) {
        let slot = self.hub_side();
        let Some(d) = slot.get() else {
            // the shape of what is coming, so the page does not jump
            for _ in 0..if self.class == crate::layout::Class::Wide { 1 } else { 3 } {
                let w = ui.available_width();
                let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.66 + 78.0), Sense::hover());
                ui.painter().rect_filled(r, CARD_RADIUS as f32, alpha(BG_SURFACE, 120));
                ui.add_space(12.0);
            }
            return;
        };
        let s = &e.s;
        // a computer window shows one pitch at a time, so the overview stands on one screen; elsewhere all three follow
        if self.class == crate::layout::Class::Wide {
            let mut names = vec![(0u8, "Shots")];
            if !d.arrows.is_empty() {
                names.push((1, "Goals"));
            }
            if d.entries.iter().any(|e| !e.is_empty()) {
                names.push((2, "Into the box"));
            }
            let at = names.iter().position(|n| n.0 == self.hub_pitch).unwrap_or(0);
            if names.len() > 1 {
                if let Some(i) = tab_row(ui, &names.iter().map(|n| n.1).collect::<Vec<_>>(), at) {
                    self.hub_pitch = names[i].0;
                }
                ui.add_space(10.0);
            }
            match names[at].0 {
                1 => self.goal_routes_card(ui, d),
                2 => self.box_entries_card(ui, s, d),
                _ => self.shot_card(ui, s, d),
            }
            return;
        }
        self.shot_card(ui, s, d);
        ui.add_space(12.0);
        self.goal_routes_card(ui, d);
        ui.add_space(12.0);
        self.box_entries_card(ui, s, d);
    }

    /// Every shot, its area the xG it was worth, a star for the goals; the pointer names it.
    fn shot_card(&mut self, ui: &mut Ui, s: &library::Summary, d: &HubData) {
        if d.shots.is_empty() {
            return;
        }
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.label(RichText::new("Shots").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(8.0);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, w * 0.66), Sense::hover());
            pitch(ui, r);
            let p = ui.painter().clone();
            let at = |x: &ShotDot| to_px(r, x.side, x.x, x.y);
            let near = resp.hover_pos().and_then(|q| d.shots.iter().enumerate().map(|(i, x)| (i, at(x).distance(q))).filter(|x| x.1 < 18.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0));
            // goals last, so nothing covers a star
            for goal in [false, true] {
                for (i, x) in d.shots.iter().enumerate().filter(|(_, x)| x.goal == goal) {
                    let col = side_col(x.side);
                    let rad = 3.0 + 11.0 * (x.xg.max(0.0)).sqrt() as f32;
                    if goal {
                        star(&p, at(x), rad + 4.0, col);
                    } else {
                        p.circle(at(x), rad, alpha(col, 120), Stroke::new(1.0, alpha(col, 210)));
                    }
                    if near == Some(i) {
                        p.circle_stroke(at(x), rad + 5.0, Stroke::new(1.5, TEXT_PRIMARY));
                    }
                }
            }
            if let Some(x) = near.map(|i| &d.shots[i]) {
                note(&p, r, at(x), &format!("{} {}", x.who, x.minute), &format!("{} · xG {:.2}", if x.goal { "Goal" } else { "No goal" }, x.xg));
            }
            ui.add_space(6.0);
            legend(ui, s, |side| many(d.shots.iter().filter(|x| x.side == side).count(), "shot"));
            ui.label(RichText::new("Bigger means a better chance, a star is a goal").font(body(12.0)).color(TEXT_MUTED));
        });
    }

    /// One arrow per goal, from where the move started to where it finished, and the way into the box.
    fn goal_routes_card(&mut self, ui: &mut Ui, d: &HubData) {
        if d.arrows.is_empty() {
            return;
        }
        let mut open = false;
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.label(RichText::new("Where the goals began").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.66), Sense::hover());
            pitch(ui, r);
            for (side, from, to) in &d.arrows {
                let col = side_col(*side);
                arrow(ui.painter(), to_px(r, *side, from.0, from.1), to_px(r, *side, to.0, to.1), col);
            }
            ui.add_space(8.0);
            if !d.plays.is_empty() && ghost(ui, "Watch them in 3D", false) {
                open = true;
            }
        });
        if open {
            self.hub_tab = HubTab::Goals;
            self.hub_tab_t0 = self.now;
        }
    }

    /// Where each side got into the box, a soft blob per entry, and through which channel.
    fn box_entries_card(&mut self, ui: &mut Ui, s: &library::Summary, d: &HubData) {
        if d.entries.iter().all(|e| e.is_empty()) {
            return;
        }
        card(false).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.label(RichText::new("Ways into the box").font(semi(15.0)).color(TEXT_PRIMARY));
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.66), Sense::hover());
            pitch(ui, r);
            let p = ui.painter().clone();
            for (side, col) in [(0usize, side_col(0)), (1, side_col(1))] {
                for (x, y) in &d.entries[side] {
                    let c = to_px(r, side, *x, *y);
                    for (rad, a) in [(18.0f32, 22u8), (10.0, 36), (4.0, 150)] {
                        p.circle_filled(c, rad, alpha(col, a));
                    }
                }
            }
            ui.add_space(6.0);
            legend(ui, s, |side| format!("{} entries", s.teams[side].box_entries));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (i, name) in ["Left", "Centre", "Right"].iter().enumerate() {
                    seg(ui, w / 3.0, 34.0, Layout::top_down(Align::Center), |ui| {
                        ui.label(RichText::new(*name).font(body(12.0)).color(TEXT_SECONDARY));
                        ui.label(RichText::new(format!("{:.0}%", d.lanes[i] * 100.0)).font(fig(16.0)).color(TEXT_PRIMARY));
                    });
                }
            });
        });
    }
}

// ---------------------------------------------------------------- shared bits

/// One slice of a row with an exact width, so a long name or a wide chart can never push the next
/// column off the window: every row is built from these instead of from left-over space.
pub(super) fn seg(ui: &mut Ui, w: f32, h: f32, layout: Layout, add: impl FnOnce(&mut Ui)) {
    // a slice narrower than nothing is a zero slice: the narrow window hides it instead of panicking
    let w = w.max(0.0);
    ui.allocate_ui_with_layout(Vec2::new(w, h.max(0.0)), layout, |ui| {
        ui.set_width(w);
        ui.set_max_width(w);
        add(ui);
    });
}

/// The hub's top bar: back, and the competition with the date.
fn hub_top_bar(ui: &mut Ui, title: &str) -> bool {
    let mut back = false;
    ui.horizontal(|ui| {
        ui.set_min_height(56.0);
        back = back_button(ui, TEXT_PRIMARY).clicked();
        ui.add_space(4.0);
        ui.label(one_line(ui, title, semi(15.0), TEXT_SECONDARY, ui.available_width()));
    });
    back
}

/// A colour that fades out from one edge of a card.
fn wash(p: &egui::Painter, r: Rect, x0: f32, x1: f32, col: Color32) {
    let mut mesh = egui::Mesh::default();
    let inset = 1.0;
    let rad = PANEL_RADIUS as f32;
    // follow the round corners with a few steps, then run to the end of the fade
    let dir = (x1 - x0).signum();
    let mut stops: Vec<(f32, f32)> = (0..=8).map(|i| {
        let d = rad * i as f32 / 8.0;
        (d, rad - (rad * rad - (rad - d) * (rad - d)).max(0.0).sqrt())
    }).collect();
    stops.push(((x1 - x0).abs(), 0.0));
    let len = (x1 - x0).abs().max(1.0);
    for (i, (d, cut)) in stops.iter().enumerate() {
        let k = 1.0 - d / len;
        let c = col.gamma_multiply(k * k);
        let x = x0 + dir * (d + inset);
        mesh.colored_vertex(egui::pos2(x, r.top() + cut + inset), c);
        mesh.colored_vertex(egui::pos2(x, r.bottom() - cut - inset), c);
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            mesh.add_triangle(b, b + 1, b + 2);
            mesh.add_triangle(b + 1, b + 3, b + 2);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Two lines on a dark plate beside a point, kept inside `within`.
pub(super) fn note(p: &egui::Painter, within: Rect, at: Pos2, title: &str, line: &str) {
    let a = p.layout_no_wrap(title.to_string(), semi(12.0), TEXT_PRIMARY);
    let b = p.layout_no_wrap(line.to_string(), body(12.0), TEXT_SECONDARY);
    let size = Vec2::new(a.size().x.max(b.size().x) + 20.0, a.size().y + b.size().y + 14.0);
    let x = (at.x + 14.0).min(within.right() - size.x).max(within.left());
    let y = if at.y - size.y - 10.0 > within.top() { at.y - size.y - 10.0 } else { at.y + 14.0 };
    let r = Rect::from_min_size(egui::pos2(x, y), size);
    p.rect(r, 10.0, alpha(BG_SIDEBAR, 245), Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
    let ah = a.size().y;
    p.galley(r.min + Vec2::new(10.0, 7.0), a, TEXT_PRIMARY);
    p.galley(r.min + Vec2::new(10.0, 7.0 + ah), b, TEXT_SECONDARY);
}

/// Both sides with their colour and one figure each.
fn legend(ui: &mut Ui, s: &library::Summary, figure: impl Fn(usize) -> String) {
    ui.horizontal(|ui| {
        let w = ui.available_width() / 2.0 - 4.0;
        for (side, col) in [(0usize, side_col(0)), (1, side_col(1))] {
            seg(ui, w, 20.0, Layout::left_to_right(Align::Center), |ui| {
                dot8(ui, col);
                ui.label(one_line(ui, &format!("{} · {}", if side == 0 { &s.home_short } else { &s.away_short }, figure(side)), body(12.0), TEXT_SECONDARY, ui.available_width()));
            });
        }
    });
}

fn dot8(ui: &mut Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, c);
}

/// Two values as one bar: the left share in team A's colour, the right share in team B's.
fn split_bar(ui: &Ui, r: Rect, a: f64, b: f64) {
    let total = (a + b).max(1e-9);
    let mid = r.left() + (a / total) as f32 * r.width();
    ui.painter().rect_filled(r, 3.0, BG_BASE);
    ui.painter().rect_filled(Rect::from_min_max(r.min, egui::pos2(mid, r.bottom())), 3.0, side_col(0));
    ui.painter().rect_filled(Rect::from_min_max(egui::pos2(mid, r.top()), r.max), 3.0, side_col(1));
}

/// Box entries of both sides as bars on one scale; the solid part is the entries a shot followed.
fn box_rows(ui: &mut Ui, s: &library::Summary) {
    let k = text_scale_pct() as f32 / 100.0;
    let w = ui.available_width();
    let most = s.teams.iter().map(|t| t.box_entries).max().unwrap_or(0).max(1) as f32;
    ui.spacing_mut().item_spacing.y = 8.0;
    for side in [0usize, 1] {
        let (all, shot) = (s.teams[side].box_entries, s.teams[side].box_entries_shot);
        let pct = if all > 0 { shot as f64 / all as f64 * 100.0 } else { 0.0 };
        let text = one_line(ui, &format!("{all} entries, {shot} with a shot ({pct:.0}%)"), body(12.0), TEXT_SECONDARY, w);
        // large text: the figures go under the name
        let two = text.size().x > w * 0.6 - 8.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, if two { 52.0 } else { 34.0 } * k), Sense::hover());
        let p = ui.painter().clone();
        let col = side_col(side);
        let name = one_line(ui, if side == 0 { &s.home_short } else { &s.away_short }, semi(12.0), TEXT_PRIMARY, w * 0.4);
        p.galley(r.min, name, TEXT_PRIMARY);
        p.galley(if two { egui::pos2(r.left(), r.top() + 18.0 * k) } else { egui::pos2(r.right() - text.size().x, r.top()) }, text, TEXT_SECONDARY);
        let bar = Rect::from_min_size(egui::pos2(r.left(), r.bottom() - 11.0), Vec2::new(w, 9.0));
        p.rect_filled(bar, 4.5, BG_BASE);
        for (n, a) in [(all, 90u8), (shot, 255)] {
            if n > 0 {
                p.rect_filled(Rect::from_min_size(bar.min, Vec2::new((w * n as f32 / most).max(9.0), 9.0)), 4.5, alpha(col, a));
            }
        }
        resp.on_hover_text("A completed pass or carry into the box, corners left out");
    }
}

/// The pitch: outline, halfway line, centre circle, both boxes. Hairlines on black.
fn pitch(ui: &mut Ui, r: Rect) {
    let p = ui.painter().clone();
    let line = Stroke::new(1.0, mix(TEXT_PRIMARY, BG_BASE, 22));
    let goal = mix(TEXT_PRIMARY, BG_BASE, 18);
    p.rect_filled(r, 8.0, mix(BG_BASE, BG_SURFACE, 60));
    p.rect_stroke(r.shrink(6.0), 4.0, line, egui::StrokeKind::Inside);
    let f = r.shrink(6.0);
    p.line_segment([egui::pos2(f.center().x, f.top()), egui::pos2(f.center().x, f.bottom())], line);
    let cr = (f.height() * 0.14).min(f.width() * 0.2);
    p.circle_stroke(f.center(), cr, line);
    // penalty boxes, each a third of the width deep
    let box_w = f.width() * 0.16;
    let box_h = f.height() * 0.56;
    for left in [true, false] {
        let (x0, x1) = if left { (f.left(), f.left() + box_w) } else { (f.right() - box_w, f.right()) };
        let y0 = f.center().y - box_h / 2.0;
        let y1 = f.center().y + box_h / 2.0;
        p.rect_stroke(Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1)), 2.0, line, egui::StrokeKind::Inside);
        // six-yard box and goal mouth
        let six_w = box_w * 0.42;
        let six_h = box_h * 0.52;
        let (sx0, sx1) = if left { (f.left(), f.left() + six_w) } else { (f.right() - six_w, f.right()) };
        p.rect_stroke(Rect::from_min_max(egui::pos2(sx0, f.center().y - six_h / 2.0), egui::pos2(sx1, f.center().y + six_h / 2.0)), 2.0, Stroke::new(1.0, goal), egui::StrokeKind::Inside);
        let (gx0, gx1) = if left { (f.left(), f.left() + 4.0) } else { (f.right() - 4.0, f.right()) };
        p.rect_filled(Rect::from_min_max(egui::pos2(gx0, f.center().y - six_h * 0.28), egui::pos2(gx1, f.center().y + six_h * 0.28)), 1.0, mix(TEXT_PRIMARY, BG_BASE, 40));
    }
}

/// 105 x 68 metres to the pitch rectangle. The feed keeps every event in its own side's attacking direction
/// with the left touchline at 68: the home side plays to the right, the away side is turned round.
fn to_px(r: Rect, side: usize, x: f64, y: f64) -> Pos2 {
    let f = r.shrink(6.0);
    let (x, y) = if side == 0 { (x, y) } else { (105.0 - x, 68.0 - y) };
    let (u, v) = ((x / 105.0).clamp(0.0, 1.0), 1.0 - (y / 68.0).clamp(0.0, 1.0));
    egui::pos2(f.left() + u as f32 * f.width(), f.top() + v as f32 * f.height())
}

fn arrow(p: &egui::Painter, from: Pos2, to: Pos2, col: Color32) {
    let st = Stroke::new(1.6, col);
    p.line_segment([from, to], st);
    let dir = to - from;
    let len = dir.length().max(1.0);
    let u = dir / len;
    let n = egui::vec2(-u.y, u.x);
    let head = 7.0;
    p.line_segment([to, to - u * head + n * head * 0.5], st);
    p.line_segment([to, to - u * head - n * head * 0.5], st);
    p.circle_filled(from, 3.0, col);
}

fn star(p: &egui::Painter, c: Pos2, radius: f32, col: Color32) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { radius } else { radius * 0.45 };
        pts.push(egui::pos2(c.x + rad * ang.cos(), c.y + rad * ang.sin()));
    }
    // a fan from the middle: the outline of a star is not convex
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, col);
    for q in &pts {
        mesh.colored_vertex(*q, col);
    }
    for i in 0..10 {
        mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1);
    }
    p.add(egui::Shape::mesh(mesh));
    // the edge line smooths the mesh and parts overlapping marks
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.0, BG_BASE)));
}

/// Goals as (side, where the move started, where the shot was taken). The analysis names events by position.
fn goal_arrows(m: &Match, analysis: Option<&serde_json::Value>) -> Vec<(usize, (f64, f64), (f64, f64))> {
    let at = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_u64()).and_then(|i| m.events.get(i as usize));
    analysis
        .and_then(|a| a.get("goals"))
        .and_then(|g| g.as_array())
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let shot = at(g.get("shot"))?;
            let first = at(g.get("chain")?.as_array()?.first())?;
            // a move that began with the other side's touch is turned into the scorer's direction
            let from = if first.side == shot.side { (first.x, first.y) } else { (105.0 - first.x, 68.0 - first.y) };
            Some((shot.side.idx(), from, (shot.x, shot.y)))
        })
        .collect()
}

/// Where each side entered the box (from the analysis entry list, by event id).
fn entry_points(m: &Match, analysis: Option<&serde_json::Value>) -> [Vec<(f64, f64)>; 2] {
    let mut out: [Vec<(f64, f64)>; 2] = [vec![], vec![]];
    let Some(a) = analysis else { return out };
    let teams = a.get("team").and_then(|t| t.as_array());
    for (side, t) in teams.into_iter().flatten().enumerate().take(2) {
        for e in t.get("entries").and_then(|x| x.as_array()).into_iter().flatten() {
            if let Some(idx) = e.get("idx").and_then(|v| v.as_u64()) {
                if let Some(ev) = m.events.get(idx as usize) {
                    out[side].push((ev.x, ev.y));
                }
            }
        }
    }
    out
}

/// The share of all box entries that came through the left, the centre and the right.
fn lane_split(analysis: Option<&serde_json::Value>) -> [f32; 3] {
    let mut lanes = [0usize; 3];
    for t in analysis.and_then(|a| a.get("team")).and_then(|t| t.as_array()).into_iter().flatten().take(2) {
        for e in t.get("entries").and_then(|x| x.as_array()).into_iter().flatten() {
            // analysis.json writes the lane as a word; older builds wrote an index
            let lane = match e.get("lane") {
                Some(serde_json::Value::String(s)) => match s.as_str() {
                    "Left" => 0,
                    "Right" => 2,
                    _ => 1,
                },
                other => other.and_then(|v| v.as_u64()).unwrap_or(1) as usize,
            };
            if lane < 3 {
                lanes[lane] += 1;
            }
        }
    }
    let total = lanes.iter().sum::<usize>().max(1) as f32;
    lanes.map(|n| n as f32 / total)
}

fn best_player(s: &library::Summary, side: usize) -> Option<&library::PlayerMeta> {
    s.players
        .iter()
        .filter(|p| p.side == side && p.minutes >= 1.0)
        .max_by(|a, b| a.vaep.partial_cmp(&b.vaep).unwrap_or(std::cmp::Ordering::Equal).then(a.goals.cmp(&b.goals)))
}

/// One player as a row that opens their card; true when it was clicked.
fn player_block(ui: &mut Ui, p: &library::PlayerMeta, width: f32, col: Color32, face: Option<&(egui::TextureHandle, f32)>) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 60.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &p.name));
    let t = hover(ui, &resp);
    let q = ui.painter();
    q.rect_filled(r, CONTROL_RADIUS as f32, mix(BG_LIFT, BG_CONTROL, (t * 100.0) as u32));
    let c = egui::pos2(r.left() + 32.0, r.center().y);
    avatar_disc(q, c, 24.0, &p.name, face, Stroke::new(1.5, col), col);
    let mut bits: Vec<String> = Vec::new();
    for (n, one, many) in [(p.goals, "goal", "goals"), (p.shots, "shot", "shots")] {
        if n > 0 {
            bits.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    bits.push(format!("VAEP {:.2}", p.vaep));
    let max = width - 78.0;
    let name = one_line(ui, &p.name, semi(14.0), TEXT_PRIMARY, max);
    let line = one_line(ui, &bits.join(" · "), body(12.0), TEXT_SECONDARY, max);
    let x = r.left() + 66.0;
    let y = r.center().y - (name.size().y + line.size().y) / 2.0;
    let nh = name.size().y;
    ui.painter().galley(egui::pos2(x, y), name, TEXT_PRIMARY);
    ui.painter().galley(egui::pos2(x, y + nh), line, TEXT_SECONDARY);
    resp.clicked()
}

/// Cumulative xG per side, one value a minute from kickoff.
struct XgSteps {
    home: Vec<f64>,
    away: Vec<f64>,
}

fn cumulative_xg(m: &Match) -> Option<XgSteps> {
    let n = (m.duration() / 60.0).max(90.0).ceil() as usize + 1;
    let mut sum = [vec![0.0; n], vec![0.0; n]];
    let mut any = false;
    for e in m.events.iter().filter(|e| e.kind == Kind::Shot && e.period <= 4) {
        let Some(s) = e.shot.as_ref().filter(|s| !s.own_goal) else { continue };
        sum[e.side.idx()][((e.t / 60.0).ceil() as usize).min(n - 1)] += s.xg_headline();
        any = true;
    }
    for v in &mut sum {
        for i in 1..n {
            v[i] += v[i - 1];
        }
    }
    let [home, away] = sum;
    any.then_some(XgSteps { home, away })
}

/// The match clock on a time line that also counts added time: where each period starts on it, in minutes.
#[derive(Clone, Copy)]
pub struct Clock([Option<f32>; 4]);

impl Default for Clock {
    fn default() -> Self {
        Clock([Some(0.0), Some(45.0), None, None])
    }
}

impl Clock {
    /// Minute on the clock when each period starts.
    const FROM: [f32; 5] = [0.0, 45.0, 90.0, 105.0, 120.0];

    pub(super) fn of(m: &Match) -> Clock {
        let mut c = Clock::default();
        for p in m.periods.iter().filter(|p| (1..=4).contains(&p.period)) {
            c.0[p.period as usize - 1] = Some(if p.period == 1 { 0.0 } else { (p.start_t / 60.0) as f32 });
        }
        c
    }

    /// Where a clock minute stands on the time line, with its name; None when that period was not played.
    pub(super) fn ticks(&self) -> Vec<(f32, String)> {
        let mut v = vec![];
        for (i, start) in self.0.iter().enumerate() {
            let Some(s) = start else { continue };
            v.push((*s, ["0", "HT", "90", "105"][i].to_string()));
            let mut minute = Self::FROM[i] + 15.0;
            while minute < Self::FROM[i + 1] {
                v.push((s + minute - Self::FROM[i], format!("{minute:.0}")));
                minute += 15.0;
            }
        }
        if self.0[2].is_none() {
            v.push((self.0[1].unwrap_or(45.0) + 45.0, "90".into()));
        }
        v
    }

    /// The clock at a point of the time line: 47 minutes in may be 45+2'.
    pub(super) fn name(&self, t: f32) -> String {
        let i = (0..4).rev().find(|i| self.0[*i].is_some_and(|s| t >= s)).unwrap_or(0);
        let minute = (Self::FROM[i] + t - self.0[i].unwrap_or(0.0)).max(1.0).round();
        let last = Self::FROM[i + 1];
        if minute > last { format!("{last:.0}+{:.0}'", minute - last) } else { format!("{minute:.0}'") }
    }
}

/// Momentum of a side at each minute, a short average taking the sawtooth out.
pub(super) fn wave(s: &library::Summary, k: usize) -> Vec<f32> {
    let v = &s.momentum[k];
    let n = v.len();
    (0..n).map(|i| (v[i.saturating_sub(1)] + 2.0 * v[i] + v[(i + 1).min(n - 1)]) / 4.0).collect()
}

/// The course chart: its plot, where momentum ends and the chances begin, and the last minute.
struct Course {
    r: Rect,
    split: f32,
    end: f32,
    clock: Clock,
}

impl Course {
    fn x(&self, minute: f32) -> f32 {
        self.r.left() + (minute / self.end).clamp(0.0, 1.0) * self.r.width()
    }

    fn draw(&self, p: &egui::Painter, s: &library::Summary, xg: Option<&XgSteps>) {
        let r = self.r;
        let grid = Stroke::new(1.0, alpha(BORDER_SUBTLE, 150));
        for (minute, label) in self.clock.ticks().into_iter().filter(|t| t.0 <= self.end) {
            let x = self.x(minute);
            p.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], grid);
            let align = if minute == 0.0 { egui::Align2::LEFT_CENTER } else { egui::Align2::CENTER_CENTER };
            if minute == 0.0 || x < r.right() - 8.0 {
                p.text(egui::pos2(x, r.bottom() + 12.0), align, label, body(11.0), TEXT_MUTED);
            }
        }
        let cols = [side_col(0), side_col(1)];
        if s.momentum[0].len() > 1 {
            let waves = [wave(s, 0), wave(s, 1)];
            let top = waves.iter().flatten().cloned().fold(0.01f32, f32::max);
            let (y0, y1) = (r.top() + 20.0, self.split - 22.0);
            let mid = (y0 + y1) / 2.0;
            for (k, sgn) in [(0usize, -1.0f32), (1, 1.0)] {
                let pts: Vec<Pos2> = waves[k].iter().enumerate().map(|(i, v)| egui::pos2(self.x(i as f32), mid + sgn * v / top * (y1 - y0) / 2.0)).collect();
                p.add(area_mesh(&pts, mid, alpha(cols[k], 90)));
                p.add(egui::Shape::line(pts, Stroke::new(1.6, cols[k])));
            }
            p.line_segment([egui::pos2(r.left(), mid), egui::pos2(r.right(), mid)], Stroke::new(1.0, BORDER_SUBTLE));
        }
        if let Some(xg) = xg {
            let (y0, y1) = (self.split + 6.0, r.bottom() - 4.0);
            p.text(egui::pos2(r.left() + 4.0, y0), egui::Align2::LEFT_CENTER, "xG added up", body(11.0), TEXT_MUTED);
            let max = xg.home.iter().chain(&xg.away).cloned().fold(0.5f64, f64::max);
            for (vals, col) in [(&xg.home, cols[0]), (&xg.away, cols[1])] {
                // steps: a chance adds its value in one go
                let y = |v: f64| y1 - (v / max) as f32 * (y1 - y0 - 6.0);
                let mut pts = vec![egui::pos2(self.x(0.0), y(0.0))];
                for (i, v) in vals.iter().enumerate().skip(1) {
                    if *v != vals[i - 1] {
                        pts.push(egui::pos2(self.x(i as f32), y(vals[i - 1])));
                        pts.push(egui::pos2(self.x(i as f32), y(*v)));
                    }
                }
                let last = *vals.last().unwrap_or(&0.0);
                pts.push(egui::pos2(self.x(vals.len() as f32 - 1.0), y(last)));
                p.add(area_mesh(&pts, y1, alpha(col, 26)));
                p.add(egui::Shape::line(pts, Stroke::new(2.0, col)));
            }
        }
        // the goals run through both charts
        for (side, minute, text) in &s.goals {
            let x = self.x(*minute);
            let col = cols[*side];
            p.line_segment([egui::pos2(x, r.top() + 16.0), egui::pos2(x, r.bottom())], Stroke::new(1.0, alpha(col, 130)));
            let label = p.layout_no_wrap(text.rsplit(' ').next().unwrap_or("").to_string(), semi(11.0), on(col));
            let w = label.size().x + 12.0;
            let at = Rect::from_center_size(egui::pos2(x.clamp(r.left() + w / 2.0, r.right() - w / 2.0), r.top() + 8.0), Vec2::new(w, 17.0));
            p.rect_filled(at, 8.5, col);
            p.galley(at.center() - label.size() / 2.0, label, on(col));
        }
    }

    /// A line at the pointer with what was going on in that minute.
    fn cursor(&self, p: &egui::Painter, s: &library::Summary, xg: Option<&XgSteps>, x: f32) {
        let minute = ((x - self.r.left()) / self.r.width() * self.end).round().clamp(0.0, self.end);
        let i = minute as usize;
        let x = self.x(minute);
        p.line_segment([egui::pos2(x, self.r.top()), egui::pos2(x, self.r.bottom())], Stroke::new(1.0, TEXT_PRIMARY));
        let (a, b) = (s.momentum[0].get(i).copied().unwrap_or(0.0), s.momentum[1].get(i).copied().unwrap_or(0.0));
        let who = if (a - b).abs() < 1e-3 { "Even".to_string() } else { format!("{} on top", if a > b { &s.home_short } else { &s.away_short }) };
        let goals = |side: usize| s.goals.iter().filter(|g| g.0 == side && g.1 <= minute).count();
        let title = format!("{}  {}–{}", self.clock.name(minute), goals(0), goals(1));
        let line = match xg {
            Some(xg) => format!("{who} · xG {:.2}–{:.2}", xg.home.get(i).or(xg.home.last()).unwrap_or(&0.0), xg.away.get(i).or(xg.away.last()).unwrap_or(&0.0)),
            None => who,
        };
        note(p, self.r, egui::pos2(x, self.r.top() + 74.0), &title, &line);
    }
}

/// The area between a curve and the horizontal line `base`, one quad per step: the outline is not convex, so
/// `Shape::convex_polygon` would fill straight across its valleys.
pub(super) fn area_mesh(pts: &[egui::Pos2], base: f32, fill: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    for w in pts.windows(2) {
        let k = mesh.vertices.len() as u32;
        for q in [egui::pos2(w[0].x, base), w[0], egui::pos2(w[1].x, base), w[1]] {
            mesh.colored_vertex(q, fill);
        }
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    egui::Shape::mesh(mesh)
}
