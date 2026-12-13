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

/// Matches pill / scout chip index of the first UEFA competition (Champions League); Europa League and
/// Conference League follow. Index n >= 2 is `League::COMPETITIONS[n - 2]` on both strips.
pub const FIRST_EUROPEAN_PILL: usize = 9;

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
    /// scouting index of each UEFA competition, kept apart from the league one
    pub euro_index: std::collections::BTreeMap<League, Arc<ScoutIndex>>,
    /// team rows of the season: league tables, team seasons, season comparison (`team_matches.json`)
    pub team_rows: Option<Arc<matchhub::catalog::TeamMatches>>,
    /// ESPN fixtures and standings notes, FPL difficulty and availability: the last pull (`feeds.json`)
    pub feeds: Option<Arc<matchhub::feeds::Feeds>>,
    /// League table: competition (index into `League::COMPETITIONS`), sort column (`tables::COLUMNS`, `usize::MAX` = league order) and direction
    pub t_league: usize,
    /// season shown by League tables, Team season and Compare > Season; empty = the current season
    pub t_season: String,
    pub t_sort: usize,
    pub t_desc: bool,
    pub task: SharedTask,
    pub refresh_started: bool,
    /// Matches filter: 0 Saved, 1 All 7, then `League::COMPETITIONS` (seven leagues, then the UEFA competitions)
    pub league: usize,
    pub query: String,
    /// Players screen mode: false = Match squad, true = League Scout
    pub scout_on: bool,
    /// Scout filters: league 0 All 7, 1 Top 5, then `League::COMPETITIONS` (a UEFA competition shows its own index);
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
    /// mtime of catalog.json when it was last read: the nightly run rewrites it under the app
    catalog_stamp: Option<std::time::SystemTime>,
    scenes: std::collections::HashMap<(Option<League>, u64), Arc<matchhub::render::svg::Scene>>,
    team_scenes: std::collections::HashMap<(String, String, String, String), Arc<matchhub::render::svg::Scene>>,
}

pub const MINUTES: [f32; 3] = [270.0, 450.0, 900.0];
/// A UEFA competition has far fewer matches: lower floors.
pub const MINUTES_EURO: [f32; 3] = [90.0, 180.0, 270.0];
/// Leaderboard columns: header, metric label in the index.
pub const COLUMNS: [(&str, &str); 4] = [("xG/90", "xG"), ("xA/90", "Inferred xA"), ("Prog/90", "Progressive actions"), ("VAEP/90", "VAEP")];
/// A computer window has room for more: the first four are the phone's columns.
pub const COLUMNS_WIDE: [(&str, &str); 8] = [("xG/90", "xG"), ("xA/90", "Inferred xA"), ("Prog/90", "Progressive actions"), ("VAEP/90", "VAEP"), ("Shots/90", "Shots"), ("Take-ons/90", "Take-ons won"), ("Recov./90", "Recoveries"), ("Aerials/90", "Aerials won")];

/// Where the store lives: the download cache, or the folder a local ingest writes the data branch layout into.
pub fn store_dir(root: &std::path::Path, mode: &str) -> std::path::PathBuf {
    if mode == MODE_MAC { root.join("ingest").join("data") } else { root.join("catalog") }
}

impl DataState {
    pub fn open(root: &std::path::Path, mode: &str) -> DataState {
        let mode = if mode == MODE_MAC { MODE_MAC } else { MODE_DOWNLOAD };
        let store = CatalogStore::new(&store_dir(root, mode));
        let mut d = DataState { root: root.to_path_buf(), mode: mode.to_string(), store, catalog: None, index: None, euro_index: Default::default(), team_rows: None, feeds: None, t_league: 0, t_season: String::new(), t_sort: usize::MAX, t_desc: true, task: Default::default(), refresh_started: false, league: 0, query: String::new(), scout_on: false, s_league: 0, s_role: 0, s_min: 0, s_query: String::new(), s_sort: 0, s_desc: true, s_rows: 40, c_query: String::new(), today: None, catalog_stamp: None, scenes: Default::default(), team_scenes: Default::default() };
        d.reload();
        d.catalog_stamp = d.catalog_mtime();
        d
    }

