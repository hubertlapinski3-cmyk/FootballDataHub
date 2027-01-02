//! League data: the cached catalog and scouting indexes, their refresh, the weekly (Tuesday) update, the bulk
//! download of match packets, and the UI state of the league browser and the league scout. The files come from
//! the nightly ingest (`matchhub ingest`) over plain HTTPS, or from an ingest run on this computer; nothing
//! here talks to WhoScored itself (that is `local_ingest` on a computer and `phone_ingest` on Android).

use crate::App;
use chrono::NaiveDate;
use matchhub::catalog::*;
use std::sync::{Arc, Mutex};

/// A refresh is attempted at start when the cached files are older than this.
const STALE_SECS: u64 = 6 * 3600;

pub const MODE_DOWNLOAD: &str = "download";
pub const MODE_MAC: &str = "mac";

/// League pill indices are session-only (never persisted), so the Top 5 scope needs no migration:
/// Matches strip 0 Saved, 1 All 5, then `League::TOP5[n - 2]`; scout strip 0 All 5, then
/// `League::TOP5[n - 1]`; tables index into `League::TOP5` directly.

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
    /// season sums of every player, per league (`player_seasons.json`)
    pub players: Option<Arc<matchhub::player_table::PlayerTable>>,
    /// Tables: the Players and Charts pages
    pub p_ui: crate::screens::PlayerStatsUi,
    /// ESPN fixtures and standings notes, FPL difficulty and availability: the last pull (`feeds.json`)
    pub feeds: Option<Arc<matchhub::feeds::Feeds>>,
    /// League table: competition (index into `League::TOP5`), sort column (`tables::COLUMNS`, `usize::MAX` = league order) and direction
    pub t_league: usize,
    /// season shown by League tables, Team season and Compare > Season; empty = the current season
    pub t_season: String,
    pub t_sort: usize,
    pub t_desc: bool,
    pub task: SharedTask,
    pub refresh_started: bool,
    /// Matches filter: 0 Saved, 1 All 5, then `League::TOP5`
    pub league: usize,
    pub query: String,
    /// Players screen mode: false = Match squad, true = League Scout
    pub scout_on: bool,
    /// Scout filters: league 0 All 5, then `League::TOP5`;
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
    /// the last leaderboard and what it was made for: sorting 2,500 season rows is not a job for every frame
    board: std::cell::RefCell<Option<(BoardKey, Arc<Vec<usize>>)>>,
    /// league tables by season, competition and PPDA definition
    tables: std::cell::RefCell<std::collections::HashMap<(usize, String, String, usize), Arc<Vec<matchhub::tables::TableRow>>>>,
    seasons: std::cell::RefCell<Option<Arc<Vec<String>>>>,
    /// the last two match lists asked for (Home shows all, Matches its filter)
    days: std::cell::RefCell<Option<Vec<((usize, String), DayRows)>>>,
    scenes: std::collections::HashMap<(Option<League>, u64), Arc<matchhub::render::svg::Scene>>,
    team_scenes: std::collections::HashMap<(String, String, String, String), Arc<matchhub::render::svg::Scene>>,
    /// the match log of the club on screen
    log: std::cell::RefCell<Option<(TeamKey, Arc<Vec<matchhub::catalog::TeamMatchRow>>)>>,
}

/// Season, competition slug, club.
type TeamKey = (String, String, String);

/// The season files as read from disk, on whatever thread has the time.
pub struct SeasonData {
    catalog: Option<Arc<Catalog>>,
    index: Option<Arc<ScoutIndex>>,
    euro_index: std::collections::BTreeMap<League, Arc<ScoutIndex>>,
    team_rows: Option<Arc<matchhub::catalog::TeamMatches>>,
    players: Option<Arc<matchhub::player_table::PlayerTable>>,
    feeds: Option<Arc<matchhub::feeds::Feeds>>,
}

impl SeasonData {
    pub fn read(store: &CatalogStore) -> SeasonData {
        let index = store.load_scout().map(Arc::new);
        let euro_index: std::collections::BTreeMap<League, Arc<ScoutIndex>> = [League::ChampionsLeague].iter().filter_map(|l| store.load_scout_competition(*l).map(|ix| (*l, Arc::new(ix)))).collect();
        // a data folder from before the player table: the scouting indexes hold most of it
        let players = store.load_player_table().or_else(|| index.as_ref().map(|i| matchhub::player_table::from_indexes(std::iter::once(i).chain(euro_index.values()).map(|i| &**i))));
        SeasonData {
            catalog: store.load_catalog().map(Arc::new),
            index,
            euro_index,
            players: players.map(Arc::new),
            team_rows: store.load_team_matches_all().map(Arc::new),
            feeds: store.load_feeds().map(Arc::new),
        }
    }
}

