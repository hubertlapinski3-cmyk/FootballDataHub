//! Fantasy: scouting for the 2026/27 Official Bundesliga Fantasy Manager. Filters, the three Star player picks, the Best
//! Buys table, a point-source breakdown of the selected player and the squad drawer with the automatic eleven.

use super::*;
use crate::layout::Class;
use egui::{CornerRadius, Rect, ScrollArea};
use matchhub::fantasy::{self as fx, Evidence, Keep, MatchLine, Next, PlayerSeason, Pos, Predictions, Projections, Scorecard, Strength};
use matchhub::{fantasy_model as fm, fantasy_official as fo};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const SORTS: [&str; 6] = ["Projection", "Price", "Projection / €M", "Official points", "Points / match", "Buy score"];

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
    /// the data folder and catalog the season was read from; a new one is read again
    from: Option<(std::path::PathBuf, Option<Arc<matchhub::catalog::Catalog>>)>,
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
    /// 0 Team, 1 Transfers, 2 Plan, 3 Best buys
    pub tab: usize,
    /// the matchday whose projection the pitch shows: 1 is the next one
    pub md: usize,
    /// a past matchday in place of `md`: the pitch then shows what today's squad scored on it
    pub past: Option<u32>,
    /// transfers are unlimited until the deadline
    pub wildcard: bool,
    /// the player waiting for somebody to change places with
    pub sub: Option<u64>,
    pub market: fantasy_views::Market,
    pub note: Option<String>,
    /// the official price snapshot and team in use, and the files that could not be read
    pub sheet: Option<fo::PriceSheet>,
    pub team_sheet: Option<fo::TeamSheet>,
    pub sheet_loaded: bool,
    /// the files of the import folder the snapshot was looked for in, and when the screen was last opened
    sheet_files: Vec<(std::path::PathBuf, Option<std::time::SystemTime>)>,
    opened: f64,
    pub sheet_errors: Vec<String>,
    pub report: fo::MatchReport,
    pub team: Option<fo::Team>,
    pub cal: [fm::Calibration; 4],
    pub fixture_source: String,
    pub plan: Arc<Mutex<fantasy_plan::PlanSlot>>,
    /// Height of the bar at the bottom edge, so that a toast stands above it.
    pub bar: f32,
    /// work the plan out on the calling thread (the harness and tests)
    pub plan_wait: bool,
    /// the time to take for now (the harness and tests)
    pub clock: Option<chrono::DateTime<chrono::Utc>>,
    pub show_sources: bool,
    /// rows of the Best Buys table on show
    pub shown: usize,
    /// what the projection table was last made from
    table_of: (u32, BTreeMap<u64, u8>, BTreeMap<u64, f32>),
    tables: u32,
}

impl Default for FantasyUi {
    fn default() -> Self {
        FantasyUi { pos: 0, bar: 0.0, club: None, min_minutes: 450.0, sort: 0, desc: true, selected: None, keep: Keep::default(), keep_loaded: false, load: Default::default(), from: None, rated: vec![], stamp: (u32::MAX, String::new(), -1, String::new()), snap_stamp: String::new(), strengths: Default::default(), next: Default::default(), proj: Default::default(), predictions: Default::default(), pred_loaded: false, cards: vec![], tab: 0, md: 1, past: None, wildcard: false, sub: None, market: Default::default(), note: None, sheet: None, team_sheet: None, sheet_loaded: false, sheet_files: vec![], opened: -1.0, sheet_errors: vec![], report: Default::default(), team: None, cal: Default::default(), fixture_source: String::new(), plan: Default::default(), plan_wait: false, clock: None, show_sources: false, shown: 60, table_of: Default::default(), tables: 0 }
    }
}

impl FantasyUi {
    /// Closes the page on top of the tabs; false when there is none.
    pub fn close(&mut self) -> bool {
        if self.selected.take().is_some() {
            return true;
        }
        self.tab == 1 && std::mem::take(&mut self.market.open)
    }
}

/// A missing figure sorts last, whichever way the column runs.
fn sort_value(p: &PlayerSeason, sort: usize) -> Option<f64> {
    match sort {
        0 => p.proj_next,
        1 => p.price_m.map(|v| v as f64),
        2 => p.value_per_m,
        3 => p.official.as_ref().map(|o| o.overall as f64),
        4 => p.official.as_ref().and_then(|o| o.avg).map(|a| a as f64),
        _ => (p.evidence == Evidence::Events).then_some(p.buy_score as f64),
    }
}

/// The three-letter tag of a club for the next-opponent badges: `BVB (H)`.
pub(super) fn tag(n: &Next) -> String {
    if let Some(c) = fo::code(&n.opponent_club) {
        return format!("{c} {}", if n.home { "H" } else { "A" });
    }
    let t: String = n.opponent.split_whitespace().filter(|w| w.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false)).map(|w| w.chars().take(1).collect::<String>()).collect::<String>().to_uppercase();
    let t = if t.chars().count() >= 2 { t.chars().take(3).collect::<String>() } else { n.opponent.chars().take(3).collect::<String>().to_uppercase() };
    format!("{t} {}", if n.home { "H" } else { "A" })
}

pub(super) fn pos_pill(ui: &mut Ui, pos: Pos) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(38.0, 18.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(BUTTON_RADIUS), BG_CONTROL);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, pos.label(), semi(11.0), accent());
}

impl App {
    pub fn fantasy_path(&self) -> std::path::PathBuf {
        crate::data::store_dir(&self.root, &self.data.mode).join("fantasy.json")
    }