    fn catalog_mtime(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.store.dir.join("catalog.json")).and_then(|m| m.modified()).ok()
    }

    /// True when the files on disk changed since they were last read: the nightly launchd run writes
    /// catalog.json and the scouting indexes without the app knowing. Cheap (one stat), so it can be
    /// polled every couple of seconds.
    pub fn poll_catalog(&mut self) -> bool {
        let now = self.catalog_mtime();
        if now.is_none() || now == self.catalog_stamp {
            return false;
        }
        self.catalog_stamp = now;
        self.reload();
        true
    }

    /// Reads the cached files again (after a refresh, a download or a local ingest).
    pub fn reload(&mut self) {
        self.catalog = self.store.load_catalog().map(Arc::new);
        self.index = self.store.load_scout().map(Arc::new);
        self.euro_index = League::EUROPEAN.iter().filter_map(|l| self.store.load_scout_competition(*l).map(|ix| (*l, Arc::new(ix)))).collect();
        self.team_rows = self.store.load_team_matches_all().map(Arc::new);
        self.feeds = self.store.load_feeds().map(Arc::new);
        self.scenes.clear();
        self.team_scenes.clear();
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
    pub fn scout_scene(&mut self, comp: Option<League>, ix: &ScoutIndex, row: &ScoutPlayerRow, accent: &str) -> Arc<matchhub::render::svg::Scene> {
        self.scenes.entry((comp, row.id)).or_insert_with(|| Arc::new(matchhub::render::scout::scout_scene(row, ix, accent))).clone()
    }
    /// The aggregate boards of a club's season (xG for and against, average positions), built once per club and colour.
    /// The season shown by the table screens: the chosen one, else the current season of the team rows.
    pub fn season(&self) -> String {
        if !self.t_season.is_empty() {
            return self.t_season.clone();
        }
        self.team_rows.as_ref().map(|t| t.season.clone()).unwrap_or_default()
    }
    pub fn team_boards(&mut self, season: &str, league: &str, team: &str, colour: &str) -> Option<Arc<matchhub::render::svg::Scene>> {
        let rows = self.team_rows.clone()?;
        let key = (season.to_string(), league.to_string(), team.to_string(), colour.to_string());
        if let Some(sc) = self.team_scenes.get(&key) {
            return Some(sc.clone());
        }
        let log = matchhub::tables::match_log(&rows.rows, season, league, team);
        if log.is_empty() {
            return None;
        }
        let ix = self.index.clone();
        // squad positions exist for the season of the scouting index only
        let players: Vec<&ScoutPlayerRow> = if season == rows.season { ix.as_ref().map(|i| i.players.iter().filter(|p| p.team == team).collect()).unwrap_or_default() } else { vec![] };
        let sc = Arc::new(matchhub::render::team::team_boards(team, &log, &players, colour));
        self.team_scenes.insert(key, sc.clone());
        Some(sc)
    }
    pub fn league_filter(&self) -> Option<LeagueFilter> {
        match self.league {
            0 => None,
            1 => Some(LeagueFilter::All),
            n => League::COMPETITIONS.get(n - 2).map(|l| LeagueFilter::One(*l)),
        }
    }
    /// The UEFA competition the scout currently shows, if any.
    pub fn scout_competition(&self) -> Option<League> {
        if self.s_league < 2 { None } else { League::COMPETITIONS.get(self.s_league - 2).copied().filter(|l| !l.domestic()) }
    }
    pub fn scout_filter(&self) -> LeagueFilter {
        match self.s_league {
            0 => LeagueFilter::All,
            1 => LeagueFilter::Top5,
            n => League::COMPETITIONS.get(n - 2).map(|l| LeagueFilter::One(*l)).unwrap_or(LeagueFilter::All),
        }
    }
    pub fn minutes(&self) -> [f32; 3] {
        if self.scout_competition().is_some() { MINUTES_EURO } else { MINUTES }
    }
    pub fn scout_role(&self) -> Option<ScoutRole> {
        if self.s_role == 0 { None } else { ScoutRole::ALL.get(self.s_role - 1).copied() }
    }
    /// The index the scout currently shows: a UEFA competition's own, or the seven leagues'.
    pub fn scout_index(&self) -> Option<Arc<ScoutIndex>> {
        match self.scout_competition() {
            Some(l) => self.euro_index.get(&l).cloned(),
            None => self.index.clone(),
        }
    }
    /// Leaderboard rows for the current filters, sorted by the chosen column.
    pub fn leaderboard(&self) -> Vec<ScoutPlayerRow> {
        let Some(ix) = self.scout_index() else { return vec![] };
        let q = self.s_query.trim().to_lowercase();
        let floor = self.minutes()[self.s_min.min(2)];
        let mut v: Vec<ScoutPlayerRow> = ix
            .players
            .iter()
            .filter(|p| self.scout_role().map(|r| p.role == Some(r)).unwrap_or(true) && (self.scout_competition().is_some() || self.scout_filter().matches(&p.league)) && p.minutes >= floor)
            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.team.to_lowercase().contains(&q))
            .cloned()
            .collect();
        let label = COLUMNS_WIDE[self.s_sort.min(COLUMNS_WIDE.len() - 1)].1;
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

/// What a weekly update fetched: league matches, and each UEFA competition apart.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WeeklySummary {
    pub league: usize,
    /// Champions League, Europa League, Conference League (the order of `League::EUROPEAN`)
    pub european: [usize; 3],
    pub failed: usize,
    pub cancelled: bool,
}