/// The matches of a filter, newest first, as (league, match) places in the catalog.
pub type DayRows = Arc<Vec<(usize, usize)>>;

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

/// What the season data holds, in the words of every screen: `50 league matches · 8 Champions League`.
pub fn count_line(c: &Catalog) -> Option<String> {
    let of = |f: &dyn Fn(League) -> bool| c.leagues.iter().filter(|l| League::from_slug(&l.slug).is_some_and(f)).map(|l| l.matches.len()).sum::<usize>();
    let (five, cl) = (of(&|l| l.top5()), of(&|l| l == League::ChampionsLeague));
    let rest = c.total_matches() - five - cl;
    let mut v = vec![crate::style::many(five, "league match")];
    if cl > 0 {
        v.push(format!("{cl} Champions League"));
    }
    if rest > 0 {
        v.push(format!("{rest} other"));
    }
    (five + cl + rest > 0).then(|| v.join(" · "))
}

impl DataState {
    pub fn count_line(&self) -> Option<String> {
        count_line(self.catalog.as_ref()?)
    }
    pub fn open(root: &std::path::Path, mode: &str) -> DataState {
        let mode = if mode == MODE_MAC { MODE_MAC } else { MODE_DOWNLOAD };
        let store = CatalogStore::new(&store_dir(root, mode));
        let mut d = DataState { root: root.to_path_buf(), mode: mode.to_string(), store, catalog: None, index: None, euro_index: Default::default(), team_rows: None, players: None, p_ui: Default::default(), feeds: None, t_league: 0, t_season: String::new(), t_sort: usize::MAX, t_desc: true, task: Default::default(), refresh_started: false, league: 0, query: String::new(), scout_on: false, s_league: 0, s_role: 0, s_min: 0, s_query: String::new(), s_sort: 0, s_desc: true, s_rows: 40, c_query: String::new(), today: None, catalog_stamp: None, board: Default::default(), tables: Default::default(), seasons: Default::default(), days: Default::default(), scenes: Default::default(), team_scenes: Default::default(), log: Default::default() };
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
    pub fn catalog_changed(&mut self) -> bool {
        let now = self.catalog_mtime();
        if now.is_none() || now == self.catalog_stamp {
            return false;
        }
        self.catalog_stamp = now;
        true
    }

    /// Reads the cached files again (after a refresh, a download or a local ingest).
    pub fn reload(&mut self) {
        let d = SeasonData::read(&self.store);
        self.take(d);
    }

    /// Puts freshly read files in place and forgets everything worked out from the old ones.
    pub fn take(&mut self, d: SeasonData) {
        let had = self.team_rows.as_ref().is_some_and(|t| !t.rows.is_empty());
        (self.catalog, self.index, self.euro_index, self.team_rows, self.players, self.feeds) = (d.catalog, d.index, d.euro_index, d.team_rows, d.players, d.feeds);
        // the tables open on a league that has matches
        if let Some(t) = self.team_rows.as_ref().filter(|_| !had) {
            self.t_league = League::TOP5.iter().position(|l| t.rows.iter().any(|r| r.season == t.season && r.league == l.slug())).unwrap_or(self.t_league);
        }
        self.p_ui.forget();
        self.scenes.clear();
        self.team_scenes.clear();
        self.log.replace(None);
        self.board.replace(None);
        self.tables.borrow_mut().clear();
        self.seasons.replace(None);
        self.days.replace(None);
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
    /// The matches of league filter `league` (as `self.league`) that fit `query`, newest first; sorted once, not every frame.
    pub fn match_list(&self, league: usize, query: &str) -> DayRows {
        let key = (league, query.trim().to_lowercase());
        let mut g = self.days.borrow_mut();
        let v = g.get_or_insert_with(Vec::new);
        if let Some(x) = v.iter().find(|x| x.0 == key) {
            return x.1.clone();
        }
        let filter = if league <= 1 { LeagueFilter::All } else { League::TOP5.get(league - 2).map(|l| LeagueFilter::One(*l)).unwrap_or(LeagueFilter::All) };
        let rows: DayRows = Arc::new(self.catalog.as_ref().map(|c| {
            // the rows borrow from the catalog: keep their places instead
            c.matches(filter, query).into_iter().filter_map(|(l, m)| {
                let li = c.leagues.iter().position(|x| std::ptr::eq(x, l))?;
                let mi = c.leagues[li].matches.iter().position(|x| std::ptr::eq(x, m))?;
                Some((li, mi))
            }).collect()
        }).unwrap_or_default());
        if v.len() > 1 {
            v.remove(0);
        }
        v.push((key, rows.clone()));
        rows
    }
    pub fn league_filter(&self) -> Option<LeagueFilter> {
        match self.league {
            0 => None,
            1 => Some(LeagueFilter::All),
            n => League::TOP5.get(n - 2).map(|l| LeagueFilter::One(*l)),
        }
    }
    /// The UEFA competition the scout currently shows: none any more (Champions League data
    /// surfaces only in the BVB tab); kept so scout scene keys stay stable.
    pub fn scout_competition(&self) -> Option<League> {
        None
    }
    pub fn scout_filter(&self) -> LeagueFilter {
        match self.s_league {
            0 => LeagueFilter::All,
            n => League::TOP5.get(n - 1).map(|l| LeagueFilter::One(*l)).unwrap_or(LeagueFilter::All),
        }
    }
    pub fn minutes(&self) -> [f32; 3] {
        if self.scout_competition().is_some() { MINUTES_EURO } else { MINUTES }
    }
    pub fn scout_role(&self) -> Option<ScoutRole> {
        if self.s_role == 0 { None } else { ScoutRole::ALL.get(self.s_role - 1).copied() }
    }
    /// The index the scout currently shows: the Top 5 leagues'.
    pub fn scout_index(&self) -> Option<Arc<ScoutIndex>> {
        match self.scout_competition() {
            Some(l) => self.euro_index.get(&l).cloned(),
            None => self.index.clone(),
        }
    }
    /// Changes whenever any of the loaded season files does: what a screen worked out from them is then stale.
    pub fn stamp(&self) -> Stamp {
        fn p<T>(a: &Option<Arc<T>>) -> usize {
            a.as_ref().map(|a| Arc::as_ptr(a) as usize).unwrap_or(0)
        }
        [p(&self.catalog), p(&self.index), p(&self.team_rows), p(&self.feeds)]
    }
    /// The league table of a season, worked out once.
    pub fn table(&self, season: &str, league: &str, ppda: usize) -> Arc<Vec<matchhub::tables::TableRow>> {
        let Some(t) = &self.team_rows else { return Default::default() };
        let key = (Arc::as_ptr(t) as usize, season.to_string(), league.to_string(), ppda);
        self.tables.borrow_mut().entry(key).or_insert_with(|| Arc::new(matchhub::tables::table(&t.rows, season, league, ppda))).clone()
    }
    /// One club's line of `table`.
    /// A club's matches of a season, newest first; looked up once, not every frame.
    pub fn team_log(&self, rows: &matchhub::catalog::TeamMatches, season: &str, league: &str, team: &str) -> Arc<Vec<matchhub::catalog::TeamMatchRow>> {
        let key = (season.to_string(), league.to_string(), team.to_string());
        if let Some((k, v)) = &*self.log.borrow() {
            if *k == key {
                return v.clone();
            }
        }
        let v: Arc<Vec<_>> = Arc::new(matchhub::tables::match_log(&rows.rows, season, league, team).into_iter().cloned().collect());
        self.log.replace(Some((key, v.clone())));
        v
    }
    pub fn profile(&self, season: &str, league: &str, team: &str, ppda: usize) -> Option<matchhub::tables::TableRow> {
        let hit = self.table(season, league, ppda).iter().find(|r| r.team == team).cloned();
        hit.or_else(|| matchhub::tables::profile(&self.team_rows.as_ref()?.rows, season, league, team, ppda))
    }
    /// The seasons that have rows, newest first.
    pub fn all_seasons(&self) -> Arc<Vec<String>> {
        self.seasons.borrow_mut().get_or_insert_with(|| Arc::new(self.team_rows.as_ref().map(|t| t.seasons()).unwrap_or_default())).clone()
    }
    /// Positions in the scouting index of the leaderboard rows for the current filters, sorted by the chosen
    /// column; worked out again only when a filter, the sort or the index changes.
    pub fn leaderboard_order(&self) -> Arc<Vec<usize>> {
        let Some(ix) = self.scout_index() else { return Default::default() };
        let key = BoardKey { index: Arc::as_ptr(&ix) as usize, league: self.s_league, role: self.s_role, min: self.s_min, query: self.s_query.trim().to_lowercase(), sort: self.s_sort, desc: self.s_desc };
        if let Some((k, v)) = &*self.board.borrow() {
            if *k == key {
                return v.clone();
            }
        }
        let v = Arc::new(self.sorted_board(&ix));
        self.board.replace(Some((key, v.clone())));
        v
    }
    /// The leaderboard as rows of their own.
    pub fn leaderboard(&self) -> Vec<ScoutPlayerRow> {
        let Some(ix) = self.scout_index() else { return vec![] };
        self.leaderboard_order().iter().map(|i| ix.players[*i].clone()).collect()
    }
    fn sorted_board(&self, ix: &ScoutIndex) -> Vec<usize> {
        let q = self.s_query.trim().to_lowercase();
        let floor = self.minutes()[self.s_min.min(2)];
        let mut v: Vec<(usize, &ScoutPlayerRow)> = ix
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| self.scout_role().map(|r| p.role == Some(r)).unwrap_or(true) && (self.scout_competition().is_some() || self.scout_filter().matches(&p.league)) && p.minutes >= floor)
            .filter(|(_, p)| q.is_empty() || p.name.to_lowercase().contains(&q) || p.team.to_lowercase().contains(&q))
            .collect();
        let label = COLUMNS_WIDE[self.s_sort.min(COLUMNS_WIDE.len() - 1)].1;
        v.sort_by(|(_, a), (_, b)| {
            let o = a.value(label).partial_cmp(&b.value(label)).unwrap_or(std::cmp::Ordering::Equal);
            (if self.s_desc { o.reverse() } else { o }).then(a.id.cmp(&b.id))
        });
        v.into_iter().map(|(i, _)| i).collect()
    }
}

/// Identity of the loaded season files (see `DataState::stamp`).
pub type Stamp = [usize; 4];

/// What a leaderboard depends on.
#[derive(PartialEq)]
struct BoardKey {
    index: usize,
    league: usize,
    role: usize,
    min: usize,
    query: String,
    sort: usize,
    desc: bool,
}

/// The first Tuesday after a date (tests and screenshots pick "today" from the data).
pub fn next_tuesday_after(d: NaiveDate) -> NaiveDate {
    weekly::most_recent_tuesday(d) + chrono::Duration::days(7)
}

/// What a weekly update fetched: league matches, and each UEFA competition apart.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WeeklySummary {
    pub league: usize,
    /// Champions League first (the order of `League::EUROPEAN`); only it is counted now
    pub european: [usize; 3],
    pub failed: usize,
    pub cancelled: bool,
}

