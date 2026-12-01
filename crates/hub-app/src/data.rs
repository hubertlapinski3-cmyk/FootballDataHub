//! League data: the cached catalog and scouting indexes, their refresh, the weekly (Tuesday) update, the bulk
//! download of match packets, and the UI state of the league browser and the league scout. The files come from
//! the nightly ingest (`matchhub ingest`) over plain HTTPS, or from an ingest run on this computer; nothing
//! here talks to WhoScored itself (that is `local_ingest`, on desktop only).

use crate::App;
use chrono::NaiveDate;
use matchhub::catalog::*;
use std::sync::{Arc, Mutex};

/// A refresh is attempted at start when the cached files are older than this.
const STALE_SECS: u64 = 6 * 3600;

pub const MODE_DOWNLOAD: &str = "download";
pub const MODE_MAC: &str = "mac";

/// Matches pill / scout chip index of the Champions League (after the seven leagues).
pub const UCL_PILL: usize = 9;

#[derive(Default, Clone)]
pub struct Task {
    pub running: bool,
    pub kind: String,
    pub done: usize,
    pub total: usize,
    pub label: String,
    pub cancel: bool,
    /// one line when a task ends: what was fetched
    pub summary: Option<String>,
    pub error: Option<String>,
    /// the cached files changed: the app reloads them
    pub reload: bool,
    /// a weekly update finished: the app records the day
    pub weekly_done: bool,
}

pub type SharedTask = Arc<Mutex<Task>>;

pub struct DataState {
    pub root: std::path::PathBuf,
    pub mode: String,
    pub store: CatalogStore,
    pub catalog: Option<Arc<Catalog>>,
    pub index: Option<Arc<ScoutIndex>>,
    pub ucl_index: Option<Arc<ScoutIndex>>,
    pub task: SharedTask,
    pub refresh_started: bool,
    /// Matches filter: 0 Saved, 1 All 7, then the seven leagues in `League::ALL` order, then UCL_PILL
    pub league: usize,
    pub query: String,
    /// Players screen mode: false = Match squad, true = League Scout
    pub scout_on: bool,
    /// Scout filters: league 0 All 7, 1 Top 5, then the seven, then UCL_PILL (the Champions League index);
    /// role 0 All then `ScoutRole::ALL`; minutes index into MINUTES
    pub s_league: usize,
    pub s_role: usize,
    pub s_min: usize,
    pub s_query: String,
    /// sort column of the leaderboard (index into COLUMNS) and direction
    pub s_sort: usize,
    pub s_desc: bool,
    pub s_rows: usize,
    /// Compare: search text for league players
    pub c_query: String,
    /// today, overridable so the weekly rule can be tested and screenshotted
    pub today: Option<NaiveDate>,
    scenes: std::collections::HashMap<(bool, u64), Arc<matchhub::render::svg::Scene>>,
}

pub const MINUTES: [f32; 3] = [270.0, 450.0, 900.0];
/// The Champions League has far fewer matches: lower floors.
pub const MINUTES_UCL: [f32; 3] = [90.0, 180.0, 270.0];
/// Leaderboard columns: header, metric label in the index.
pub const COLUMNS: [(&str, &str); 4] = [("xG/90", "xG"), ("xA/90", "Inferred xA"), ("Prog/90", "Progressive actions"), ("VAEP/90", "VAEP")];

/// Where the store lives: the download cache, or the folder a local ingest writes the data branch layout into.
pub fn store_dir(root: &std::path::Path, mode: &str) -> std::path::PathBuf {
    if mode == MODE_MAC { root.join("ingest").join("data") } else { root.join("catalog") }
}

