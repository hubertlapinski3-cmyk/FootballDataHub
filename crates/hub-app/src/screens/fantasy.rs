//! Fantasy: scouting for the 2026/27 Official Bundesliga Fantasy Manager. Filters, the three Star player picks, the Best
//! Buys table, a point-source breakdown of the selected player and the squad drawer with the automatic eleven.

use super::*;
use crate::layout::Class;
use egui::{CornerRadius, Rect, ScrollArea};
use matchhub::fantasy::{self as fx, Keep, MatchLine, Next, Panel, PlayerSeason, Pos, Predictions, Projections, Scorecard, Src, Strength};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const SORTS: [&str; 6] = ["Buy Score", "Pts / 90", "Steady / 90", "Attacking / 90", "Value / €M", "Total Pts"];

/// The season of every Bundesliga player from the stored matches.
#[derive(Default)]
pub struct Loaded {
    pub running: bool,
    pub version: u32,
    pub matches: usize,
    pub players: Vec<PlayerSeason>,
    pub strengths: BTreeMap<String, Strength>,
    /// every player line of the played matches, for the accuracy scorecard
    pub lines: Vec<MatchLine>,
    /// (home club, away club) of the matches on the device
    pub played: Vec<(String, String)>,
    pub error: Option<String>,
}

pub struct FantasyUi {
    /// 0 ALL, then GK, DEF, MID, FOR
    pub pos: usize,
    pub club: Option<String>,
    pub min_minutes: f32,
    pub sort: usize,
    pub desc: bool,
    pub selected: Option<u64>,
    pub keep: Keep,
    pub keep_loaded: bool,
    pub load: Arc<Mutex<Loaded>>,
    started: bool,
    /// players rated against the feeds and filters: rebuilt when the stamp changes
    pub rated: Vec<PlayerSeason>,
    stamp: (u32, String, i32, String),
    snap_stamp: String,
    pub strengths: BTreeMap<String, Strength>,
    pub next: BTreeMap<String, Vec<Next>>,
    /// the one projection table every view reads
    pub proj: Projections,
    pub predictions: Predictions,
    pub pred_loaded: bool,
    pub cards: Vec<Scorecard>,
    /// 0 Best Buys, 1 Planner
    pub tab: usize,
    pub swaps: Vec<(u64, u64)>,
    pub wildcard: bool,
    pub swap_out: Option<u64>,
    pub swap_in: Option<u64>,
    pub note: Option<String>,
}

impl Default for FantasyUi {
    fn default() -> Self {
        FantasyUi { pos: 0, club: None, min_minutes: 450.0, sort: 0, desc: true, selected: None, keep: Keep::default(), keep_loaded: false, load: Default::default(), started: false, rated: vec![], stamp: (u32::MAX, String::new(), -1, String::new()), snap_stamp: String::new(), strengths: Default::default(), next: Default::default(), proj: Default::default(), predictions: Default::default(), pred_loaded: false, cards: vec![], tab: 0, swaps: vec![], wildcard: false, swap_out: None, swap_in: None, note: None }
    }
}

fn sort_value(p: &PlayerSeason, sort: usize) -> f64 {
    match sort {
        0 => p.buy_score as f64,
        1 => p.pts_90,
        2 => p.floor_pts_90,
        3 => p.ceiling_pts_90,
        4 => p.value_per_m.unwrap_or(-1.0),
        _ => p.total as f64,
    }
}

/// The three-letter tag of a club for the next-opponent badges: `BVB (H)`.
fn tag(n: &Next) -> String {
    let t: String = n.opponent.split_whitespace().filter(|w| w.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false)).map(|w| w.chars().take(1).collect::<String>()).collect::<String>().to_uppercase();
    let t = if t.chars().count() >= 2 { t.chars().take(3).collect::<String>() } else { n.opponent.chars().take(3).collect::<String>().to_uppercase() };
    format!("{t} {}", if n.home { "H" } else { "A" })
}

fn pos_pill(ui: &mut Ui, pos: Pos) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(38.0, 18.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(BUTTON_RADIUS), BG_CONTROL);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, pos.label(), semi(11.0), accent());
}

impl App {
    pub fn fantasy_path(&self) -> std::path::PathBuf {
        crate::data::store_dir(&self.root, &self.data.mode).join("fantasy.json")
    }

    fn fantasy_save(&self) {
        let _ = self.fantasy.keep.save(&self.fantasy_path());
    }

    /// Hands the season to the screen (the harness and tests set it directly).
    pub fn fantasy_set(&mut self, players: Vec<PlayerSeason>, strengths: BTreeMap<String, Strength>, matches: usize) {
        let mut l = self.fantasy.load.lock().unwrap();
        l.players = players;
        l.strengths = strengths;
        l.matches = matches;
        l.version += 1;
        l.running = false;
        self.fantasy.started = true;
    }

    /// Hands the played lines and pairings to the screen (the harness and tests set them directly).
    pub fn fantasy_set_history(&mut self, lines: Vec<MatchLine>, played: Vec<(String, String)>) {
        let mut l = self.fantasy.load.lock().unwrap();
        l.lines = lines;
        l.played = played;
        l.version += 1;
    }

    fn fantasy_predictions_path(&self) -> std::path::PathBuf {
        crate::data::store_dir(&self.root, &self.data.mode).join("fantasy_predictions.json")
    }