    pub(super) fn fantasy_save(&mut self) {
        // the name goes with every new id at once: it finds the player again when the ids change
        let keep = &self.fantasy.keep;
        let held = keep.squad.iter().chain(&keep.shortlist).chain(keep.draft.iter().flatten()).chain(keep.start.keys());
        let new: Vec<(u64, String)> = held.filter(|i| !keep.names.contains_key(i)).filter_map(|i| self.fantasy_player(*i)).map(|p| (p.id, p.name.clone())).collect();
        self.fantasy.keep.names.extend(new);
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
        self.fantasy.from = Some(self.fantasy_from());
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

    fn fantasy_from(&self) -> (std::path::PathBuf, Option<Arc<matchhub::catalog::Catalog>>) {
        (self.data.store.dir.clone(), self.data.catalog.clone())
    }

    /// Reads the stored Bundesliga packets of the season in the background.
    fn fantasy_start(&mut self, ctx: &egui::Context) {
        let now = self.fantasy_from();
        let old = self.fantasy.from.as_ref();
        // one reading at a time: a fetch that runs for hours rewrites the catalog every few matches
        if old.is_some_and(|o| o.0 == now.0 && (self.fantasy.load.lock().unwrap().running || match (&o.1, &now.1) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        })) {
            return;
        }
        if old.is_some_and(|o| o.0 != now.0) {
            // the other data source keeps its own squad and predictions
            (self.fantasy.keep, self.fantasy.predictions) = (Keep::load(&self.fantasy_path()), Predictions::load(&self.fantasy_predictions_path()));
            (self.fantasy.sub, self.fantasy.note) = (None, None);
            self.fantasy.snap_stamp.clear();
        }
        self.fantasy.from = Some(now);
        // a worker still busy with the old data writes into a slot nobody reads any more
        let version = self.fantasy.load.lock().unwrap().version + 1;
        self.fantasy.load = Arc::new(Mutex::new(Loaded { version, ..Default::default() }));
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

    fn fantasy_today(&self) -> String {
        self.fantasy.clock.unwrap_or_else(chrono::Utc::now).format("%Y-%m-%d").to_string()
    }

    /// The next three Bundesliga opponents of every club: the pulled ESPN fixtures, else the schedule fallback.
    fn fantasy_pulled_next(&self) -> BTreeMap<String, Vec<Next>> {
        let mut out: BTreeMap<String, Vec<Next>> = BTreeMap::new();
        let today = fo::fixtures_from(&self.fantasy_today());
        if let Some(f) = &self.data.feeds {
            // a feed pulled weeks ago still lists what has been played since
            for x in f.fixtures.iter().filter(|x| x.league == "bundesliga" && x.kickoff.as_str() >= today.as_str()) {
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

    /// Brings every figure of the screen up to date: season data and snapshot into one rated list, prices and start chances
    /// into the projection table, and the plan (beside the drawing thread) after both. `busy`: a pointer is down (a slider
    /// or a price being dragged); the plan waits for the release.
    fn fantasy_refresh(&mut self, busy: bool, ctx: &egui::Context) {
        if !self.fantasy.pred_loaded {
            self.fantasy.predictions = Predictions::load(&self.fantasy_predictions_path());
            self.fantasy.pred_loaded = true;
        }
        if self.fantasy.opened != self.screen_t0 {
            self.fantasy.opened = self.screen_t0;
            let mut files: Vec<_> = std::fs::read_dir(self.import_dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().to_lowercase().contains("fantasy")).map(|f| (f.path(), f.metadata().and_then(|m| m.modified()).ok())).collect();
            files.sort();
            if files != self.fantasy.sheet_files {
                self.fantasy.sheet_files = files;
                self.fantasy.sheet_loaded = false;
            }
        }
        if !self.fantasy.sheet_loaded {
            (self.fantasy.sheet, self.fantasy.team_sheet, self.fantasy.sheet_errors) = fo::load(&self.import_dir());
            self.fantasy.sheet_loaded = true;
            self.fantasy.wildcard = self.fantasy.team_sheet.as_ref().is_some_and(|t| t.unlimited_transfers) && self.fantasy_matchday(1).is_some();
            self.fantasy.stamp.0 = u32::MAX;
        }
        let (version, reading) = {
            let l = self.fantasy.load.lock().unwrap();
            (l.version, l.running)
        };
        let day = self.fantasy_today();
        let stamp = (version, format!("{}|{day}", self.data.feeds.as_ref().map(|f| f.pulled_at.clone()).unwrap_or_default()), self.fantasy.min_minutes as i32, format!("{:?}", self.fantasy.keep.extra_points));
        // while the matches are still being read the official rows would only flash by as "no match data"
        if stamp != self.fantasy.stamp && !reading {
            let (mut ps, mut st, played) = {
                let l = self.fantasy.load.lock().unwrap();
                (l.players.clone(), l.strengths.clone(), l.played.clone())
            };
            if let Some(sheet) = self.fantasy.sheet.clone() {
                let team = self.fantasy.team_sheet.clone();
                let played = team.as_ref().map(|t| t.matchday.saturating_sub(1)).unwrap_or(34);
                let m = fo::merge(ps, &sheet, team.as_ref(), played);
                // the squad a person had before the official one goes in stays beside it
                let first = team.as_ref().is_some_and(|t| self.fantasy.keep.team_of != t.captured.to_string());
                if first && !self.fantasy.keep.squad.is_empty() {
                    let _ = self.fantasy.keep.save(&self.fantasy_path().with_file_name(format!("fantasy_before_{}.json", sheet.captured)));
                }
                if fo::settle(&mut self.fantasy.keep, &m, team.as_ref()) {
                    self.fantasy_save();
                }
                let _ = std::fs::write(self.fantasy_log_path(), m.report.text(&sheet.label()));
                self.fantasy.report = m.report;
                self.fantasy.team = m.team;
                ps = m.players;
            }
            for p in ps.iter_mut().filter(|p| p.evidence == Evidence::Events) {
                fx::finish(p, &self.fantasy.keep.extra_points);
            }
            self.fantasy.cal = fm::fit(&mut ps, &self.fantasy.keep.extra_points);
            let mut clubs: Vec<(String, String)> = vec![];
            for p in ps.iter().filter(|p| !p.club.is_empty()) {
                if !clubs.iter().any(|c| c.0 == p.club) {
                    clubs.push((p.club.clone(), p.team.clone()));
                }
            }
            clubs.sort();
            // the pulled feed first, then the DFL schedule that ships with the app, then a guess that is marked as one
            let pulled = self.fantasy_pulled_next();
            let mut dfl = fo::scheduled_next(&fo::fixtures_from(&day));
            dfl.retain(|c, _| clubs.iter().any(|k| k.0 == *c));
            self.fantasy.fixture_source = match (pulled.is_empty(), dfl.is_empty()) {
                (false, _) => format!("ESPN, pulled {}", self.data.feeds.as_ref().map(|f| short_date(&f.pulled_at)).unwrap_or_default()),
                (true, false) => "DFL schedule of matchdays 15 to 17, as of 2 Jan 2027".into(),
                _ => "no schedule here, so the order is a guess (~) and does not move a projection".into(),
            };
            let mut next = fx::merge_next(pulled, fx::merge_next(dfl, fx::fallback_next(&played, &clubs)));
            // one spelling per club: the one of the official list
            for n in next.values_mut().flatten() {
                if let Some(c) = clubs.iter().find(|c| c.0 == n.opponent_club) {
                    n.opponent = c.1.clone();
                }
            }
            fx::fill_strengths(&mut st, &ps);
            fx::rate(&mut ps, &st, &next, self.fantasy.min_minutes as f64);
            self.fantasy.rated = ps;
            self.fantasy.next = next;
            self.fantasy.strengths = st;
            self.fantasy.stamp = stamp;
            self.fantasy.tables += 1;
        }
        // prices and the chosen start chances flow into the one projection table
        let of = (self.fantasy.tables, self.fantasy.keep.start.clone(), self.fantasy.keep.prices.clone());
        if of != self.fantasy.table_of {
            let mut start = of.1.clone();
            for p in self.fantasy.rated.iter().filter(|p| p.unavailable()) {
                start.entry(p.id).or_insert(0);
            }
            self.fantasy.proj = fx::project(&self.fantasy.rated, &self.fantasy.strengths, &self.fantasy.next, &start);
            fx::apply_projections(&mut self.fantasy.rated, &self.fantasy.proj);
            for p in &mut self.fantasy.rated {
                p.price_m = p.official.as_ref().map(|o| o.price_m).or_else(|| of.2.get(&p.id).copied());
                p.value_per_m = p.price_m.filter(|m| *m > 0.0).and_then(|m| p.proj_next.map(|e| e / m as f64));
            }
            self.fantasy.table_of = of;
            self.fantasy.tables += 1;
            self.fantasy.table_of.0 = self.fantasy.tables;
        }
        let key = format!("{}|{:?}|{}", self.fantasy.tables, self.fantasy.keep.squad, self.fantasy.keep.budget_m);
        let (running, done) = {
            let s = self.fantasy.plan.lock().unwrap();
            (s.running, s.done.as_ref().map(|p| p.key.clone()))
        };
        if !busy && !running && !reading && done.as_deref() != Some(key.as_str()) && !self.fantasy.rated.is_empty() {
            let input = self.fantasy_plan_input(key);
            fantasy_plan::start(&self.fantasy.plan, input, self.fantasy.plan_wait, ctx);
        }
        // the pre-kickoff snapshot of the coming matchday, whenever a plan is ready
        let plan = self.fantasy.plan.lock().unwrap().done.clone();
        if let Some(plan) = plan.filter(|p| p.key != self.fantasy.snap_stamp) {
            self.fantasy.snap_stamp = plan.key.clone();
            let now = chrono::Utc::now().to_rfc3339();
            if let Some(snap) = fx::snapshot(&self.fantasy.rated, &self.fantasy.proj, plan.sol.as_ref(), &now) {
                if self.fantasy.predictions.record(snap, &now) {
                    let _ = self.fantasy.predictions.save(&self.fantasy_predictions_path());
                }
            }
            let l = self.fantasy.load.lock().unwrap();
            let mut cards: Vec<Scorecard> = self.fantasy.predictions.snapshots.values().filter_map(|s| fx::score_snapshot(s, &l.lines)).collect();
            drop(l);
            cards.sort_by(|a, b| b.key.cmp(&a.key));
            self.fantasy.cards = cards;
        }
    }

    fn fantasy_next_of(&self, club: &str) -> Vec<Next> {
        self.fantasy.next.get(club).cloned().unwrap_or_default()
    }

    pub(super) fn fantasy_pool_player(&self, p: &PlayerSeason) -> fx::PoolPlayer {
        fx::PoolPlayer { id: p.id, pos: p.pos, club: p.club.clone(), price: self.fantasy_price(p) }
    }

    /// Builds the exact best squad within the budget, its eleven and Stars (MD+1).
    pub fn fantasy_auto_build(&mut self) {
        let input = self.fantasy_plan_input(String::new());
        let budget = input.budget;
        match fx::solve_squad(&input.cands, budget) {
            Some(sol) => {
                self.fantasy.note = Some(format!("Optimal squad: {}-{}-{}, {} projected points with the Stars, {:.1}M of {:.1}M", sol.formation.0, sol.formation.1, sol.formation.2, super::fantasy_views::grouped(self.fantasy_points(&sol.xi, &sol.stars, 1)), sol.cost, budget));
                self.fantasy.keep.squad = sol.squad;
                self.fantasy.keep.xi = sol.xi;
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
                self.fantasy.keep.xi = l.eleven.ids.clone();
                self.fantasy.note = Some(format!("Best eleven {}-{}-{}: {} projected points with the Stars", l.eleven.formation.0, l.eleven.formation.1, l.eleven.formation.2, super::fantasy_views::grouped(self.fantasy_points(&l.eleven.ids, &l.stars, 1))));
                self.fantasy_save();
            }
            None => self.fantasy.note = Some("The squad has no legal eleven yet".into()),
        }
    }

    pub(super) fn fantasy_members(&self) -> Vec<fx::Member> {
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
        self.fantasy_refresh(ui.ctx().input(|i| i.pointer.any_down()), &ctx);
        egui::Frame::new().inner_margin(self.page()).show(ui, |ui| {
            if self.fantasy.selected.is_some_and(|i| self.fantasy_player(i).is_none()) {
                self.fantasy.selected = None;
            }
            let wide = self.class != Class::Compact && ui.available_width() >= 1000.0;
            let (over, title) = match self.fantasy.selected.and_then(|i| self.fantasy_player(i)) {
                Some(p) => ("Fantasy".to_string(), p.name.clone()),
                None if self.fantasy.market.open && self.fantasy.tab == 1 && !wide => ("Transfers".into(), "Filter".into()),
                None => ("Build your".into(), "Fantasy".into()),
            };
            let low = Self::fantasy_low(ui);
            let plain = self.fantasy.selected.is_none() && !(self.fantasy.tab == 1 && self.fantasy.market.open && !wide);
            let tabs = |s: &mut App, ui: &mut Ui| {
                if let Some(i) = tab_row(ui, &["Team", "Transfers", "Plan", "Best buys"], s.fantasy.tab) {
                    s.fantasy.tab = i;
                    s.fantasy.sub = None;
                }
            };
            // a turned phone has no height for a title: the tabs take its place
            if low && plain && !self.fantasy.rated.is_empty() {
                let back = ui.horizontal(|ui| {
                    let back = back_button(ui, TEXT_PRIMARY).clicked();
                    tabs(self, ui);
                    back
                });
                if back.inner {
                    self.back();
                }
            } else if top_bar(ui, &over, &title) {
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
                if !running {
                    ui.add_space(12.0);
                    self.fantasy_sources(ui);
                }
                return;
            }
            let page = self.fantasy.selected;
            let filter = self.fantasy.tab == 1 && self.fantasy.market.open && !wide;
            if page.is_none() && !filter && !low {
                ui.add_space(8.0);
                tabs(self, ui);
            }
            let bar = self.fantasy_bar_h(wide, low);
            self.fantasy.bar = bar;
            let h = (ui.available_height() - bar).max(120.0);
            // each page keeps its own place, so the market stands where it was after a look at a player
            ScrollArea::vertical().id_salt(("fantasy", self.fantasy.tab, filter, page)).max_height(h).auto_shrink([true, bar == 0.0]).show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(8.0);
                match (page, self.fantasy.tab) {
                    (Some(id), _) => self.fantasy_player_page(ui, id, wide),
                    (_, 0) => self.fantasy_team_tab(ui, wide),
                    (_, 1) => self.fantasy_transfers_tab(ui, wide),
                    (_, 2) => self.fantasy_plan_tab(ui, wide),
                    _ => {
                        self.fantasy_origin(ui);
                        self.fantasy_filters(ui);
                        let base = if matches == 0 { "No Bundesliga matches on this device: projections rest on the official averages".into() } else { format!("Projections use {} on this device", many(matches, "Bundesliga match")) };
                        ui.label(RichText::new(format!("{base} · a Star scores 1.5x")).font(body(12.0)).color(sub()));
                        self.fantasy_stars(ui);
                        ui.add_space(12.0);
                        let w = ui.available_width();
                        self.fantasy_table(ui, w, !wide);
                    }
                }
                ui.add_space(24.0);
            });
            if bar > 0.0 {
                self.fantasy_bar(ui, wide, low);
            }
        });
    }

    fn fantasy_filters(&mut self, ui: &mut Ui) {
        let clubs: Vec<(String, String)> = {
            let mut m: BTreeMap<String, String> = BTreeMap::new();
            for p in &self.fantasy.rated {
                if !p.club.is_empty() {
                    m.entry(p.club.clone()).or_insert_with(|| p.team.clone());
                }
            }
            let mut v: Vec<(String, String)> = m.into_iter().collect();
            v.sort_by(|a, b| a.1.cmp(&b.1));
            v
        };
        // one row needs about 900: below that egui would widen the screen instead of wrapping it
        let compact = ui.available_width() < 900.0;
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
            egui::ComboBox::from_id_salt("fantasy_sort").truncate().selected_text(SORTS[s.fantasy.sort.min(5)]).width(w).show_ui(ui, |ui| {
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
            sideways(ui, "fantasy_pos").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| chips(self, ui));
            });
            let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(90.0);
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
        let tk = text_scale_pct() as f32 / 100.0;
        for chunk in picks.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for p in chunk {
                    let lead = rank == 0;
                    let next = self.fantasy_next_of(&p.club);
                    let (r, card_resp) = ui.allocate_exact_size(Vec2::new(cw, 132.0 * tk), Sense::click());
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
                    let pts = q.layout_no_wrap(format!("{:.0}", p.star_pts().unwrap_or(0.0)), fig(38.0 / tk), ink);
                    let unit = q.layout_no_wrap("projected, 1.5x".into(), body(11.5), quiet);
                    let right = r.right() - 20.0;
                    let pw = pts.size().x.max(unit.size().x);
                    q.galley(egui::pos2(right - unit.size().x, r.top() + 64.0 * tk), unit, quiet);
                    q.galley(egui::pos2(right - pts.size().x, r.top() + 18.0 * tk), pts, ink);
                    let x = r.left() + 100.0;
                    let nw = right - pw - 12.0 - x;
                    let pick = format!("{} {} · {}", if cw < 340.0 * tk { "Pick" } else { "Star pick" }, rank + 1, p.pos.label());
                    q.galley(egui::pos2(x, r.top() + 20.0 * tk), one_line(ui, &pick, semi(12.0), quiet, nw), quiet);
                    let whole = q.layout_no_wrap(p.name.clone(), head(20.0), ink).size().x <= nw;
                    q.galley(egui::pos2(x, r.top() + 36.0 * tk), one_line(ui, if whole { &p.name } else { &p.short }, head(20.0), ink, nw), ink);
                    q.galley(egui::pos2(x, r.top() + 66.0 * tk), one_line(ui, &p.team, body(12.5), quiet, nw), quiet);
                    let mut nx = r.left() + 20.0;
                    for n in next.iter().take(3) {
                        let g = one_line(ui, &format!("{}{}", if n.estimated { "~" } else { "" }, tag(n)), semi(11.0), ink, 130.0);
                        let pill = Rect::from_min_size(egui::pos2(nx, r.bottom() - 12.0 - 22.0 * tk), Vec2::new(g.size().x + 16.0, 22.0 * tk));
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
        let mut v: Vec<PlayerSeason> = f.rated.iter().filter(|p| p.evidence != Evidence::Nothing && p.plays(f.min_minutes as f64) && (f.pos == 0 || p.pos == Pos::ALL[f.pos - 1]) && f.club.as_ref().map(|c| &p.club == c).unwrap_or(true)).cloned().collect();
        v.sort_by(|a, b| {
            let (x, y) = (sort_value(a, f.sort), sort_value(b, f.sort));
            let o = x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal);
            y.is_some().cmp(&x.is_some()).then(if f.desc { o.reverse() } else { o }).then(a.id.cmp(&b.id))
        });
        v
    }

    fn fantasy_table(&mut self, ui: &mut Ui, width: f32, compact: bool) {
        let rows = self.fantasy_visible();
        let stale = self.fantasy_stale();
        ui.label(RichText::new("Best Buys").font(bold(15.0)).color(fg()));
        ui.label(RichText::new(format!("{}. Price, Pts and Avg are official{}; Proj is our model for the next matchday, Value is Proj per million, Buy ranks season, form and the next three opponents. ~ is a guessed fixture, * a projection from the official average only.", many(rows.len(), "player"), if stale { " and out of date" } else { "" })).font(body(12.0)).color(sub()));
        ui.add_space(6.0);
        // the player column stands still, the figures scroll sideways
        #[derive(Clone, Copy, PartialEq)]
        enum Col {
            Proj,
            Price,
            Value,
            Pts,
            Avg,
            Next,
            Buy,
            Start,
            List,
        }
        let list_w = if compact { 52.0 } else { 96.0 };
        let mut cols: [(Col, &str, f32, Option<usize>); 9] = [(Col::Proj, "Proj", 56.0, Some(0)), (Col::Price, "€M", 72.0, Some(1)), (Col::Value, "Value", 58.0, Some(2)), (Col::Pts, "Pts", 62.0, Some(3)), (Col::Avg, "Avg", 54.0, Some(4)), (Col::Next, "Next 3", 150.0, None), (Col::Buy, "Buy", 54.0, Some(5)), (Col::Start, "Start", 72.0, None), (Col::List, "", list_w, None)];
        cols.iter_mut().for_each(|c| c.2 *= text_scale_pct() as f32 / 100.0);
        let total: f32 = cols.iter().map(|c| c.2).sum();
        let left_w = if compact { (width * 0.44).clamp(140.0, 190.0) } else { (width - total).clamp(220.0, 520.0) };
        if left_w + total > width + 0.5 {
            ui.label(RichText::new("Swipe the figures sideways for more").font(body(11.0)).color(TEXT_MUTED));
        }
        // a finger needs taller buttons than a pointer, and the padding of a pill would push them out of the cell
        let tk = text_scale_pct() as f32 / 100.0;
        let (row, btn) = if compact { (52.0 * tk, 40.0 * tk) } else { (46.0 * tk, 28.0 * tk) };
        let head_h = 34.0 * tk;
        let shown = rows.len().min(self.fantasy.shown);
        let mut sort_to: Option<usize> = None;
        let mut open: Option<u64> = None;
        let mut toggle: Option<u64> = None;
        let mut start_to: Option<(u64, u8)> = None;
        let mut price: Option<(u64, f32)> = None;
        let top_left = ui.cursor().min;
        let total_h = head_h + shown as f32 * row;
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(top_left, Vec2::new(left_w, total_h))));
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(top_left.x + left_w, top_left.y), Vec2::new((width - left_w).max(60.0), total_h))));
        let ground = |s: &App, ui: &Ui, r: Rect, i: usize, id: u64, hovered: bool| {
            zebra(ui, r, i);
            if s.fantasy.selected == Some(id) {
                ui.painter().rect_filled(r, 0.0, selected());
            } else if hovered {
                ui.painter().rect_filled(r, 0.0, BG_HOVER);
            }
        };
        {
            let ui = &mut lui;
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (hr, _) = ui.allocate_exact_size(Vec2::new(left_w, head_h), Sense::hover());
            ui.painter().text(egui::pos2(hr.left() + 8.0, hr.center().y), egui::Align2::LEFT_CENTER, "Player", semi(12.0), TEXT_SECONDARY);
            ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            for (i, p) in rows.iter().take(shown).enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(left_w, row), Sense::click());
                ground(self, ui, r, i, p.id, resp.hovered());
                if self.fantasy.selected == Some(p.id) {
                    ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(2.0, r.height())), 0.0, accent());
                }
                if resp.clicked() {
                    open = Some(p.id);
                }
                let pt = ui.painter().clone();
                let (disc, text_x) = if compact { (24.0, 38.0) } else { (36.0, 54.0) };
                let c = egui::pos2(r.left() + 8.0 + disc / 2.0, r.center().y);
                match self.face_tex(p.id, &p.name).filter(|_| !compact) {
                    Some(f) => super::avatar_disc(&pt, c, disc / 2.0, &p.name, Some(&f), Stroke::NONE, TEXT_SECONDARY),
                    None => {
                        let size = disc.min(28.0);
                        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(c, Vec2::splat(size))));
                        self.club_crest_in(&mut cui, &p.team, matchhub::crests::country_of_slug("bundesliga"), size);
                    }
                }
                let x = r.left() + text_x;
                let g = one_line(ui, if compact { &p.short } else { &p.name }, semi(13.5), TEXT_PRIMARY, left_w - text_x - 6.0);
                pt.galley(egui::pos2(x, r.center().y - 17.0 * tk), g, TEXT_PRIMARY);
                let pos = pt.text(egui::pos2(x, r.center().y + 10.0 * tk), egui::Align2::LEFT_CENTER, p.pos.label(), semi(11.0), TEXT_SECONDARY);
                let mut tag_x = pos.right() + 6.0;
                if p.unavailable() {
                    tag_x += fantasy_plan::out_tag(&pt, egui::pos2(tag_x, r.center().y + 10.0 * tk)) + 4.0;
                }
                if p.club.is_empty() {
                    fantasy_plan::small_tag(&pt, egui::pos2(tag_x, r.center().y + 10.0 * tk), "CLUB ?", RATING_MID);
                }
                pt.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            }
        }
        sideways(&rui, "fantasy_x").content_margin(egui::Margin::ZERO).auto_shrink([false, true]).show(&mut rui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (hr, _) = ui.allocate_exact_size(Vec2::new(total, head_h), Sense::hover());
            let mut x = hr.left();
            for (col, name, cw, key) in &cols {
                let cell = Rect::from_min_size(egui::pos2(x, hr.top()), Vec2::new(*cw, head_h));
                let on = key.is_some_and(|k| k == self.fantasy.sort);
                let arrow = if on { if self.fantasy.desc { crate::icon::CARET_DOWN } else { crate::icon::CARET_UP } } else { "" };
                let (pos, al) = if matches!(col, Col::Next | Col::Start) { (egui::pos2(cell.left() + 8.0, cell.center().y), egui::Align2::LEFT_CENTER) } else { (egui::pos2(cell.right() - 8.0, cell.center().y), egui::Align2::RIGHT_CENTER) };
                ui.painter().text(pos, al, format!("{name}{arrow}"), semi(12.0), if on { TEXT_PRIMARY } else { TEXT_SECONDARY });
                if let Some(k) = key {
                    if ui.interact(cell, ui.scope_id().with(("fsort", *k)), Sense::click()).clicked() {
                        sort_to = Some(*k);
                    }
                }
                x += cw;
            }
            ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, BORDER_SUBTLE));
            for (i, p) in rows.iter().take(shown).enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(total, row), Sense::click());
                ground(self, ui, r, i, p.id, resp.hovered());
                if resp.clicked() {
                    open = Some(p.id);
                }
                let pt = ui.painter().clone();
                let mid = r.center().y;
                let old = if stale { RATING_MID } else { TEXT_PRIMARY };
                let o = p.official.as_ref();
                let mut x = r.left();
                for (col, _, cw, _) in &cols {
                    let (left, right) = (x, x + cw - 8.0);
                    let num = |t: Option<String>, c: Color32| pt.text(egui::pos2(right, mid), egui::Align2::RIGHT_CENTER, t.as_deref().unwrap_or("-"), fig(15.0), if t.is_some() { c } else { TEXT_MUTED });
                    let button = |ui: &mut Ui, text: RichText, fill: Color32, stroke: Stroke| {
                        let cell = Rect::from_min_size(egui::pos2(left + 4.0, mid - btn / 2.0), Vec2::new(cw - 8.0, btn));
                        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(cell).id_salt(("fcell", p.id, *col as u8)));
                        c.spacing_mut().interact_size = Vec2::new(10.0, btn);
                        c.spacing_mut().button_padding = Vec2::ZERO;
                        c.add_sized(cell.size(), egui::Button::new(text).wrap_mode(egui::TextWrapMode::Extend).fill(fill).stroke(stroke).corner_radius(CornerRadius::same(BUTTON_RADIUS)))
                    };
                    match col {
                        Col::Proj => {
                            let star = if p.model.as_ref().is_some_and(|m| m.fallback) { "*" } else { "" };
                            num(p.proj_next.map(|v| format!("{v:.0}{star}")), TEXT_PRIMARY);
                        }
                        Col::Price if o.is_some() || self.fantasy.sheet.is_some() => {
                            num(p.price_m.map(|v| format!("{v:.2}")), old);
                        }
                        // without a snapshot a price is what the person types in
                        Col::Price => {
                            let cell = Rect::from_min_size(egui::pos2(left + 4.0, mid - 14.0), Vec2::new(cw - 8.0, 28.0));
                            let mut v = p.price_m.unwrap_or(0.0);
                            let before = v;
                            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(cell).id_salt(("fprice", p.id)));
                            c.spacing_mut().interact_size = Vec2::new(10.0, 28.0);
                            c.spacing_mut().button_padding.y = 0.0;
                            c.add_sized(cell.size(), egui::DragValue::new(&mut v).speed(0.1).range(0.0..=50.0).fixed_decimals(1).custom_formatter(|n, _| if n == 0.0 { "set".into() } else { format!("{n:.1}") }));
                            if (v - before).abs() > 1e-6 {
                                price = Some((p.id, v));
                            }
                        }
                        Col::Value => {
                            num(p.value_per_m.map(|v| format!("{v:.1}")), TEXT_PRIMARY);
                        }
                        Col::Pts => {
                            num(o.map(|o| fantasy_views::grouped(o.overall)), old);
                        }
                        Col::Avg => {
                            num(o.and_then(|o| o.avg).map(|a| a.to_string()), old);
                        }
                        Col::Next => {
                            let mut nx = left + 8.0;
                            for n in self.fantasy.next.get(&p.club).into_iter().flatten().take(3) {
                                let g = pt.layout_no_wrap(format!("{}{}", if n.estimated { "~" } else { "" }, tag(n)), semi(11.0), TEXT_SECONDARY);
                                let w = g.size().x + 8.0;
                                let br = Rect::from_min_size(egui::pos2(nx, mid - 9.0 * tk), Vec2::new(w, 18.0 * tk));
                                pt.rect_filled(br, CornerRadius::same(9), BG_CONTROL);
                                pt.galley(egui::pos2(br.left() + 4.0, mid - g.size().y / 2.0), g, TEXT_SECONDARY);
                                nx += w + 3.0;
                            }
                        }
                        Col::Buy if p.evidence == Evidence::Events => {
                            let br = Rect::from_min_size(egui::pos2(right - 36.0 * tk, mid - 10.0 * tk), Vec2::new(36.0 * tk, 20.0 * tk));
                            let c = rating_col(p.buy_score as f64);
                            pt.rect_filled(br, CornerRadius::same(BUTTON_RADIUS), alpha(c, 38));
                            pt.text(br.center(), egui::Align2::CENTER_CENTER, p.buy_score.to_string(), bold(12.0), c);
                        }
                        Col::Buy => {
                            num(None, TEXT_MUTED);
                        }
                        // a click goes 100, 75, 25, 0 and round
                        Col::Start => {
                            let sp = self.fantasy.keep.start.get(&p.id).copied().unwrap_or(if p.unavailable() { 0 } else { 100 });
                            let sc = if sp >= 100 { RATING_HIGH } else if sp >= 75 { RATING_MID } else { RATING_LOW };
                            let label = fx::START_CHOICES.iter().find(|x| x.0 == sp).map(|x| x.1).unwrap_or("");
                            if button(ui, RichText::new(format!("{sp}%")).font(semi(11.5)).color(sc), alpha(sc, 38), Stroke::NONE).on_hover_text(format!("Start chance: {label}. Click to change.")).clicked() {
                                start_to = Some((p.id, fx::next_start(sp)));
                            }
                        }
                        Col::List => {
                            let on = self.fantasy.keep.shortlist.contains(&p.id);
                            let label = if compact { if on { "-" } else { "+" } } else if on { "Listed" } else { "+ Shortlist" };
                            if button(ui, RichText::new(label).font(semi(11.5)).color(if on { accent() } else { TEXT_SECONDARY }), if on { selected() } else { Color32::TRANSPARENT }, Stroke::new(1.0, if on { accent() } else { BORDER_SUBTLE })).clicked() {
                                toggle = Some(p.id);
                            }
                        }
                    }
                    x += cw;
                }
            }
        });
        ui.allocate_rect(Rect::from_min_size(top_left, Vec2::new(width, total_h)), Sense::hover());
        if rows.len() > shown {
            ui.add_space(8.0);
            if ghost(ui, &format!("Show more, {} left", rows.len() - shown), lt()) {
                self.fantasy.shown += 60;
            }
        }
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
            self.fantasy_set_start(id, v);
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

    /// Keeps a start chance. The usual one (fit, or out for a player the official app marks as unavailable) needs no entry.
    pub(super) fn fantasy_set_start(&mut self, id: u64, pct: u8) {
        let usual = if self.fantasy_player(id).is_some_and(|p| p.unavailable()) { 0 } else { 100 };
        self.fantasy.note = None;
        if pct == usual {
            self.fantasy.keep.start.remove(&id);
        } else {
            self.fantasy.keep.start.insert(id, pct);
        }
        self.fantasy_save();
    }

}