impl DataState {
    pub fn open(root: &std::path::Path, mode: &str) -> DataState {
        let mode = if mode == MODE_MAC { MODE_MAC } else { MODE_DOWNLOAD };
        let store = CatalogStore::new(&store_dir(root, mode));
        let mut d = DataState { root: root.to_path_buf(), mode: mode.to_string(), store, catalog: None, index: None, ucl_index: None, task: Default::default(), refresh_started: false, league: 0, query: String::new(), scout_on: false, s_league: 0, s_role: 0, s_min: 0, s_query: String::new(), s_sort: 0, s_desc: true, s_rows: 40, c_query: String::new(), today: None, scenes: Default::default() };
        d.reload();
        d
    }
    /// Reads the cached files again (after a refresh, a download or a local ingest).
    pub fn reload(&mut self) {
        self.catalog = self.store.load_catalog().map(Arc::new);
        self.index = self.store.load_scout().map(Arc::new);
        self.ucl_index = self.store.load_scout_ucl().map(Arc::new);
        self.scenes.clear();
        crate::library::set_scout(self.index.clone());
    }
    pub fn switch_mode(&mut self, mode: &str) {
        let (league, scout_on) = (self.league, self.scout_on);
        *self = DataState::open(&self.root.clone(), mode);
        self.league = league;
        self.scout_on = scout_on;
        self.refresh_started = true;
    }
    pub fn today(&self) -> NaiveDate {
        self.today.unwrap_or_else(|| chrono::Local::now().date_naive())
    }
    /// The season card of a player as a drawable scene, built once per player and index.
    pub fn scout_scene(&mut self, ucl: bool, ix: &ScoutIndex, row: &ScoutPlayerRow, accent: &str) -> Arc<matchhub::render::svg::Scene> {
        self.scenes.entry((ucl, row.id)).or_insert_with(|| Arc::new(matchhub::render::scout::scout_scene(row, ix, accent))).clone()
    }
    pub fn league_filter(&self) -> Option<LeagueFilter> {
        match self.league {
            0 => None,
            1 => Some(LeagueFilter::All),
            UCL_PILL => Some(LeagueFilter::One(League::ChampionsLeague)),
            n => League::ALL.get(n - 2).map(|l| LeagueFilter::One(*l)),
        }
    }
    pub fn scout_is_ucl(&self) -> bool {
        self.s_league == UCL_PILL
    }
    pub fn scout_filter(&self) -> LeagueFilter {
        match self.s_league {
            0 => LeagueFilter::All,
            1 => LeagueFilter::Top5,
            UCL_PILL => LeagueFilter::One(League::ChampionsLeague),
            n => League::ALL.get(n - 2).map(|l| LeagueFilter::One(*l)).unwrap_or(LeagueFilter::All),
        }
    }
    pub fn minutes(&self) -> [f32; 3] {
        if self.scout_is_ucl() { MINUTES_UCL } else { MINUTES }
    }
    pub fn scout_role(&self) -> Option<ScoutRole> {
        if self.s_role == 0 { None } else { ScoutRole::ALL.get(self.s_role - 1).copied() }
    }
    /// The index the scout currently shows: the Champions League one, or the seven leagues'.
    pub fn scout_index(&self) -> Option<Arc<ScoutIndex>> {
        if self.scout_is_ucl() { self.ucl_index.clone() } else { self.index.clone() }
    }
    /// Leaderboard rows for the current filters, sorted by the chosen column.
    pub fn leaderboard(&self) -> Vec<ScoutPlayerRow> {
        let Some(ix) = self.scout_index() else { return vec![] };
        let q = self.s_query.trim().to_lowercase();
        let floor = self.minutes()[self.s_min.min(2)];
        let mut v: Vec<ScoutPlayerRow> = ix
            .players
            .iter()
            .filter(|p| self.scout_role().map(|r| p.role == Some(r)).unwrap_or(true) && (self.scout_is_ucl() || self.scout_filter().matches(&p.league)) && p.minutes >= floor)
            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.team.to_lowercase().contains(&q))
            .cloned()
            .collect();
        let label = COLUMNS[self.s_sort.min(COLUMNS.len() - 1)].1;
        v.sort_by(|a, b| {
            let o = a.value(label).partial_cmp(&b.value(label)).unwrap_or(std::cmp::Ordering::Equal);
            (if self.s_desc { o.reverse() } else { o }).then(a.id.cmp(&b.id))
        });
        v
    }
}

/// The first Tuesday after a date (tests and screenshots pick "today" from the data).
pub fn next_tuesday_after(d: NaiveDate) -> NaiveDate {
    weekly::most_recent_tuesday(d) + chrono::Duration::days(7)
}