    /// Reads the stored Bundesliga packets of the season in the background.
    fn fantasy_start(&mut self, ctx: &egui::Context) {
        if self.fantasy.started {
            return;
        }
        self.fantasy.started = true;
        let Some(cat) = self.data.catalog.clone() else {
            self.fantasy.load.lock().unwrap().error = Some("No league data yet. Pull the weekend matches first.".into());
            return;
        };
        let store = self.data.store.clone();
        let load = self.fantasy.load.clone();
        load.lock().unwrap().running = true;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut ms = vec![];
            if let Some(l) = cat.league("bundesliga") {
                for m in &l.matches {
                    if let Some(p) = store.cached_packet(m) {
                        if let Ok(x) = matchhub::catalog::read_packet(&p) {
                            ms.push(x);
                        }
                    }
                }
            }
            let players = fx::season(&ms);
            let st = fx::strengths(&ms);
            let lines: Vec<MatchLine> = ms.iter().flat_map(fx::score_match).collect();
            let club = |n: &str| matchhub::entities::entities().club_key(n, Some("Germany"));
            let played: Vec<(String, String)> = ms.iter().map(|m| (club(&m.teams[0].name), club(&m.teams[1].name))).collect();
            let mut l = load.lock().unwrap();
            l.lines = lines;
            l.played = played;
            l.matches = ms.len();
            l.players = players;
            l.strengths = st;
            l.version += 1;
            l.running = false;
            if ms.is_empty() {
                l.error = Some("No Bundesliga matches on this device yet. Pull the weekend matches to download them.".into());
            }
            ctx.request_repaint();
        });
    }

    /// The next three Bundesliga opponents of every club: the pulled ESPN fixtures, else the schedule fallback.
    fn fantasy_pulled_next(&self) -> BTreeMap<String, Vec<Next>> {
        let mut out: BTreeMap<String, Vec<Next>> = BTreeMap::new();
        if let Some(f) = &self.data.feeds {
            for x in f.fixtures.iter().filter(|x| x.league == "bundesliga") {
                let h = out.entry(x.home_club.clone()).or_default();
                if h.len() < 3 {
                    h.push(Next { opponent_club: x.away_club.clone(), opponent: x.away.clone(), home: true, date: x.kickoff.clone(), estimated: false });
                }
                let a = out.entry(x.away_club.clone()).or_default();
                if a.len() < 3 {
                    a.push(Next { opponent_club: x.home_club.clone(), opponent: x.home.clone(), home: false, date: x.kickoff.clone(), estimated: false });
                }
            }
        }
        out
    }

    /// `busy`: a pointer is down (a slider or a price being dragged); the squad solve for the saved snapshot waits for the release.
    fn fantasy_refresh(&mut self, busy: bool) {
        let (version, players, st, played) = {
            let l = self.fantasy.load.lock().unwrap();
            (l.version, l.players.clone(), l.strengths.clone(), l.played.clone())
        };
        if !self.fantasy.pred_loaded {
            self.fantasy.predictions = Predictions::load(&self.fantasy_predictions_path());
            self.fantasy.pred_loaded = true;
        }
        let stamp = (version, self.data.feeds.as_ref().map(|f| f.pulled_at.clone()).unwrap_or_default(), self.fantasy.min_minutes as i32, format!("{:?}", self.fantasy.keep.extra_points));
        let rebuilt = stamp != self.fantasy.stamp;
        if rebuilt {
            let mut ps = players;
            for p in &mut ps {
                fx::finish(p, &self.fantasy.keep.extra_points);
            }
            let mut clubs: Vec<(String, String)> = vec![];
            for p in &ps {
                if !clubs.iter().any(|c| c.0 == p.club) {
                    clubs.push((p.club.clone(), p.team.clone()));
                }
            }
            clubs.sort();
            let next = fx::merge_next(self.fantasy_pulled_next(), fx::fallback_next(&played, &clubs));
            fx::rate(&mut ps, &st, &next, self.fantasy.min_minutes as f64);
            self.fantasy.rated = ps;
            self.fantasy.next = next;
            self.fantasy.strengths = st;
            self.fantasy.stamp = stamp;
        }
        // every frame: prices and the chosen start chances flow into the one projection table
        let keep = &self.fantasy.keep;
        for p in &mut self.fantasy.rated {
            p.price_m = keep.prices.get(&p.id).copied();
            p.value_per_m = p.price_m.filter(|m| *m > 0.0).map(|m| p.pts_90 / m as f64);
        }
        self.fantasy.proj = fx::project(&self.fantasy.rated, &self.fantasy.strengths, &self.fantasy.next, &keep.start);
        fx::apply_projections(&mut self.fantasy.rated, &self.fantasy.proj);
        // the pre-kickoff snapshot of the coming matchday, whenever the table changes
        let snap_stamp = format!("{:?}|{:?}|{:?}|{}", self.fantasy.stamp, keep.start, keep.prices, keep.budget_m);
        if snap_stamp != self.fantasy.snap_stamp && !busy {
            self.fantasy.snap_stamp = snap_stamp;
            let cands: Vec<fx::Candidate> = fx::candidates(&self.fantasy.rated, &self.fantasy.proj, &keep.prices, 1);
            let sol = fx::solve_squad(&cands, keep.budget_m as f64);
            let now = chrono::Utc::now().to_rfc3339();
            if let Some(snap) = fx::snapshot(&self.fantasy.rated, &self.fantasy.proj, sol.as_ref(), &now) {
                if self.fantasy.predictions.record(snap, &now) {
                    let _ = self.fantasy.predictions.save(&self.fantasy_predictions_path());
                }
            }
            let lines = self.fantasy.load.lock().unwrap().lines.clone();
            let mut cards: Vec<Scorecard> = self.fantasy.predictions.snapshots.values().filter_map(|s| fx::score_snapshot(s, &lines)).collect();
            cards.sort_by(|a, b| b.key.cmp(&a.key));
            self.fantasy.cards = cards;
        }
    }

    fn fantasy_next_of(&self, club: &str) -> Vec<Next> {
        self.fantasy.next.get(club).cloned().unwrap_or_default()
    }

    fn fantasy_pool_player(&self, p: &PlayerSeason) -> fx::PoolPlayer {
        fx::PoolPlayer { id: p.id, pos: p.pos, club: p.team.clone(), price: p.price_m.map(|v| v as f64).filter(|v| *v > 0.0).unwrap_or(fx::DEFAULT_PRICE_M) }
    }

    /// Builds the exact best squad within the budget, its eleven and Stars (MD+1).
    pub fn fantasy_auto_build(&mut self) {
        let min = self.fantasy.min_minutes as f64;
        let pool: Vec<PlayerSeason> = self.fantasy.rated.iter().filter(|p| p.minutes >= min).cloned().collect();
        let cands = fx::candidates(&pool, &self.fantasy.proj, &self.fantasy.keep.prices, 1);
        let budget = self.fantasy.keep.budget_m as f64;
        match fx::solve_squad(&cands, budget) {
            Some(sol) => {
                self.fantasy.note = Some(format!("Optimal squad: {}-{}-{}, {:.0} projected points with the Stars, {:.1}M of {:.1}M", sol.formation.0, sol.formation.1, sol.formation.2, sol.total, sol.cost, budget));
                self.fantasy.keep.squad = sol.squad;
                self.fantasy.keep.stars = sol.stars.to_vec();
                self.fantasy_save();
            }
            None => self.fantasy.note = Some(format!("No squad fits the {budget:.1}M budget with these players")),
        }
    }

    /// Picks the best eleven and Stars of the current squad.
    pub fn fantasy_optimize_xi(&mut self) {
        let members = self.fantasy_members();
        match fx::optimize_xi(&members) {
            Some(l) => {
                self.fantasy.keep.stars = l.stars.to_vec();
                self.fantasy.note = Some(format!("Best eleven {}-{}-{}: {:.0} projected points with the Stars", l.eleven.formation.0, l.eleven.formation.1, l.eleven.formation.2, l.total));
                self.fantasy_save();
            }
            None => self.fantasy.note = Some("The squad has no legal eleven yet".into()),
        }
    }

    fn fantasy_members(&self) -> Vec<fx::Member> {
        self.fantasy.keep.squad.iter().filter_map(|id| self.fantasy.rated.iter().find(|p| p.id == *id)).map(|p| fx::Member { id: p.id, pos: p.pos, club: 0, score: self.fantasy.proj.expected(p.id, 1) }).collect()
    }

    pub fn fantasy_screen(&mut self, ui: &mut Ui) {
        self.in_column(ui, 1360.0, |s, ui| s.fantasy_inner(ui));
    }

    fn fantasy_inner(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if !self.fantasy.keep_loaded {
            self.fantasy.keep = Keep::load(&self.fantasy_path());
            self.fantasy.keep_loaded = true;
        }
        self.fantasy_start(&ctx);
        self.fantasy_refresh(ui.ctx().input(|i| i.pointer.any_down()));
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if top_bar(ui, "Build your", "Fantasy") {
                self.back();
            }
            let (running, err, matches) = {
                let l = self.fantasy.load.lock().unwrap();
                (l.running, l.error.clone(), l.matches)
            };
            if self.fantasy.rated.is_empty() {
                ui.add_space(12.0);
                let msg = if running { "Reading the Bundesliga matches…".to_string() } else { err.unwrap_or_else(|| "No Bundesliga players yet".into()) };
                ui.label(RichText::new(msg).font(body(13.0)).color(sub()));
                return;
            }
            let wide = self.class != Class::Compact && ui.available_width() >= 1000.0;
            let scope = format!("Official Bundesliga Fantasy Manager 2026/27 · {matches} matches · a Star scores 1.5x");
            ScrollArea::vertical().id_salt("fantasy").show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (i, l) in ["Best Buys", "Planner"].iter().enumerate() {
                        if chip(ui, l, self.fantasy.tab == i, true) {
                            self.fantasy.tab = i;
                        }
                    }
                    if wide {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(&scope).font(body(12.0)).color(TEXT_MUTED)));
                    }
                });
                if self.fantasy.tab == 1 {
                    ui.add_space(8.0);
                    self.fantasy_planner(ui, wide);
                    ui.add_space(24.0);
                    return;
                }
                self.fantasy_filters(ui);
                if !wide {
                    ui.label(RichText::new(&scope).font(body(12.0)).color(sub()));
                }
                self.fantasy_stars(ui);
                ui.add_space(12.0);
                let w = ui.available_width();
                let gap = 20.0;
                let side_w = 360.0;
                if wide {
                    let table_w = w - side_w - gap;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(Vec2::new(table_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(table_w);
                            pane_spacing(ui);
                            self.fantasy_table(ui, table_w, false);
                        });
                        ui.allocate_ui_with_layout(Vec2::new(side_w, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(side_w);
                            pane_spacing(ui);
                            self.fantasy_side(ui);
                        });
                    });
                } else {
                    self.fantasy_table(ui, w, true);
                    ui.add_space(12.0);
                    self.fantasy_side(ui);
                }
                ui.add_space(24.0);
            });
        });
    }

    fn fantasy_filters(&mut self, ui: &mut Ui) {
        let clubs: Vec<(String, String)> = {
            let mut m: BTreeMap<String, String> = BTreeMap::new();
            for p in &self.fantasy.rated {
                m.entry(p.club.clone()).or_insert_with(|| p.team.clone());
            }
            let mut v: Vec<(String, String)> = m.into_iter().collect();
            v.sort_by(|a, b| a.1.cmp(&b.1));
            v
        };
        let compact = self.class == Class::Compact;
        let club_combo = |s: &mut App, ui: &mut Ui, w: f32| {
            let cur = s.fantasy.club.as_ref().and_then(|k| clubs.iter().find(|c| &c.0 == k)).map(|c| c.1.clone()).unwrap_or_else(|| "All clubs".into());
            egui::ComboBox::from_id_salt("fantasy_club").truncate().selected_text(cur).width(w).show_ui(ui, |ui| {
                if ui.selectable_label(s.fantasy.club.is_none(), "All clubs").clicked() {
                    s.fantasy.club = None;
                }
                for (k, name) in &clubs {
                    if ui.selectable_label(s.fantasy.club.as_ref() == Some(k), name).clicked() {
                        s.fantasy.club = Some(k.clone());
                    }
                }
            });
        };
        let sort_combo = |s: &mut App, ui: &mut Ui, w: f32| {
            egui::ComboBox::from_id_salt("fantasy_sort").selected_text(SORTS[s.fantasy.sort.min(5)]).width(w).show_ui(ui, |ui| {
                for (i, l) in SORTS.iter().enumerate() {
                    if ui.selectable_label(s.fantasy.sort == i, *l).clicked() {
                        s.fantasy.sort = i;
                        s.fantasy.desc = true;
                    }
                }
            });
        };
        let chips = |s: &mut App, ui: &mut Ui| {
            for (i, l) in ["ALL", "GK", "DEF", "MID", "FOR"].iter().enumerate() {
                if chip(ui, l, s.fantasy.pos == i, true) {
                    s.fantasy.pos = i;
                }
            }
        };
        if compact {
            // a phone: no wrapped row of widgets (egui cannot measure it and the screen would widen); one row each
            ScrollArea::horizontal().id_salt("fantasy_pos").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| chips(self, ui));
            });
            let half = ((ui.available_width() - 8.0) / 2.0).max(90.0);
            ui.horizontal(|ui| {
                club_combo(self, ui, half);
                sort_combo(self, ui, half);
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Min minutes").font(body(12.0)).color(sub()));
                ui.spacing_mut().slider_width = (ui.available_width() - 130.0).clamp(60.0, 200.0);
                ui.add(egui::Slider::new(&mut self.fantasy.min_minutes, 0.0..=2000.0).step_by(30.0).fixed_decimals(0));
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                chips(self, ui);
                ui.add_space(8.0);
                club_combo(self, ui, 170.0);
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new("Min minutes").font(body(12.0)).color(sub())).extend());
                ui.spacing_mut().slider_width = 120.0;
                ui.add(egui::Slider::new(&mut self.fantasy.min_minutes, 0.0..=2000.0).step_by(30.0).fixed_decimals(0));
                ui.add_space(8.0);
                ui.label(RichText::new("Sort").font(body(12.0)).color(sub()));
                sort_combo(self, ui, 130.0);
            });
        }
    }

    fn fantasy_stars(&mut self, ui: &mut Ui) {
        let mut picks: Vec<PlayerSeason> = fx::star_picks(&self.fantasy.rated, self.fantasy.min_minutes as f64).into_iter().cloned().collect();
        // the best defender, midfielder and forward, most points first
        picks.sort_by(|a, b| b.star_pts().partial_cmp(&a.star_pts()).unwrap_or(std::cmp::Ordering::Equal));
        if picks.is_empty() {
            return;
        }
        ui.add_space(10.0);
        let w = ui.available_width();
        let cols = crate::layout::columns(w, 300.0, 16.0).min(3);
        let cw = crate::layout::column_w(w, cols, 16.0);
        let mut rank = 0usize;
        for chunk in picks.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for p in chunk {
                    let lead = rank == 0;
                    let next = self.fantasy_next_of(&p.club);
                    let (r, card_resp) = ui.allocate_exact_size(Vec2::new(cw, 132.0), Sense::click());
                    let card_resp = card_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    card_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &p.name));
                    let hv = hover(ui, &card_resp);
                    // the first pick is the lime card, the others stay charcoal: the row reads as a ranking
                    let (ink, quiet, chip_bg) = if lead { (ON_PRIMARY, ON_PRIMARY.gamma_multiply(0.72), ON_PRIMARY.gamma_multiply(0.12)) } else { (TEXT_PRIMARY, TEXT_SECONDARY, BG_CONTROL) };
                    let q = ui.painter().clone();
                    q.rect_filled(r, CornerRadius::same(CARD_RADIUS), if lead { mix(ACCENT_HOVER, ACCENT, (hv * 100.0) as u32) } else { mix(BG_LIFT, BG_SURFACE, (hv * 100.0) as u32) });
                    if !lead {
                        q.rect_stroke(r, CornerRadius::same(CARD_RADIUS), Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
                    }
                    let face = self.face_tex(p.id, &p.name);
                    let c = egui::pos2(r.left() + 54.0, r.top() + 52.0);
                    if face.is_some() {
                        super::avatar_disc(&q, c, 34.0, &p.name, face.as_ref(), Stroke::NONE, quiet);
                    } else {
                        let cr = Rect::from_center_size(c, Vec2::splat(60.0));
                        self.club_crest_in(&mut ui.new_child(egui::UiBuilder::new().max_rect(cr)), &p.team, matchhub::crests::country_of_slug("bundesliga"), 60.0);
                    }
                    // the points at the right, the name in what is left
                    let pts = q.layout_no_wrap(format!("{:.0}", p.star_pts().unwrap_or(0.0)), fig(38.0), ink);
                    let unit = q.layout_no_wrap("projected".into(), body(11.5), quiet);
                    let right = r.right() - 20.0;
                    let pw = pts.size().x.max(unit.size().x);
                    q.galley(egui::pos2(right - unit.size().x, r.top() + 64.0), unit, quiet);
                    q.galley(egui::pos2(right - pts.size().x, r.top() + 18.0), pts, ink);
                    let x = r.left() + 100.0;
                    let nw = right - pw - 12.0 - x;
                    let tag = format!("Star pick {} · {}", rank + 1, p.pos.label());
                    q.galley(egui::pos2(x, r.top() + 20.0), one_line(ui, &tag, semi(12.0), quiet, nw), quiet);
                    let whole = q.layout_no_wrap(p.name.clone(), head(20.0), ink).size().x <= nw;
                    q.galley(egui::pos2(x, r.top() + 36.0), one_line(ui, if whole { &p.name } else { &p.short }, head(20.0), ink, nw), ink);
                    q.galley(egui::pos2(x, r.top() + 66.0), one_line(ui, &p.team, body(12.5), quiet, nw), quiet);
                    let mut nx = r.left() + 20.0;
                    for n in next.iter().take(3) {
                        let g = one_line(ui, &format!("{}{} ({})", if n.estimated { "~" } else { "" }, n.opponent, if n.home { "H" } else { "A" }), semi(11.0), ink, 130.0);
                        let pill = Rect::from_min_size(egui::pos2(nx, r.bottom() - 34.0), Vec2::new(g.size().x + 16.0, 22.0));
                        if pill.right() > right {
                            break;
                        }
                        q.rect_filled(pill, 11.0, chip_bg);
                        q.galley(egui::pos2(pill.left() + 8.0, pill.center().y - g.size().y / 2.0), g, ink);
                        nx = pill.right() + 6.0;
                    }
                    if card_resp.clicked() {
                        self.fantasy.selected = Some(p.id);
                    }
                    rank += 1;
                }
            });
            ui.add_space(12.0);
        }
    }

    fn fantasy_visible(&self) -> Vec<PlayerSeason> {
        let f = &self.fantasy;
        let mut v: Vec<PlayerSeason> = f.rated.iter().filter(|p| p.minutes >= f.min_minutes as f64 && (f.pos == 0 || p.pos == Pos::ALL[f.pos - 1]) && f.club.as_ref().map(|c| &p.club == c).unwrap_or(true)).cloned().collect();
        v.sort_by(|a, b| {
            let o = sort_value(a, f.sort).partial_cmp(&sort_value(b, f.sort)).unwrap_or(std::cmp::Ordering::Equal).then(b.id.cmp(&a.id));
            if f.desc { o.reverse() } else { o }
        });
        v
    }

    fn fantasy_table(&mut self, ui: &mut Ui, width: f32, compact: bool) {
        let rows = self.fantasy_visible();
        ui.label(RichText::new("Best Buys").font(bold(15.0)).color(fg()));
        ui.label(RichText::new(format!("{} players · badges are the buy score: season points, the last five matches and the next three opponents", rows.len())).font(body(12.0)).color(sub()));
        ui.add_space(6.0);
        // column widths: player, next 3, pts, steady part, attacking part, price, buy score, shortlist
        let cols: Vec<(&str, f32, Option<usize>)> = if compact {
            vec![("Player", (width - 58.0 - 52.0 - 60.0 - 48.0).max(110.0), None), ("Pts / 90", 58.0, Some(1)), ("Buy", 52.0, Some(0)), ("Start", 60.0, None), ("", 48.0, None)]
        } else {
            let fixed = 140.0 + 3.0 * 58.0 + 82.0 + 52.0 + 72.0 + 96.0;
            vec![("Player", (width - fixed).max(170.0), None), ("Next 3", 140.0, None), ("Pts / 90", 58.0, Some(1)), ("Steady", 58.0, Some(2)), ("Attack", 58.0, Some(3)), ("€M", 82.0, Some(4)), ("Buy", 52.0, Some(0)), ("Start", 72.0, None), ("", 96.0, None)]
        };
        let total: f32 = cols.iter().map(|c| c.1).sum();
        let mut sort_to: Option<usize> = None;
        let mut open: Option<u64> = None;
        let mut toggle: Option<u64> = None;
        let mut start_to: Option<(u64, u8)> = None;
        let mut price: Option<(u64, f32)> = None;
        // a finger needs taller buttons than a pointer, and the padding of a pill would push them out of the cell
        let (row, btn) = if compact { (52.0, 40.0) } else { (46.0, 28.0) };
        ScrollArea::horizontal().id_salt("fantasy_x").auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (hr, _) = ui.allocate_exact_size(Vec2::new(total, 34.0), Sense::hover());
            let mut x = hr.left();
            for (name, cw, key) in &cols {
                let cell = Rect::from_min_size(egui::pos2(x, hr.top()), Vec2::new(*cw, hr.height()));
                let on = key.map(|k| k == self.fantasy.sort).unwrap_or(false);
                let arrow = if on { if self.fantasy.desc { crate::icon::CARET_DOWN } else { crate::icon::CARET_UP } } else { "" };
                let right = *name != "Player" && *name != "Next 3" && *name != "Start";
                let (pos, al) = if right { (egui::pos2(cell.right() - 8.0, cell.center().y), egui::Align2::RIGHT_CENTER) } else { (egui::pos2(cell.left() + 8.0, cell.center().y), egui::Align2::LEFT_CENTER) };
                ui.painter().text(pos, al, format!("{name}{arrow}"), semi(12.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                if let Some(k) = key {
                    if ui.interact(cell, ui.scope_id().with(("fsort", *k)), Sense::click()).clicked() {
                        sort_to = Some(*k);
                    }
                }
                x += cw;
            }
            ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            for (i, p) in rows.iter().take(60).enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(total, row), Sense::click());
                zebra(ui, r, i);
                let is_sel = self.fantasy.selected == Some(p.id);
                if is_sel {
                    ui.painter().rect_filled(r, 0.0, selected());
                    ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(2.0, r.height())), 0.0, accent());
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 0.0, BG_HOVER);
                }
                if resp.clicked() {
                    open = Some(p.id);
                }
                let pt = ui.painter().clone();
                let mut x = r.left();
                // player: position pill, crest, name (a phone: crest, then the position over the short name)
                if compact {
                    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 6.0, r.center().y - 10.0), Vec2::splat(20.0))));
                    self.club_crest_in(&mut cui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 20.0);
                    pt.text(egui::pos2(x + 32.0, r.center().y - 9.0), egui::Align2::LEFT_CENTER, p.pos.label(), semi(10.0), accent());
                    let g = one_line(ui, &p.short, semi(13.5), TEXT_PRIMARY, cols[0].1 - 38.0);
                    pt.galley(egui::pos2(x + 32.0, r.center().y + 1.0), g, TEXT_PRIMARY);
                } else {
                    let mut pill = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 8.0, r.center().y - 9.0), Vec2::new(38.0, 18.0))));
                    pos_pill(&mut pill, p.pos);
                    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 55.0, r.center().y - 14.0), Vec2::splat(28.0))));
                    match self.face_tex(p.id, &p.name) {
                        Some(f) => super::avatar_disc(&pt, egui::pos2(x + 69.0, r.center().y), 19.0, &p.name, Some(&f), Stroke::NONE, TEXT_SECONDARY),
                        None => self.club_crest_in(&mut cui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 28.0),
                    }
                    let g = one_line(ui, &p.name, semi(13.5), TEXT_PRIMARY, cols[0].1 - 100.0);
                    pt.galley(egui::pos2(x + 96.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                }
                x += cols[0].1;
                let mut ci = 1;
                if !compact {
                    let next = self.fantasy_next_of(&p.club);
                    let mut nx = x + 8.0;
                    for n in next.iter().take(3) {
                        let t = format!("{}{}", if n.estimated { "~" } else { "" }, tag(n));
                        let g = pt.layout_no_wrap(t, semi(11.0), TEXT_SECONDARY);
                        let w = g.size().x + 10.0;
                        let br = Rect::from_min_size(egui::pos2(nx, r.center().y - 9.0), Vec2::new(w, 18.0));
                        pt.rect_filled(br, CornerRadius::same(BUTTON_RADIUS), BG_SURFACE);
                        pt.galley(egui::pos2(br.left() + 5.0, br.center().y - g.size().y / 2.0), g, TEXT_SECONDARY);
                        nx += w + 4.0;
                    }
                    if next.is_empty() {
                        pt.text(egui::pos2(x + 8.0, r.center().y), egui::Align2::LEFT_CENTER, "—", body(13.0), TEXT_SECONDARY);
                    }
                    x += cols[1].1;
                    ci = 2;
                }
                let num = |x: f32, w: f32, v: f64| pt.text(egui::pos2(x + w - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{v:.1}"), fig(15.0), TEXT_PRIMARY);
                num(x, cols[ci].1, p.pts_90);
                x += cols[ci].1;
                ci += 1;
                if !compact {
                    num(x, cols[ci].1, p.floor_pts_90);
                    x += cols[ci].1;
                    num(x, cols[ci + 1].1, p.ceiling_pts_90);
                    x += cols[ci + 1].1;
                    // editable price in millions
                    let cell = Rect::from_min_size(egui::pos2(x + 4.0, r.center().y - 14.0), Vec2::new(cols[ci + 2].1 - 8.0, 28.0));
                    let mut v = p.price_m.unwrap_or(0.0);
                    let before = v;
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(cell));
                    c.spacing_mut().interact_size = Vec2::new(10.0, 28.0);
                    c.spacing_mut().button_padding.y = 0.0;
                    c.add_sized(cell.size(), egui::DragValue::new(&mut v).speed(0.1).range(0.0..=30.0).fixed_decimals(1).custom_formatter(|n, _| if n == 0.0 { format!("{:.1} est.", fx::DEFAULT_PRICE_M) } else { format!("{n:.1}") }));
                    if (v - before).abs() > 1e-6 {
                        price = Some((p.id, v));
                    }
                    x += cols[ci + 2].1;
                    ci += 3;
                }
                // buy score badge on a 15% tint of the rating colour
                let bw = cols[ci].1;
                let br = Rect::from_min_size(egui::pos2(x + bw - 8.0 - 36.0, r.center().y - 10.0), Vec2::new(36.0, 20.0));
                let c = rating_col(p.buy_score as f64);
                pt.rect_filled(br, CornerRadius::same(BUTTON_RADIUS), alpha(c, 38));
                pt.text(br.center(), egui::Align2::CENTER_CENTER, p.buy_score.to_string(), bold(12.0), c);
                x += bw;
                // start chance: a click goes 100, 75, 25, 0 and round
                let sp = self.fantasy.keep.start.get(&p.id).copied().unwrap_or(100);
                let scell = Rect::from_min_size(egui::pos2(x + 4.0, r.center().y - btn / 2.0), Vec2::new(cols[ci + 1].1 - 8.0, btn));
                let sc = if sp >= 100 { RATING_HIGH } else if sp >= 75 { RATING_MID } else { RATING_LOW };
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(scell));
                c.spacing_mut().interact_size = Vec2::new(10.0, btn);
                c.spacing_mut().button_padding = Vec2::ZERO;
                let label = fx::START_CHOICES.iter().find(|x| x.0 == sp).map(|x| x.1).unwrap_or("");
                let sresp = c.add_sized(scell.size(), egui::Button::new(RichText::new(format!("{sp}%")).font(semi(11.5)).color(sc)).wrap_mode(egui::TextWrapMode::Extend).fill(alpha(sc, 38)).stroke(Stroke::NONE).corner_radius(CornerRadius::same(BUTTON_RADIUS))).on_hover_text(format!("Start chance: {label}. Click to change."));
                if sresp.clicked() {
                    start_to = Some((p.id, fx::next_start(sp)));
                }
                x += cols[ci + 1].1;
                let on = self.fantasy.keep.shortlist.contains(&p.id);
                let sb = Rect::from_min_size(egui::pos2(x + 4.0, r.center().y - btn / 2.0), Vec2::new(cols[ci + 2].1 - 8.0, btn));
                let label = if compact { if on { "-" } else { "+" } } else if on { "Listed" } else { "+ Shortlist" };
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(sb));
                c.spacing_mut().interact_size = Vec2::new(10.0, btn);
                c.spacing_mut().button_padding = Vec2::ZERO;
                let resp = c.add_sized(sb.size(), egui::Button::new(RichText::new(label).font(semi(11.5)).color(if on { accent() } else { TEXT_SECONDARY })).wrap_mode(egui::TextWrapMode::Extend).fill(if on { selected() } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, if on { accent() } else { BORDER_SUBTLE })).corner_radius(CornerRadius::same(BUTTON_RADIUS)));
                if resp.clicked() {
                    toggle = Some(p.id);
                }
            }
        });
        if let Some(k) = sort_to {
            if self.fantasy.sort == k {
                self.fantasy.desc = !self.fantasy.desc;
            } else {
                self.fantasy.sort = k;
                self.fantasy.desc = true;
            }
        }
        if let Some(id) = open {
            self.fantasy.selected = Some(id);
        }
        if let Some((id, v)) = price {
            if v <= 0.0 {
                self.fantasy.keep.prices.remove(&id);
            } else {
                self.fantasy.keep.prices.insert(id, v);
            }
            self.fantasy_save();
        }
        if let Some((id, v)) = start_to {
            if v >= 100 {
                self.fantasy.keep.start.remove(&id);
            } else {
                self.fantasy.keep.start.insert(id, v);
            }
            self.fantasy_save();
        }
        if let Some(id) = toggle {
            let s = &mut self.fantasy.keep.shortlist;
            match s.iter().position(|x| *x == id) {
                Some(i) => {
                    s.remove(i);
                }
                None => s.push(id),
            }
            self.fantasy_save();
        }
    }

    fn fantasy_side(&mut self, ui: &mut Ui) {
        if let Some(p) = self.fantasy.selected.and_then(|id| self.fantasy.rated.iter().find(|p| p.id == id)).cloned() {
            self.fantasy_breakdown(ui, &p);
            ui.add_space(12.0);
        }
        self.fantasy_squad(ui);
    }

    fn fantasy_breakdown(&mut self, ui: &mut Ui, p: &PlayerSeason) {
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 20.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                match self.face_tex(p.id, &p.name) {
                    Some(f) => {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                        super::avatar_disc(ui.painter(), r.center(), 28.0, &p.name, Some(&f), Stroke::new(1.0, BORDER_SUBTLE), TEXT_SECONDARY);
                    }
                    None => self.club_crest_in(ui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 44.0),
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(&p.name).font(head(20.0)).color(fg())).truncate());
                    ui.horizontal(|ui| {
                        pos_pill(ui, p.pos);
                        ui.add(egui::Label::new(RichText::new(format!("{} · {} matches · {:.0} min", p.team, p.matches, p.minutes)).font(body(12.0)).color(sub())).truncate());
                    });
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} points · {:.1} per 90 · {:.1} steady + {:.1} from attack", p.total, p.pts_90, p.floor_pts_90, p.ceiling_pts_90)).font(body(12.0)).color(sub()));
            let cur = self.fantasy.keep.start.get(&p.id).copied().unwrap_or(100);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Start chance").font(body(12.0)).color(sub()));
                egui::ComboBox::from_id_salt(("fantasy_start", p.id)).selected_text(fx::START_CHOICES.iter().find(|c| c.0 == cur).map(|c| format!("{}% {}", c.0, c.1)).unwrap_or_default()).width(130.0).show_ui(ui, |ui| {
                    for (pct, label) in fx::START_CHOICES {
                        if ui.selectable_label(cur == pct, format!("{pct}% {label}")).clicked() {
                            if pct >= 100 {
                                self.fantasy.keep.start.remove(&p.id);
                            } else {
                                self.fantasy.keep.start.insert(p.id, pct);
                            }
                            let _ = self.fantasy.keep.save(&self.fantasy_path());
                        }
                    }
                });
                if let Some(r) = self.fantasy.proj.get(p.id, 1) {
                    ui.label(RichText::new(format!("xP {:.0}", r.expected_pts)).font(semi(12.0)).color(fg()));
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Point sources").font(bold(12.0)).color(TEXT_SECONDARY));
            let b = fx::breakdown(&p.tally, p.pos);
            let max = b.iter().map(|x| x.1.abs()).max().unwrap_or(1).max(1) as f32;
            for (panel, v) in b {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (lr, _) = ui.allocate_exact_size(Vec2::new(112.0, 20.0), Sense::hover());
                    ui.painter().text(lr.left_center(), egui::Align2::LEFT_CENTER, panel.label(), body(12.0), sub());
                    let (tr, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() - 48.0).max(40.0), 20.0), Sense::hover());
                    let track = Rect::from_center_size(tr.center(), Vec2::new(tr.width(), 6.0));
                    ui.painter().rect_filled(track, CornerRadius::same(3), BG_SURFACE);
                    let w = track.width() * v.abs() as f32 / max;
                    ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(w, 6.0)), CornerRadius::same(3), if panel == Panel::Deductions { RATING_LOW } else { TEXT_SECONDARY });
                    let (vr, _) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::hover());
                    ui.painter().text(vr.right_center(), egui::Align2::RIGHT_CENTER, format!("{v:+}"), semi(12.0), fg());
                });
            }
            // the rules behind the numbers, biggest first
            let mut lines: Vec<(&str, u32, i32)> = Src::ALL.iter().filter(|s| p.tally[**s as usize] > 0).map(|s| (s.rule().label, p.tally[*s as usize], p.tally[*s as usize] as i32 * s.rule().pts[p.pos.idx()])).collect();
            lines.sort_by_key(|l| -l.2.abs());
            ui.add_space(6.0);
            for (label, n, pts) in lines.into_iter().take(6) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{label} × {n}")).font(body(12.0)).color(sub()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{pts:+}")).font(semi(12.0)).color(if pts < 0 { RATING_LOW } else { fg() }));
                    });
                });
            }
        });
    }

    fn fantasy_squad(&mut self, ui: &mut Ui) {
        let by_id: BTreeMap<u64, PlayerSeason> = self.fantasy.rated.iter().map(|p| (p.id, p.clone())).collect();
        let squad: Vec<PlayerSeason> = self.fantasy.keep.squad.iter().filter_map(|i| by_id.get(i).cloned()).collect();
        let proj = self.fantasy.proj.clone();
        let score = |p: &PlayerSeason| proj.expected(p.id, 1);
        let members: Vec<fx::Member> = squad.iter().map(|p| fx::Member { id: p.id, pos: p.pos, club: 0, score: score(p) }).collect();
        let pairs: Vec<(Pos, &str)> = squad.iter().map(|p| (p.pos, p.team.as_str())).collect();
        let problems = fx::squad_problems(&pairs, true);
        let mut remove: Option<u64> = None;
        let mut star: Option<u64> = None;
        let mut add: Option<u64> = None;
        let (mut auto_build, mut opt_xi) = (false, false);
        let note = self.fantasy.note.clone();
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("Squad & Auto-11").font(bold(13.0)).color(accent()));
            ui.label(RichText::new(format!("{} of {} players · 2 GK, up to 6 DEF, 6 MID and 4 FOR, 3 per club at most", squad.len(), fx::SQUAD_SIZE)).font(body(12.0)).color(sub()));
            ui.horizontal_wrapped(|ui| {
                if cta(ui, "Auto-Build Optimal Squad", true) {
                    auto_build = true;
                }
                if ghost(ui, "Optimize My XI & Stars", lt()) {
                    opt_xi = true;
                }
            });
            if let Some(n) = &note {
                ui.label(RichText::new(n).font(body(12.0)).color(sub()));
            }
            if let Some(id) = self.fantasy.selected {
                if !self.fantasy.keep.squad.contains(&id) && by_id.contains_key(&id) && ghost(ui, "Add selected player to squad", lt()) {
                    add = Some(id);
                }
            }
            for p in &squad {
                ui.horizontal(|ui| {
                    pos_pill(ui, p.pos);
                    ui.add(egui::Label::new(RichText::new(&p.short).font(semi(13.0)).color(fg())).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Remove").font(semi(11.0)).color(fg())).fill(BG_SURFACE).corner_radius(CornerRadius::same(BUTTON_RADIUS))).clicked() {
                            remove = Some(p.id);
                        }
                        let on = self.fantasy.keep.stars.contains(&p.id);
                        if ui.add(egui::Button::new(RichText::new("1.5x").font(semi(11.0)).color(if on { ON_PRIMARY } else { fg() })).fill(if on { accent() } else { BG_SURFACE }).corner_radius(CornerRadius::same(BUTTON_RADIUS))).clicked() {
                            star = Some(p.id);
                        }
                        ui.label(RichText::new(format!("{:.0}", score(p))).font(body(12.0)).color(sub()));
                    });
                });
            }
            for pr in &problems {
                ui.label(RichText::new(pr).font(body(12.0)).color(RATING_MID));
            }
            if let Some(l) = fx::optimize_xi(&members) {
                ui.add_space(8.0);
                let chosen: Vec<u64> = if self.fantasy.keep.stars.len() == 3 && self.fantasy.keep.stars.iter().all(|i| l.eleven.ids.contains(i)) { self.fantasy.keep.stars.clone() } else { l.stars.to_vec() };
                let total = fx::with_stars(&l.eleven, &members, &chosen);
                ui.label(RichText::new(format!("Auto-11 · {}-{}-{} · {:.0} projected points", l.eleven.formation.0, l.eleven.formation.1, l.eleven.formation.2, total)).font(bold(13.0)).color(fg()));
                let eleven: Vec<PitchPlayer> = l.eleven.ids.iter().filter_map(|i| by_id.get(i)).map(|p| (p.pos, p.short.clone(), score(p), chosen.contains(&p.id), self.face_tex(p.id, &p.name))).collect();
                ui.add_space(6.0);
                tactics_pitch(ui, &eleven);
                ui.label(RichText::new("The figures are projected points; lime marks the three Stars at 1.5x.").font(body(12.0)).color(sub()));
            }
            if squad.is_empty() {
                ui.label(RichText::new("Shortlist players, select one and add it here. Three Stars score 1.5x.").font(body(12.0)).color(sub()));
            }
        });
        if auto_build {
            self.fantasy_auto_build();
        }
        if opt_xi {
            self.fantasy_optimize_xi();
        }
        let mut changed = false;
        if let Some(id) = add {
            let mut next: Vec<(Pos, String)> = squad.iter().map(|p| (p.pos, p.team.clone())).collect();
            if let Some(p) = by_id.get(&id) {
                next.push((p.pos, p.team.clone()));
                let pairs: Vec<(Pos, &str)> = next.iter().map(|(a, b)| (*a, b.as_str())).collect();
                if fx::squad_problems(&pairs, false).is_empty() {
                    self.fantasy.keep.squad.push(id);
                    changed = true;
                } else {
                    self.toast = Some((fx::squad_problems(&pairs, false).remove(0), self.now + 3.0));
                }
            }
        }
        if let Some(id) = remove {
            self.fantasy.keep.squad.retain(|x| *x != id);
            self.fantasy.keep.stars.retain(|x| *x != id);
            changed = true;
        }
        if let Some(id) = star {
            let s = &mut self.fantasy.keep.stars;
            if let Some(i) = s.iter().position(|x| *x == id) {
                s.remove(i);
            } else if s.len() < 3 {
                s.push(id);
            } else {
                self.toast = Some(("Three Stars at most".into(), self.now + 3.0));
            }
            changed = true;
        }
        if changed {
            self.fantasy_save();
        }
    }
}