// ------------------------------------------------------------------ planner and accuracy

impl App {
    /// The transfer plan, the next three matchdays of the squad, where the numbers come from and how good they were.
    fn fantasy_plan_tab(&mut self, ui: &mut Ui, wide: bool) {
        let w = ui.available_width();
        if wide {
            let side = 440.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for (k, cw) in [w - side - 20.0, side].into_iter().enumerate() {
                    ui.allocate_ui_with_layout(Vec2::new(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(cw);
                        pane_spacing(ui);
                        if k == 0 {
                            self.fantasy_matrix(ui, cw);
                            ui.add_space(12.0);
                            self.fantasy_plan(ui);
                        } else {
                            self.fantasy_sources(ui);
                            ui.add_space(12.0);
                            self.fantasy_accuracy(ui);
                        }
                    });
                }
            });
        } else {
            self.fantasy_plan(ui);
            ui.add_space(12.0);
            self.fantasy_matrix(ui, w);
            ui.add_space(12.0);
            self.fantasy_sources(ui);
            ui.add_space(12.0);
            self.fantasy_accuracy(ui);
        }
    }

    fn fantasy_matrix(&mut self, ui: &mut Ui, width: f32) {
        let squad: Vec<PlayerSeason> = self.fantasy.keep.squad.iter().filter_map(|id| self.fantasy.rated.iter().find(|p| p.id == *id).cloned()).collect();
        ui.label(RichText::new("The next three matchdays").font(bold(15.0)).color(fg()));
        ui.label(RichText::new("Our projection for your squad: chance to start, usual points per match and the opponent. ~ marks a guessed fixture, - no projection.").font(body(12.0)).color(sub()));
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
        let tk = text_scale_pct() as f32 / 100.0;
        let compact = width < 560.0 * tk;
        let (num, sum_w) = if compact { (((width - 90.0 * tk - 50.0 * tk.min(1.2)) / 3.0).clamp(46.0, 62.0) * tk.min(1.1), 50.0 * tk.min(1.2)) } else { (112.0 * tk, 74.0 * tk) };
        let cols = if compact {
            [("Player", (width - 3.0 * num - sum_w).max(90.0)), ("Next", num), ("2nd", num), ("3rd", num), ("Sum", sum_w)]
        } else {
            [("Player", (width - 3.0 * num - sum_w).max(160.0)), ("Next", num), ("Second", num), ("Third", num), ("Sum", sum_w)]
        };
        let total: f32 = cols.iter().map(|c| c.1).sum();
        sideways(ui, "fantasy_plan_x").auto_shrink([false, true]).show(ui, |ui| {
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
                let (r, _) = ui.allocate_exact_size(Vec2::new(total, if compact { 48.0 } else { 42.0 } * tk), Sense::hover());
                zebra(ui, r, i);
                let pt = ui.painter().clone();
                if compact {
                    pt.text(egui::pos2(r.left() + 8.0, r.center().y - 8.0 * tk), egui::Align2::LEFT_CENTER, p.pos.label(), semi(10.0), accent());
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
                            let code = if pr.opponent_club.is_empty() { "?".into() } else { format!("{}{code}", if pr.estimated { "~" } else { "" }) };
                            if compact {
                                let g = one_line(ui, &code, body(10.0), TEXT_SECONDARY, cw - 10.0);
                                pt.galley(egui::pos2(x + cw - 6.0 - g.size().x, r.center().y - 9.0 * tk - g.size().y / 2.0), g, TEXT_SECONDARY);
                                pt.text(egui::pos2(x + cw - 6.0, r.center().y + 8.0 * tk), egui::Align2::RIGHT_CENTER, format!("{:.0}", pr.expected_pts), fig(13.0), TEXT_PRIMARY);
                            } else {
                                let mut cr = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 6.0, r.center().y - 8.0), Vec2::splat(16.0))));
                                if !pr.opponent_club.is_empty() {
                                    self.club_crest_in(&mut cr, &pr.opponent, matchhub::crests::country_of_slug("bundesliga"), 16.0);
                                }
                                pt.text(egui::pos2(x + 26.0, r.center().y), egui::Align2::LEFT_CENTER, code, body(11.0), TEXT_SECONDARY);
                                pt.text(egui::pos2(x + cw - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, format!("{:.0}", pr.expected_pts), fig(15.0), TEXT_PRIMARY);
                            }
                        }
                        None => {
                            pt.text(egui::pos2(x + cw - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, "-", body(13.0), TEXT_SECONDARY);
                        }
                    }
                    x += cw;
                }
                pt.text(egui::pos2(x + cols[4].1 - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, if p.model.is_some() { format!("{sum:.0}") } else { "-".into() }, fig(15.0), accent());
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
                ui.painter().text(egui::pos2(x - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, fantasy_views::grouped(val.round() as i32), fig(if compact { 13.0 } else { 15.0 }), TEXT_PRIMARY);
            }
            ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, fantasy_views::grouped(v.iter().sum::<f64>().round() as i32), fig(if compact { 13.0 } else { 15.0 }), accent());
        });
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
                ui.label(RichText::new("points off on average").font(body(12.0)).color(sub()));
            });
            ui.label(RichText::new(format!("Stars right {hits}/{picks} · {}", many(self.fantasy.cards.len(), "matchday"))).font(body(12.0)).color(sub()));
            for c in self.fantasy.cards.iter().take(3) {
                ui.add_space(4.0);
                ui.label(RichText::new(c.key.split_once("-W").map_or_else(|| c.key.clone(), |(y, w)| format!("Week {w}, {y}"))).font(semi(12.0)).color(fg()));
                ui.label(RichText::new(format!("{:.1} off on average · correlation {} · Stars {}/{} · best XI predicted {}, actual {}", c.mae, c.pearson.map(|r| format!("{r:.2}")).unwrap_or_else(|| "-".into()), c.star_hits, c.star_picks, super::fantasy_views::grouped(c.xi_predicted.round() as i32), super::fantasy_views::grouped(c.xi_actual.round() as i32))).font(body(12.0)).color(sub()));
                let list = |v: &[(u64, f64)]| v.iter().map(|(id, d)| format!("{} {d:.0}", name(*id))).collect::<Vec<_>>().join(", ");
                ui.label(RichText::new(format!("Over: {}", list(&c.over))).font(body(12.0)).color(sub()));
                ui.label(RichText::new(format!("Under: {}", list(&c.under))).font(body(12.0)).color(sub()));
            }
        });
    }
}