/// What a weekly update fetched, league matches and Champions League matches counted apart.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WeeklySummary {
    pub league: usize,
    pub ucl: usize,
    pub failed: usize,
    pub cancelled: bool,
}

impl WeeklySummary {
    pub fn line(&self) -> String {
        let mut s = format!("{} league matches · {} Champions League", self.league, self.ucl);
        if self.failed > 0 {
            s += &format!(" · {} failed", self.failed);
        }
        if self.cancelled {
            s += " · stopped";
        }
        s
    }
}

/// The Tuesday update in download mode: refresh the catalog and indexes, then fetch the packets of the
/// matches played since the last update that are not on the device. `fetch` reads a file of the data
/// branch; `progress(done, total, label)` returns false to stop.
pub fn weekly_download(
    store: &CatalogStore,
    refresh: &mut dyn FnMut() -> anyhow::Result<(Catalog, Option<ScoutIndex>)>,
    fetch: &mut dyn FnMut(&str) -> anyhow::Result<Vec<u8>>,
    today: NaiveDate,
    last: Option<NaiveDate>,
    progress: &mut dyn FnMut(usize, usize, &str) -> bool,
) -> anyhow::Result<WeeklySummary> {
    progress(0, 0, "catalog and season files");
    let (cat, _) = refresh()?;
    let have = |m: &CatalogMatch| store.cached_packet(m).is_some();
    let batch = weekly::new_matches(&cat, today, last, &have);
    let all: Vec<&CatalogMatch> = batch.league.iter().chain(batch.ucl.iter()).copied().collect();
    let rep = store.fetch_packets(fetch, &all, progress);
    // what the device now has of the batch (failures and a stop leave the rest out), league and UCL apart
    let now = |v: &Vec<&CatalogMatch>| v.iter().filter(|m| store.cached_packet(m).is_some()).count();
    let s = WeeklySummary { league: now(&batch.league), ucl: now(&batch.ucl), failed: rep.failed.len(), cancelled: rep.cancelled };
    Ok(s)
}

impl App {
    /// Where the published data branch is read from: the same repository and token as the scrape relay.
    pub fn data_remote(&self) -> Option<Remote> {
        let repo = self.prefs.relay_repo.trim();
        if repo.is_empty() || !repo.contains('/') {
            return None;
        }
        Some(Remote { repo: repo.to_string(), branch: "data-catalog".into(), token: Some(self.prefs.relay_token.clone()).filter(|t| !t.trim().is_empty()) })
    }