impl WeeklySummary {
    pub fn line(&self) -> String {
        let mut s = format!("{} league matches", self.league);
        for (l, n) in League::EUROPEAN.iter().zip(self.european) {
            if n > 0 {
                s += &format!(" · {n} {}", l.name());
            }
        }
        if self.european.iter().all(|n| *n == 0) {
            s += " · no European matches";
        }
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
    let all = batch.all();
    let rep = store.fetch_packets(fetch, &all, progress);
    // what the device now has of the batch (failures and a stop leave the rest out), each competition apart
    let now = |v: &[&CatalogMatch]| v.iter().filter(|m| store.cached_packet(m).is_some()).count();
    let european = [0, 1, 2].map(|i| now(&batch.european_of(League::EUROPEAN[i])));
    let s = WeeklySummary { league: now(&batch.league), european, failed: rep.failed.len(), cancelled: rep.cancelled };
    Ok(s)
}

/// The feeds pull of the weekly update (ESPN fixtures and standings notes, FPL difficulty and availability). It runs only
/// when the person presses the update button; a failed feed is reported in the summary and never stops the update.
pub fn pull_feeds(store: &CatalogStore, today: NaiveDate, task: &Arc<Mutex<Task>>, ctx: &egui::Context) -> String {
    let mut fetch = |url: &str| matchhub::net::get(url, &[("Accept", "application/json")], 30);
    let t2 = task.clone();
    let c2 = ctx.clone();
    let (feeds, rep) = matchhub::feeds::pull(today, true, &mut fetch, &mut |done, total, what| {
        let mut t = t2.lock().unwrap();
        t.done = done;
        t.total = total;
        t.label = what.to_string();
        c2.request_repaint();
        !t.cancel
    });
    if rep.cancelled {
        return "feeds stopped".into();
    }
    // keep the previous pull when nothing came back at all
    if feeds.fixtures.is_empty() && feeds.fpl.is_none() && store.load_feeds().is_some() {
        return rep.line();
    }
    match store.save_feeds(&feeds) {
        Ok(()) => rep.line(),
        Err(e) => format!("feeds not saved: {e}"),
    }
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
                let feeds = if matches!(&r, Ok(s) if !s.cancelled) { Some(pull_feeds(&store, today, &task, &ctx)) } else { None };
                let mut t = task.lock().unwrap();
                t.running = false;
                match r {
                    Ok(summary) => {
                        t.summary = Some(match feeds { Some(f) => format!("{} · {f}", summary.line()), None => summary.line() });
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
            let feeds = if matches!(&r, Ok(s) if !s.cancelled) { Some(pull_feeds(&store, today, &task, &ctx)) } else { None };
            let mut t = task.lock().unwrap();
            t.running = false;
            match r {
                Ok(s) => {
                    t.summary = Some(match feeds { Some(f) => format!("{} · {f}", s.line()), None => s.line() });
                    t.reload = true;
                    t.weekly_done = !s.cancelled;
                }
                Err(e) => t.error = Some(format!("{e:#}")),
            }
            ctx.request_repaint();
        });
    }
}