/// Position, name, projected points, whether the player is one of the three Stars, and the portrait.
type PitchPlayer = (Pos, String, f64, bool, Option<(egui::TextureHandle, f32)>);

/// The eleven on a dark pitch, attack at the top: portraits, or shirts for whom there is none.
fn tactics_pitch(ui: &mut Ui, eleven: &[PitchPlayer]) {
    let w = ui.available_width();
    let h = (w * 1.2).min(560.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(r);
    let line = Stroke::new(1.0, BORDER_SUBTLE);
    p.rect_filled(r, 20.0, BG_BASE);
    p.rect_stroke(r, 20.0, line, egui::StrokeKind::Inside);
    p.line_segment([r.left_center(), r.right_center()], line);
    p.circle_stroke(r.center(), w * 0.13, line);
    for top in [true, false] {
        for (bw, bh) in [(0.52, 0.13), (0.24, 0.05)] {
            let y = if top { r.top() } else { r.bottom() - h * bh };
            p.rect_stroke(egui::Rect::from_min_size(egui::pos2(r.center().x - w * bw / 2.0, y), Vec2::new(w * bw, h * bh)), 4.0, line, egui::StrokeKind::Inside);
        }
    }
    for (pos, y) in [(Pos::FOR, 0.14), (Pos::MID, 0.38), (Pos::DEF, 0.63), (Pos::GK, 0.86)] {
        let row: Vec<&PitchPlayer> = eleven.iter().filter(|x| x.0 == pos).collect();
        let cell = w / row.len().max(1) as f32;
        for (i, (_, name, pts, star, face)) in row.iter().enumerate() {
            // the outer players of a line sit a little deeper, so a line reads as a shape and not as a row
            let off = if row.len() > 2 { ((i as f32 + 0.5) / row.len() as f32 - 0.5).abs() * 0.07 * h } else { 0.0 };
            let c = egui::pos2(r.left() + cell * (i as f32 + 0.5), r.top() + h * y + off - 6.0);
            let mut under = c.y + 19.0;
            if face.is_some() {
                let ring = if *star { ACCENT } else { BORDER_SUBTLE };
                super::avatar_disc(&p, c, 21.0, name, face.as_ref(), Stroke::new(if *star { 2.5 } else { 1.0 }, ring), TEXT_SECONDARY);
                under = c.y + 24.0;
                let g = p.layout_no_wrap(format!("{pts:.0}"), fig(11.0), if *star { ACCENT } else { TEXT_SECONDARY });
                p.galley(egui::pos2(c.x - g.size().x / 2.0, under + 13.0), g, TEXT_SECONDARY);
            } else {
                shirt(&p, c, 34.0, if *star { ACCENT } else { TEXT_PRIMARY });
                p.text(egui::pos2(c.x, c.y + 2.0), egui::Align2::CENTER_CENTER, format!("{pts:.0}"), egui::FontId::new(9.5, fig(9.5).family), ON_SILVER);
            }
            let g = super::one_line(ui, name, semi(10.5), TEXT_PRIMARY, cell - 4.0);
            p.galley(egui::pos2(c.x - g.size().x / 2.0, under), g, TEXT_PRIMARY);
        }
    }
}

// ------------------------------------------------------------------ planner and accuracy

impl App {
    /// The Planner tab: the three-matchday matrix of the squad, the transfer sandbox and the model scorecard.
    fn fantasy_planner(&mut self, ui: &mut Ui, wide: bool) {
        let w = ui.available_width();
        let gap = 20.0;
        let side_w = 360.0;
        if wide {
            let table_w = w - side_w - gap;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(Vec2::new(table_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(table_w);
                    pane_spacing(ui);
                    self.fantasy_matrix(ui, table_w);
                });
                ui.allocate_ui_with_layout(Vec2::new(side_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(side_w);
                    pane_spacing(ui);
                    self.fantasy_sandbox(ui);
                    ui.add_space(12.0);
                    self.fantasy_eleven(ui);
                    ui.add_space(12.0);
                    self.fantasy_accuracy(ui);
                });
            });
        } else {
            self.fantasy_matrix(ui, w);
            ui.add_space(12.0);
            self.fantasy_eleven(ui);
            ui.add_space(12.0);
            self.fantasy_sandbox(ui);
            ui.add_space(12.0);
            self.fantasy_accuracy(ui);
        }
    }

    /// The best eleven of the squad for the next matchday, on the pitch.
    fn fantasy_eleven(&mut self, ui: &mut Ui) {
        let Some(l) = fx::optimize_xi(&self.fantasy_members()) else { return };
        let stars = &self.fantasy.keep.stars;
        let chosen: Vec<u64> = if stars.len() == 3 && stars.iter().all(|i| l.eleven.ids.contains(i)) { stars.clone() } else { l.stars.to_vec() };
        let eleven: Vec<PitchPlayer> = l.eleven.ids.iter().filter_map(|i| self.fantasy.rated.iter().find(|p| p.id == *i)).cloned().collect::<Vec<_>>().iter().map(|p| (p.pos, p.short.clone(), self.fantasy.proj.expected(p.id, 1), chosen.contains(&p.id), self.face_tex(p.id, &p.name))).collect();
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            headline(ui, &format!("Tactics {}-{}-{}", l.eleven.formation.0, l.eleven.formation.1, l.eleven.formation.2), 34.0);
            tactics_pitch(ui, &eleven);
        });
    }

    fn fantasy_matrix(&mut self, ui: &mut Ui, width: f32) {
        let squad: Vec<PlayerSeason> = self.fantasy.keep.squad.iter().filter_map(|id| self.fantasy.rated.iter().find(|p| p.id == *id).cloned()).collect();
        ui.label(RichText::new("The next three matchdays").font(bold(15.0)).color(fg()));
        ui.label(RichText::new("Expected points of your squad: chance to start, usual points per 90 and the opponent. ~ marks an estimated fixture order.").font(body(12.0)).color(sub()));
        ui.add_space(6.0);
        if squad.is_empty() {
            card(lt()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Your squad is empty.").font(body(13.0)).color(fg()));
                if cta(ui, "Auto-Build Optimal Squad", true) {
                    self.fantasy_auto_build();
                }
                if let Some(n) = &self.fantasy.note {
                    ui.label(RichText::new(n).font(body(12.0)).color(sub()));
                }
            });
            return;
        }
        let mut rows: Vec<&PlayerSeason> = squad.iter().collect();
        rows.sort_by(|a, b| a.pos.cmp(&b.pos).then(self.fantasy.proj.total(b.id).partial_cmp(&self.fantasy.proj.total(a.id)).unwrap()));
        // a phone gets narrow columns: the opponent code over the points, no crest
        let compact = width < 560.0;
        let cols = if compact {
            [("Player", (width - 3.0 * 62.0 - 50.0).max(90.0)), ("Next", 62.0), ("2nd", 62.0), ("3rd", 62.0), ("Sum", 50.0)]
        } else {
            [("Player", (width - 3.0 * 112.0 - 74.0).max(160.0)), ("Next", 112.0), ("Second", 112.0), ("Third", 112.0), ("Sum", 74.0)]
        };
        let total: f32 = cols.iter().map(|c| c.1).sum();
        ScrollArea::horizontal().id_salt("fantasy_plan_x").auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (hr, _) = ui.allocate_exact_size(Vec2::new(total, 32.0), Sense::hover());
            let mut x = hr.left();
            for (name, cw) in cols {
                let right = name != "Player";
                ui.painter().text(if right { egui::pos2(x + cw - 8.0, hr.center().y) } else { egui::pos2(x + 8.0, hr.center().y) }, if right { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER }, name, semi(12.0), TEXT_SECONDARY);
                x += cw;
            }
            ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            for (i, p) in rows.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(Vec2::new(total, if compact { 48.0 } else { 42.0 }), Sense::hover());
                zebra(ui, r, i);
                let pt = ui.painter().clone();
                if compact {
                    pt.text(egui::pos2(r.left() + 8.0, r.center().y - 8.0), egui::Align2::LEFT_CENTER, p.pos.label(), semi(10.0), accent());
                    let g = one_line(ui, &p.short, semi(13.0), TEXT_PRIMARY, cols[0].1 - 12.0);
                    pt.galley(egui::pos2(r.left() + 8.0, r.center().y + 1.0), g, TEXT_PRIMARY);
                } else {
                    let mut pill = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(r.left() + 8.0, r.center().y - 9.0), Vec2::new(38.0, 18.0))));
                    pos_pill(&mut pill, p.pos);
                    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(r.left() + 52.0, r.center().y - 10.0), Vec2::splat(20.0))));
                    self.club_crest_in(&mut cui, &p.team, matchhub::crests::country_of_slug("bundesliga"), 20.0);
                    let g = one_line(ui, &p.name, semi(13.5), TEXT_PRIMARY, cols[0].1 - 84.0);
                    pt.galley(egui::pos2(r.left() + 78.0, r.center().y - g.size().y / 2.0), g, TEXT_PRIMARY);
                }
                let mut x = r.left() + cols[0].1;
                let mut sum = 0.0;
                for md in 1..=3u8 {
                    let cw = cols[md as usize].1;
                    let cell = self.fantasy.proj.get(p.id, md).cloned();
                    match cell {
                        Some(pr) => {
                            sum += pr.expected_pts;
                            let code = tag(&Next { opponent_club: pr.opponent_club.clone(), opponent: pr.opponent.clone(), home: pr.home, date: pr.date.clone(), estimated: pr.estimated });
                            let code = format!("{}{code}", if pr.estimated { "~" } else { "" });
                            if compact {
                                pt.text(egui::pos2(x + cw - 6.0, r.center().y - 9.0), egui::Align2::RIGHT_CENTER, code, body(10.0), TEXT_SECONDARY);
                                pt.text(egui::pos2(x + cw - 6.0, r.center().y + 8.0), egui::Align2::RIGHT_CENTER, format!("{:.0}", pr.expected_pts), fig(13.0), TEXT_PRIMARY);
                            } else {
                                let mut cr = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 6.0, r.center().y - 8.0), Vec2::splat(16.0))));
                                self.club_crest_in(&mut cr, &pr.opponent, matchhub::crests::country_of_slug("bundesliga"), 16.0);
                                pt.text(egui::pos2(x + 26.0, r.center().y), egui::Align2::LEFT_CENTER, code, body(11.0), TEXT_SECONDARY);
                                pt.text(egui::pos2(x + cw - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{:.0}", pr.expected_pts), fig(15.0), TEXT_PRIMARY);
                            }
                        }
                        None => {
                            pt.text(egui::pos2(x + cw - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, "—", body(13.0), TEXT_SECONDARY);
                        }
                    }
                    x += cw;
                }
                pt.text(egui::pos2(x + cols[4].1 - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{sum:.0}"), fig(15.0), accent());
            }
            // the best eleven with Stars in each matchday
            let pool: Vec<fx::PoolPlayer> = squad.iter().map(|p| self.fantasy_pool_player(p)).collect();
            let v = fx::squad_value(&pool, &self.fantasy.proj);
            let (r, _) = ui.allocate_exact_size(Vec2::new(total, 40.0), Sense::hover());
            ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, BORDER_SUBTLE));
            ui.painter().text(egui::pos2(r.left() + 8.0, r.center().y), egui::Align2::LEFT_CENTER, "Best XI with Stars", semi(13.0), TEXT_PRIMARY);
            // three matchday totals in MD+1..MD+3, the sum in the last column: the sum used to be drawn one
            // column past the table, which is what printed as "7108" outside the row
            let mut x = r.left() + cols[0].1;
            for (k, val) in v.iter().enumerate() {
                x += cols[k + 1].1;
                ui.painter().text(egui::pos2(x - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{val:.0}"), fig(if compact { 13.0 } else { 15.0 }), TEXT_PRIMARY);
            }
            ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{:.0}", v.iter().sum::<f64>()), fig(if compact { 13.0 } else { 15.0 }), accent());
        });
    }

    /// Out to In transfers with budget, club and limit checks and the 3-MD gain, before anything is saved.
    fn fantasy_sandbox(&mut self, ui: &mut Ui) {
        let rated = self.fantasy.rated.clone();
        let squad_ids = self.fantasy.keep.squad.clone();
        let squad: Vec<fx::PoolPlayer> = squad_ids.iter().filter_map(|id| rated.iter().find(|p| p.id == *id)).map(|p| self.fantasy_pool_player(p)).collect();
        let min = self.fantasy.min_minutes as f64;
        let mut inn_pool: Vec<&PlayerSeason> = rated.iter().filter(|p| !squad_ids.contains(&p.id) && p.minutes >= min).collect();
        inn_pool.sort_by(|a, b| self.fantasy.proj.total(b.id).partial_cmp(&self.fantasy.proj.total(a.id)).unwrap());
        inn_pool.truncate(80);
        let pool: Vec<fx::PoolPlayer> = inn_pool.iter().map(|p| self.fantasy_pool_player(p)).collect();
        let name = |id: u64| rated.iter().find(|p| p.id == id).map(|p| p.short.clone()).unwrap_or_default();
        let mode = if self.fantasy.wildcard { fx::TransferMode::Unlimited } else { fx::TransferMode::Normal };
        let budget = self.fantasy.keep.budget_m as f64;
        let res = fx::evaluate_transfers(&squad, &pool, &self.fantasy.swaps, mode, budget, &self.fantasy.proj);
        let (mut queue, mut clear, mut commit, mut drop_at) = (false, false, false, None);
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new("Transfer sandbox").font(bold(13.0)).color(accent()));
            ui.horizontal(|ui| {
                if chip(ui, &(if ui.available_width() < 400.0 { format!("Normal ({})", fx::NORMAL_TRANSFER_LIMIT) } else { format!("Normal ({} per matchday)", fx::NORMAL_TRANSFER_LIMIT) }), !self.fantasy.wildcard, true) {
                    self.fantasy.wildcard = false;
                }
                if chip(ui, "Wildcard", self.fantasy.wildcard, true) {
                    self.fantasy.wildcard = true;
                }
            });
            if squad.is_empty() {
                ui.label(RichText::new("Build a squad first.").font(body(12.0)).color(sub()));
                return;
            }
            let out_text = self.fantasy.swap_out.map(name).unwrap_or_else(|| "Out".into());
            let in_text = self.fantasy.swap_in.map(name).unwrap_or_else(|| "In".into());
            // both lists and the arrow share the card's width
            let half = ((ui.available_width() - 40.0) / 2.0).min(150.0);
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("sandbox_out").truncate().selected_text(out_text).width(half).show_ui(ui, |ui| {
                    for p in &squad {
                        if ui.selectable_label(self.fantasy.swap_out == Some(p.id), format!("{} {}", p.pos.label(), name(p.id))).clicked() {
                            self.fantasy.swap_out = Some(p.id);
                        }
                    }
                });
                ui.label(RichText::new(crate::icon::ARROW_RIGHT).font(body(13.0)).color(sub()));
                egui::ComboBox::from_id_salt("sandbox_in").truncate().selected_text(in_text).width(half).show_ui(ui, |ui| {
                    for p in &pool {
                        if ui.selectable_label(self.fantasy.swap_in == Some(p.id), format!("{} {} {:.1}M", p.pos.label(), name(p.id), p.price)).clicked() {
                            self.fantasy.swap_in = Some(p.id);
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                if ghost(ui, "Queue transfer", lt()) {
                    queue = true;
                }
                if !self.fantasy.swaps.is_empty() && ghost(ui, "Clear", lt()) {
                    clear = true;
                }
            });
            for (i, (o, n)) in self.fantasy.swaps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} → {}", name(*o), name(*n))).font(semi(12.0)).color(fg()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Remove").font(semi(11.0)).color(fg())).fill(BG_SURFACE).corner_radius(CornerRadius::same(BUTTON_RADIUS))).clicked() {
                            drop_at = Some(i);
                        }
                    });
                });
            }
            if !self.fantasy.swaps.is_empty() {
                ui.add_space(4.0);
                let c = if res.delta_xp >= 0.0 { RATING_HIGH } else { RATING_LOW };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{:+.0}", res.delta_xp)).font(fig(26.0)).color(c));
                    ui.label(RichText::new("points gained over three matchdays").font(body(12.0)).color(sub()));
                });
                ui.label(RichText::new(format!("Next {:+.0} · second {:+.0} · third {:+.0} · squad {:.1}M of {:.1}M", res.after[0] - res.before[0], res.after[1] - res.before[1], res.after[2] - res.before[2], res.value, budget)).font(body(12.0)).color(sub()));
                for pr in &res.problems {
                    ui.label(RichText::new(pr).font(body(12.0)).color(RATING_MID));
                }
                if res.problems.is_empty() && cta(ui, "Commit transfers", true) {
                    commit = true;
                }
            }
        });
        if queue {
            if let (Some(o), Some(n)) = (self.fantasy.swap_out, self.fantasy.swap_in) {
                if !self.fantasy.swaps.iter().any(|s| s.0 == o || s.1 == n) {
                    self.fantasy.swaps.push((o, n));
                }
                self.fantasy.swap_out = None;
                self.fantasy.swap_in = None;
            }
        }
        if clear {
            self.fantasy.swaps.clear();
        }
        if let Some(i) = drop_at {
            self.fantasy.swaps.remove(i);
        }
        if commit {
            self.fantasy.keep.squad = res.squad.clone();
            self.fantasy.keep.stars.retain(|s| res.squad.contains(s));
            self.fantasy.swaps.clear();
            self.fantasy_save();
        }
    }

    /// The model scorecard: how last matchdays' pre-kickoff predictions did against the played matches.
    fn fantasy_accuracy(&mut self, ui: &mut Ui) {
        let name = |id: u64| self.fantasy.rated.iter().find(|p| p.id == id).map(|p| p.short.clone()).unwrap_or_else(|| format!("#{id}"));
        card(lt()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 20.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("Model Accuracy").font(bold(13.0)).color(accent()));
            if self.fantasy.cards.is_empty() {
                ui.label(RichText::new("No scored matchday yet. The projections are saved before each kickoff and scored once the matches are in.").font(body(12.0)).color(sub()));
                return;
            }
            let n = self.fantasy.cards.len() as f64;
            let mae = self.fantasy.cards.iter().map(|c| c.mae).sum::<f64>() / n;
            let (hits, picks): (usize, usize) = self.fantasy.cards.iter().fold((0, 0), |a, c| (a.0 + c.star_hits, a.1 + c.star_picks));
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{mae:.1}")).font(fig(26.0)).color(fg()));
                ui.add(egui::Label::new(RichText::new(format!("MAE · Stars {hits}/{picks} · {} matchdays", self.fantasy.cards.len())).font(body(12.0)).color(sub())).truncate());
            });
            for c in self.fantasy.cards.iter().take(3) {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Matchday {}", c.key)).font(semi(12.0)).color(fg()));
                ui.label(RichText::new(format!("MAE {:.1} · r {} · Stars {}/{} · best XI predicted {:.0}, actual {:.0}", c.mae, c.pearson.map(|r| format!("{r:.2}")).unwrap_or_else(|| "—".into()), c.star_hits, c.star_picks, c.xi_predicted, c.xi_actual)).font(body(12.0)).color(sub()));
                let list = |v: &[(u64, f64)]| v.iter().map(|(id, d)| format!("{} {d:.0}", name(*id))).collect::<Vec<_>>().join(", ");
                ui.add(egui::Label::new(RichText::new(format!("Over: {}", list(&c.over))).font(body(12.0)).color(sub())).truncate());
                ui.add(egui::Label::new(RichText::new(format!("Under: {}", list(&c.under))).font(body(12.0)).color(sub())).truncate());
            }
        });
    }
}