    pub fn last_weekly(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.prefs.last_weekly.trim(), "%Y-%m-%d").ok()
    }

    /// Whether the Tuesday update should be offered: one per week, from Tuesday on, when the source is usable.
    pub fn weekly_due(&self) -> bool {
        let usable = if self.data.mode == MODE_MAC { crate::local_ingest::status(&self.root).ready } else { self.data_remote().is_some() };
        usable && !self.data.task.lock().unwrap().running && weekly::is_due(self.data.today(), self.last_weekly())
    }

    /// Takes a finished task into the app and starts a refresh when the cache is stale. Called every frame.
    pub fn poll_data(&mut self, ctx: &egui::Context) {
        let (reload, weekly_done) = {
            let mut t = self.data.task.lock().unwrap();
            let r = (t.reload, t.weekly_done);
            t.reload = false;
            t.weekly_done = false;
            r
        };
        if reload {
            self.data.reload();
        }
        if weekly_done {
            self.prefs.last_weekly = self.data.today().format("%Y-%m-%d").to_string();
            self.save_prefs();
        }
        if !self.data.refresh_started {
            self.data.refresh_started = true;
            // the weekly update replaces the silent refresh on the days it is due
            let stale = self.data.store.age_secs().map(|a| a > STALE_SECS).unwrap_or(true);
            if stale && self.data.mode == MODE_DOWNLOAD && !self.weekly_due() {
                self.refresh_data(ctx);
            }
        }
    }

    fn begin_task(&self, kind: &str) -> Option<SharedTask> {
        let mut t = self.data.task.lock().unwrap();
        if t.running {
            return None;
        }
        *t = Task { running: true, kind: kind.into(), ..Default::default() };
        drop(t);
        Some(self.data.task.clone())
    }

    /// Downloads catalog.json and the scout indexes in the background ("Download season files").
    pub fn refresh_data(&mut self, ctx: &egui::Context) {
        let Some(remote) = self.data_remote() else {
            self.data.task.lock().unwrap().error = Some("Set the repository under Settings > Scrape relay to load league data".into());
            return;
        };
        let Some(task) = self.begin_task("season files") else { return };
        let store = self.data.store.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = store.refresh(&remote);
            let mut t = task.lock().unwrap();
            t.running = false;
            match r {
                Ok((c, _)) => {
                    t.reload = true;
                    t.summary = Some(format!("{} matches in the catalog", c.total_matches()));
                }
                Err(e) => t.error = Some(format!("{e:#}")),
            }
            ctx.request_repaint();
        });
    }

    /// Downloads every match packet of the catalog that is not on the device yet (offline use).
    pub fn download_all(&mut self, ctx: &egui::Context) {
        let Some(remote) = self.data_remote() else { return };
        let Some(cat) = self.data.catalog.clone() else {
            self.data.task.lock().unwrap().error = Some("Download the season files first".into());
            return;
        };
        let Some(task) = self.begin_task("all matches") else { return };
        let store = self.data.store.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let all: Vec<&CatalogMatch> = cat.leagues.iter().flat_map(|l| l.matches.iter()).collect();
            let t2 = task.clone();
            let c2 = ctx.clone();
            let rep = store.fetch_packets(&mut |rel| remote.fetch(rel, 60), &all, &mut |done, total, label| {
                let mut t = t2.lock().unwrap();
                t.done = done;
                t.total = total;
                t.label = label.to_string();
                c2.request_repaint();
                !t.cancel
            });
            let mut t = task.lock().unwrap();
            t.running = false;
            t.summary = Some(format!("{} downloaded · {} already here{}{}", rep.downloaded, rep.cached, if rep.failed.is_empty() { String::new() } else { format!(" · {} failed", rep.failed.len()) }, if rep.cancelled { " · stopped" } else { "" }));
            ctx.request_repaint();
        });
    }

    /// The Tuesday update: new weekend matches (and any Champions League matches), by the chosen source.
    pub fn start_weekly(&mut self, ctx: &egui::Context) {
        let Some(task) = self.begin_task("weekly update") else { return };
        let (today, last) = (self.data.today(), self.last_weekly());
        let store = self.data.store.clone();
        let ctx = ctx.clone();
        if self.data.mode == MODE_MAC {
            let root = self.root.clone();
            std::thread::spawn(move || {
                let r = crate::local_ingest::run(&root, &task, &ctx);
                let mut t = task.lock().unwrap();
                t.running = false;
                match r {
                    Ok(summary) => {
                        t.summary = Some(summary.line());
                        t.reload = true;
                        t.weekly_done = !summary.cancelled;
                    }
                    Err(e) => t.error = Some(format!("{e:#}")),
                }
                ctx.request_repaint();
            });
            return;
        }
        let Some(remote) = self.data_remote() else {
            let mut t = task.lock().unwrap();
            t.running = false;
            t.error = Some("Set the repository under Settings > Scrape relay".into());
            return;
        };
        std::thread::spawn(move || {
            let t2 = task.clone();
            let c2 = ctx.clone();
            let r = weekly_download(&store, &mut || store.refresh(&remote), &mut |rel| remote.fetch(rel, 60), today, last, &mut |done, total, label| {
                let mut t = t2.lock().unwrap();
                t.done = done;
                t.total = total;
                t.label = label.to_string();
                c2.request_repaint();
                !t.cancel
            });
            let mut t = task.lock().unwrap();
            t.running = false;
            match r {
                Ok(s) => {
                    t.summary = Some(s.line());
                    t.reload = true;
                    t.weekly_done = !s.cancelled;
                }
                Err(e) => t.error = Some(format!("{e:#}")),
            }
            ctx.request_repaint();
        });
    }
}