impl WeeklySummary {
    pub fn line(&self) -> String {
        let mut s = crate::style::many(self.league, "league match");
        // only the Champions League is counted apart now (it feeds the BVB tab)
        if self.european[0] > 0 {
            s += &format!(" · {} Champions League", self.european[0]);
        }
        if self.european[0] == 0 {
            s += " · no Champions League matches";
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
        let usable = if crate::phone() { true } else if self.data.mode == MODE_MAC { crate::local_ingest::status_soon(&self.root).ready } else { self.data_remote().is_some() };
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
            self.load_fresh(ctx, false);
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

    pub(crate) fn begin_task(&self, kind: &str) -> Option<SharedTask> {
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
        if crate::phone() {
            return self.start_phone_fetch(ctx);
        }
        let Some(remote) = self.data_remote() else {
            self.data.task.lock().unwrap().error = Some("Add your GitHub token under Settings > Scrape relay to load league data (the repository is already filled in)".into());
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
                    t.summary = count_line(&c);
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
            let all: Vec<&CatalogMatch> = cat.leagues.iter().filter(|l| League::from_slug(&l.slug).map(|c| c.top5() || c == League::ChampionsLeague).unwrap_or(false)).flat_map(|l| l.matches.iter()).collect();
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
        if crate::phone() {
            return self.start_phone_fetch(ctx);
        }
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
            t.error = Some("Add your GitHub token under Settings > Scrape relay".into());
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
