//! Data Hub app: the viewing and browsing layer for the hub-core pipeline.
//! One egui codebase for Android (NativeActivity via android-activity) and desktop.

pub mod brand;
pub mod android_bridge;
pub mod crest_fetch;
pub mod portrait_fetch;
pub mod recap_video;
pub mod match_clips;
pub mod data;
pub mod history_fetch;
mod figure3d;
pub use figure3d::ready as figure_ready;
pub mod icon;
pub mod layout;
pub mod library;
pub mod phone_ingest;
pub mod local_ingest;
pub mod raster;
pub mod replay;
pub mod scene;
pub mod screens;
pub mod stage3d;
pub mod style;

use library::{Library, Shared};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

static PHONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(cfg!(target_os = "android"));

/// The Android version: it fetches by itself, and has no videos, match clips, action creator or character
/// designer (those need a computer).
pub fn phone() -> bool {
    PHONE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Shows the Android version's screens on a computer (tests and screenshots).
pub fn pretend_phone(on: bool) {
    PHONE.store(on, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Onboarding,
    Home,
    Matches,
    Hub(usize),
    /// A catalog match whose report is being built (or failed to build): progress, then the hub.
    Opening(String),
    Viewer { m: usize, board: String },
    Report(usize),
    Players(usize),
    Player { m: usize, id: u64 },
    /// League scout: the cross-league player explorer (also a mode of Players)
    Scout,
    /// A player's season card from the scouting index
    ScoutPlayer(u64),
    /// League tables of the competitions
    Table,
    /// Fantasy scouting: Bundesliga Fantasy Manager points, buys, squad
    Fantasy,
    /// Borussia Dortmund: hero, matches (Bundesliga + Champions League), table context, squad
    Bvb,
    /// A club's season in one competition: summary, match log, aggregate boards
    Team { league: String, team: String },
    Compare,
    /// Character designer: the figures of the recap videos
    Designer,
    /// The action creator: draw a move on a tactics board, then make it in 3D
    Creator,
    Settings,
}

impl Screen {
    /// Screens that make 3D figures and videos: not part of the Android version.
    pub fn computer_only(&self) -> bool {
        matches!(self, Screen::Designer | Screen::Creator)
    }
    pub fn dark(&self) -> bool {
        matches!(self, Screen::Onboarding | Screen::Hub(_) | Screen::Opening(_) | Screen::Viewer { .. } | Screen::Players(_) | Screen::Player { .. } | Screen::Scout | Screen::ScoutPlayer(_) | Screen::Fantasy | Screen::Bvb | Screen::Table | Screen::Team { .. } | Screen::Compare | Screen::Designer | Screen::Creator)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prefs {
    pub onboarded: bool,
    /// Personal-use flag: allows fetching WhoScored/FotMob/SofaScore from this device.
    pub personal_fetch: bool,
    /// Respect reduced motion: no entrance animations.
    #[serde(default)]
    pub reduced_motion: bool,
    /// GitHub repository running the scrape-whoscored workflow ("owner/repo").
    #[serde(default = "default_relay")]
    pub relay_repo: String,
    /// Token used only to start relay runs / read a private relay repo. Stored in app-private storage.
    #[serde(default)]
    pub relay_token: String,
    /// Stored theme name ("dark" default, "light", older "system"): every value resolves to the
    /// one Black / Lime design; the field stays so saved prefs keep reading.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Per-screen override: key "home" | "matches" | "report" | "settings", value "light" | "dark" (absent = follow `theme`).
    #[serde(default)]
    pub screen_theme: std::collections::BTreeMap<String, String>,
    /// In-app text size in percent (100..=150); 0 follows the system font scale.
    #[serde(default)]
    pub text_scale: u32,
    /// Interface size on a computer in percent (100..=300); 0 follows the window (`layout::auto_scale`).
    #[serde(default)]
    pub ui_scale: u32,
    /// PPDA definition: "standard" (Trainor 2014, all opponent passes) or "hudl" (completed opponent passes only).
    #[serde(default)]
    pub ppda_variant: String,
    /// Where league data comes from: "download" (the data-catalog branch) or "mac" (fetch on this computer).
    #[serde(default)]
    pub data_mode: String,
    /// The phone's own fetch: league slugs, empty = all five.
    #[serde(default)]
    pub phone_leagues: Vec<String>,
    /// The phone's own fetch: only the last month instead of the whole season.
    #[serde(default)]
    pub phone_recent: bool,
    /// Fetch player portraits from Transfermarkt in the background.
    #[serde(default = "yes")]
    pub portraits: bool,
    /// Day (YYYY-MM-DD) of the last completed weekly update; empty = never.
    #[serde(default)]
    pub last_weekly: String,
}

fn yes() -> bool {
    true
}

fn default_theme() -> String {
    "dark".into()
}

fn default_relay() -> String {
    "hubertlapinski3-cmyk/FootballDataHub".into()
}

/// A fresh install starts with the repository filled in, so on the phone only the token is missing.
impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            onboarded: false,
            personal_fetch: false,
            reduced_motion: false,
            relay_repo: default_relay(),
            relay_token: String::new(),
            theme: default_theme(),
            screen_theme: Default::default(),
            text_scale: 0,
            ui_scale: 0,
            ppda_variant: String::new(),
            data_mode: String::new(),
            phone_leagues: vec![],
            phone_recent: false,
            portraits: true,
            last_weekly: String::new(),
        }
    }
}

impl Prefs {
    pub fn relay(&self) -> Option<matchhub::sources::whoscored::Relay> {
        let repo = self.relay_repo.trim();
        if repo.is_empty() || !repo.contains('/') {
            return None;
        }
        Some(matchhub::sources::whoscored::Relay { repo: repo.to_string(), branch: "main".into(), token: Some(self.relay_token.clone()).filter(|t| !t.trim().is_empty()), wait_secs: 480 })
    }
    /// Online work is allowed with the personal flag, or when a relay is configured.
    pub fn online(&self) -> bool {
        self.personal_fetch || self.relay().is_some()
    }
}

pub struct ViewerState {
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub show_manifest: bool,
    /// docked inspector on a computer: closed by default, the Info icon opens it
    pub show_inspector: bool,
    /// export bottom sheet (save / share) is open
    pub show_export: bool,
    pub hidden: std::collections::HashSet<i32>,
    pub selected: Option<(usize, i32)>,
    pub opened_at: f64,
    /// start a freshly opened tall board at its top edge
    pub at_top: bool,
    /// fling velocity in points per second, decayed each frame after release
    pub pan_vel: egui::Vec2,
    /// animated zoom: the view eases toward these instead of snapping
    pub target_zoom: Option<f32>,
    pub target_pan: egui::Vec2,
    /// finger held on a mark: drag scrubs the tooltip across marks instead of panning
    pub scrubbing: bool,
    pub press_t0: Option<f64>,
    pub press_pos: egui::Pos2,
}

impl ViewerState {
    pub fn fresh(now: f64) -> ViewerState {
        ViewerState { zoom: 1.0, pan: egui::Vec2::ZERO, show_manifest: false, show_inspector: false, show_export: false, hidden: Default::default(), selected: None, opened_at: now, at_top: true, pan_vel: egui::Vec2::ZERO, target_zoom: None, target_pan: egui::Vec2::ZERO, scrubbing: false, press_t0: None, press_pos: egui::Pos2::ZERO }
    }
}

pub struct CompareState {
    pub left: Option<(usize, usize)>,
    pub right: Option<(usize, usize)>,
    pub groups: [bool; 4],
    pub swipe: f32,
    pub ran: bool,
    /// false = Teams (match-level side by side), true = Players (two players, any matches)
    pub players_mode: bool,
    /// Teams tab, Season mode: two clubs' season profiles (competition slug, club) instead of one match
    pub season_mode: bool,
    pub s_left: Option<(String, String)>,
    pub s_right: Option<(String, String)>,
    pub pl_left: Option<(usize, u64)>,
    pub pl_right: Option<(usize, u64)>,
}

/// League data and match summaries read by a worker, ready to take over.
struct Fresh {
    dir: PathBuf,
    data: data::SeasonData,
    entries: Vec<std::sync::Arc<library::Entry>>,
    say: bool,
}

pub struct App {
    fresh: Option<std::sync::mpsc::Receiver<Fresh>>,
    /// a text field had the keyboard in the last frame
    typing: bool,
    pub root: PathBuf,
    pub lib: Library,
    pub prefs: Prefs,
    pub stack: Vec<Screen>,
    pub raster: raster::Raster,
    pub build: Shared,
    pub input: String,
    pub toast: Option<(String, f64)>,
    pub viewer: ViewerState,
    pub compare: CompareState,
    pub data: data::DataState,
    pub crest_job: crest_fetch::Shared,
    pub portrait_job: portrait_fetch::Shared,
    /// whose portrait is on this device
    pub faces: matchhub::portraits::Index,
    /// The real app fetches missing crests by itself; tests and screenshots stay offline.
    pub auto_crests: bool,
    /// the catalog (`generated_at`) crests were last fetched for
    crests_for: Option<String>,
    portraits_for: Option<String>,
    /// the match recap video render (desktop)
    pub recap_job: recap_video::Shared,
    /// cutting the big moments out of a recording of the match (desktop)
    pub clips_job: match_clips::Shared,
    pub clips_form: match_clips::Form,
    pub history_job: history_fetch::Shared,
    pub bvb: Option<((data::Stamp, String, usize), std::sync::Arc<screens::BvbData>)>,
    pub fantasy: screens::FantasyUi,
    pub creator: screens::CreatorUi,
    /// Compare boards recoloured to the series colours, by (scene file, slot)
    pub series_scenes: std::collections::HashMap<(PathBuf, usize), std::sync::Arc<matchhub::render::svg::Scene>>,
    /// window class of this frame: Compact (phone), Regular or Wide (computer)
    pub class: layout::Class,
    pub theme_text: String,
    /// Transfermarkt id of each club name met so far, per country hint (None = the club is unknown)
    /// saved pages in the import folder, and when they were listed
    pub(crate) imports: (f64, std::sync::Arc<Vec<PathBuf>>),
    pub club_ids: std::collections::HashMap<String, Vec<(Option<String>, Option<u32>)>>,
    /// theme and touch sizes the style was last set for
    /// dark, phone width and text size that the visuals were last set for
    pub last_dark: Option<(bool, bool, u32)>,
    #[cfg(target_os = "android")]
    pub android: Option<winit::platform::android::activity::AndroidApp>,
    pub kb_shown: bool,
    pub open_on_done: bool,
    /// Catalog match the Opening screen belongs to (title, retry).
    pub opening: Option<matchhub::catalog::CatalogMatch>,
    /// Why the last on-click build failed: shown on the Opening screen with Retry.
    pub build_error: Option<String>,
    pub report_cache: Option<(usize, std::sync::Arc<matchhub::narrative::Report>)>,
    /// the match the hub is showing (folder, build time) and what a worker reads for it
    pub hub_data: Option<(PathBuf, String, screens::HubSlot)>,
    pub hub_tab: screens::HubTab,
    /// the stats board of the match hub
    pub stats: screens::StatsUi,
    hub_tab_t0: f64,
    /// which pitch the overview of the hub shows on a computer: shots, goals, ways into the box
    hub_pitch: u8,
    pub finder: screens::Finder,
    /// Settings: which of its three pages is open
    pub settings_tab: usize,
    /// Home: the players of the season, for the index they were taken from
    pub(crate) form: (usize, Vec<(usize, f32)>),
    /// the goal replay on the hub
    pub goal_play: screens::GoalPlay,
    pub stage: stage3d::Stage,
    pub designer: screens::Designer,
    /// a real window with OpenGL draws the replay in 3D; tests and screenshots get the view from above
    pub gl_stage: bool,
    pub manifest_cache: Option<(usize, serde_json::Value)>,
    pub scenes: scene::SceneCache,
    /// which way the current screen came in: 1 deeper, -1 back, 0 a menu destination
    nav_dir: f32,
    /// time the current screen appeared (drives staggered entrance motion)
    pub screen_t0: f64,
    pub now: f64,
    pub show_token: bool,
    /// last failed build: (input that was built, message). Drives the error card with Retry.
    pub failed: Option<(String, String)>,
    /// match index awaiting a second tap to delete
    pub confirm_delete: Option<usize>,
    /// system font scale in percent (Android Configuration.fontScale), 100 on desktop
    pub sys_text_scale: u32,
    /// last look at catalog.json for a nightly run that finished while the app was open
    last_data_poll: f64,
    #[allow(dead_code)]
    last_sys_poll: f64,
    /// bottom of the window covered by the soft keyboard, in points
    pub ime_bottom: f32,
    /// board canvas that should be shielded from the system edge-back gesture (set by the viewer)
    pub exclusion: Option<egui::Rect>,
    applied_exclusion: Option<egui::Rect>,
}

impl App {
    /// The PPDA definition shown on screen (Settings); numbers of every built match follow it at once.
    pub fn ppda_variant(&self) -> matchhub::derive::metrics::PpdaVariant {
        matchhub::derive::metrics::PpdaVariant::from_key(&self.prefs.ppda_variant)
    }

    pub fn new(ctx: &egui::Context, root: PathBuf) -> App {
        style::install_fonts(ctx);
        // the interface size comes from the window and Settings, so egui's own Ctrl +/- zoom stays out of it
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            // a notch of the wheel moves a good part of a card; egui's default needs a dozen for one screen
            o.input_options.line_scroll_speed = 90.0;
            // a press stays a tap however long the finger rests or a slow frame lasts, and may roll as far as Android allows
            o.input_options.max_click_duration = f64::INFINITY;
            o.input_options.max_click_dist = 8.0;
        });
        let _ = std::fs::create_dir_all(&root);
        let mut prefs: Prefs = std::fs::read_to_string(root.join("prefs.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // prefs saved before the repository had a default carry an empty one: fill it in, keep everything else
        if prefs.relay_repo.trim().is_empty() {
            prefs.relay_repo = default_relay();
        }
        library::set_ppda_variant(matchhub::derive::metrics::PpdaVariant::from_key(&prefs.ppda_variant));
        let lib = Library::open(&root);
        let start = if prefs.onboarded { Screen::Home } else { Screen::Onboarding };
        if !root.join("theme_overrides.toml").exists() {
            let _ = std::fs::write(root.join("theme_overrides.toml"), DEFAULT_OVERRIDES);
        }
        let theme_text = std::fs::read_to_string(root.join("theme_overrides.toml")).unwrap_or_else(|_| DEFAULT_OVERRIDES.to_string());
        #[allow(unused_mut)]
        let mut data = data::DataState::open(&root, if phone() { data::MODE_MAC } else { &prefs.data_mode });
        if phone() && data.catalog.as_ref().is_some_and(|c| c.total_matches() > 0) {
            data.league = 1; // the matches on the phone, not the few that were opened
        }
        // the browser opens on the leagues as soon as there are any
        if data.catalog.is_some() {
            data.league = 1;
        }
        let faces = matchhub::portraits::Index::read(&portrait_fetch::dir(&root));
        let designer = screens::Designer::open(&root);
        App {
            raster: raster::Raster::new(ctx, 3),
            root,
            lib,
            prefs,
            stack: vec![start],
            build: Default::default(),
            input: String::new(),
            toast: None,
            viewer: ViewerState::fresh(0.0),
            compare: CompareState { left: None, right: None, groups: [true; 4], swipe: 0.0, ran: false, players_mode: false, season_mode: false, s_left: None, s_right: None, pl_left: None, pl_right: None },
            data,
            last_data_poll: 0.0,
            class: layout::Class::Compact,
            theme_text,
            club_ids: Default::default(),
            imports: (-10.0, Default::default()),
            crest_job: Default::default(),
            portrait_job: Default::default(),
            faces,
            portraits_for: None,
            auto_crests: false,
            crests_for: None,
            recap_job: Default::default(),
            clips_job: Default::default(),
            clips_form: Default::default(),
            history_job: Default::default(),
            bvb: None,
            fantasy: Default::default(),
            creator: Default::default(),
            series_scenes: Default::default(),
            last_dark: None,
            #[cfg(target_os = "android")]
            android: None,
            kb_shown: false,
            open_on_done: true,
            fresh: None,
            typing: false,
            hub_pitch: 0,
            opening: None,
            build_error: None,
            report_cache: None,
            hub_data: None,
            hub_tab: Default::default(),
            stats: Default::default(),
            hub_tab_t0: 0.0,
            finder: Default::default(),
            settings_tab: 0,
            form: Default::default(),
            goal_play: Default::default(),
            stage: Default::default(),
            designer,
            gl_stage: false,
            manifest_cache: None,
            scenes: Default::default(),
            screen_t0: 0.0,
            nav_dir: 0.0,
            now: 0.0,
            show_token: false,
            failed: None,
            confirm_delete: None,
            sys_text_scale: 100,
            last_sys_poll: -10.0,
            ime_bottom: 0.0,
            exclusion: None,
            applied_exclusion: None,
        }
    }

    /// Puts matches of an interrupted fetch on the lists, in the background; the screens follow the new catalog.
    pub fn repair_phone_data(&self) {
        let root = self.root.clone();
        std::thread::spawn(move || match phone_ingest::repair(&root) {
            Ok(true) => log::info!("the lists were behind the matches on the phone and are up to date again"),
            Ok(false) => {}
            Err(e) => log::warn!("lists not repaired: {e:#}"),
        });
    }

    /// Loads what the first match report and the first match hub would otherwise wait for, while the first
    /// screen is being read. The real app calls it once; tests do without.
    pub fn warm_up() {
        std::thread::spawn(|| {
            let _ = matchhub::entities::entities();
            let _ = matchhub::embedded_models();
        });
        // asks the system for node and ffmpeg, which takes a while on Windows
        #[cfg(not(target_os = "android"))]
        std::thread::spawn(recap_video::missing_once);
    }

    pub fn save_prefs(&self) {
        if let Ok(b) = serde_json::to_vec(&self.prefs) {
            let _ = matchhub::ingest::write_whole(&self.root.join("prefs.json"), &b);
        }
    }
    pub fn screen(&self) -> Screen {
        self.stack.last().cloned().unwrap_or(Screen::Home)
    }
    /// How far the current screen has arrived (0 to 1).
    fn arrived(&self) -> f32 {
        if self.prefs.reduced_motion { 1.0 } else { style::ease_out((self.now - self.screen_t0) as f32 / style::ARRIVE) }
    }
    pub fn push(&mut self, s: Screen) {
        self.nav_dir = 1.0;
        if let Screen::Viewer { .. } = s {
            self.viewer = ViewerState::fresh(self.now);
        }
        self.stack.push(s);
        self.screen_t0 = self.now;
    }
    pub fn back(&mut self) {
        // the player page and the filter of Fantasy close first
        if self.stack.last() == Some(&Screen::Fantasy) && self.fantasy.close() {
            self.nav_dir = -1.0;
            self.screen_t0 = self.now;
            return;
        }
        // so does a sheet over a board
        if matches!(self.stack.last(), Some(Screen::Viewer { .. })) && (std::mem::take(&mut self.viewer.show_export) || std::mem::take(&mut self.viewer.show_manifest)) {
            return;
        }
        if self.stack.len() > 1 {
            self.nav_dir = -1.0;
            self.stack.pop();
            self.screen_t0 = self.now;
        }
    }
    pub fn go_home(&mut self) {
        self.nav_dir = 0.0;
        self.stack = vec![Screen::Home];
        self.screen_t0 = self.now;
    }
    /// Switch between top-level tabs without growing the back stack.
    pub fn tab(&mut self, s: Screen) {
        self.nav_dir = 0.0;
        self.stack = if s == Screen::Home { vec![Screen::Home] } else { vec![Screen::Home, s] };
        self.screen_t0 = self.now;
    }
    /// Staggered entrance (0..1) for list/grid item `i` on the current screen.
    pub fn stagger(&self, i: usize) -> f32 {
        if self.prefs.reduced_motion {
            return 1.0;
        }
        // a ripple, not a queue: the first dozen start 15 ms apart and the whole list stands after a third of a second
        let t = ((self.now - self.screen_t0) as f32 - i.min(12) as f32 * 0.015) / (crate::style::MOTION * 1.2);
        crate::style::ease_out(t)
    }

    /// Every couple of seconds, look for the catalog the nightly ingest rewrites: when it is newer than the copy
    /// in memory, a worker reads the data and the library, and the screens change over when it is done.
    fn poll_nightly(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.fresh {
            match rx.try_recv() {
                Ok(f) => {
                    self.fresh = None;
                    self.take_fresh(ctx, f);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.fresh = None,
                Err(_) => return,
            }
        }
        if self.now - self.last_data_poll < 2.0 {
            return;
        }
        self.last_data_poll = self.now;
        if self.data.catalog_changed() {
            self.load_fresh(ctx, true);
        }
    }

    /// Reads the league data and the match library again on a worker thread.
    pub(crate) fn load_fresh(&mut self, ctx: &egui::Context, say: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let (store, dir, ctx) = (self.data.store.clone(), self.lib.matches_dir(), ctx.clone());
        self.fresh = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(Fresh { dir: store.dir.clone(), data: data::SeasonData::read(&store), entries: library::Library::read_dir(&dir), say });
            ctx.request_repaint();
        });
    }

    fn take_fresh(&mut self, ctx: &egui::Context, f: Fresh) {
        // the source was switched while the worker read the other one
        if f.dir != self.data.store.dir {
            return;
        }
        self.data.take(f.data);
        self.relist(|lib| lib.entries = f.entries);
        if f.say && !self.data.task.lock().unwrap().running {
            let have = self.data.count_line().unwrap_or_else(|| "no matches".into());
            self.toast(ctx, &format!("League data updated: {have}"));
        }
        ctx.request_repaint();
    }

    /// Reload the data and the library at once when catalog.json changed on disk; false when nothing changed.
    pub fn watch_data_now(&mut self, ctx: &egui::Context) -> bool {
        if !self.data.catalog_changed() {
            return false;
        }
        let f = Fresh { dir: self.data.store.dir.clone(), data: data::SeasonData::read(&self.data.store), entries: library::Library::read_dir(&self.lib.matches_dir()), say: true };
        self.take_fresh(ctx, f);
        true
    }

    /// Changes the list of built matches and moves everything that points into it along: the open screens, the
    /// comparison and the search hits name a match by its place in the list, and the list is sorted by build time.
    pub(crate) fn relist(&mut self, change: impl FnOnce(&mut library::Library)) {
        let ids: Vec<String> = self.lib.entries.iter().map(|e| e.s.id.clone()).collect();
        change(&mut self.lib);
        let place: std::collections::HashMap<&str, usize> = self.lib.entries.iter().enumerate().map(|(i, e)| (e.s.id.as_str(), i)).collect();
        let to = |m: usize| ids.get(m).and_then(|id| place.get(id.as_str()).copied());
        // the armed "Delete for good" stays with its own match
        self.confirm_delete = self.confirm_delete.and_then(to);
        self.stack.retain_mut(|s| match s {
            Screen::Hub(m) | Screen::Report(m) | Screen::Players(m) | Screen::Viewer { m, .. } | Screen::Player { m, .. } => match to(*m) {
                Some(i) => {
                    *m = i;
                    true
                }
                None => false,
            },
            _ => true,
        });
        if self.stack.is_empty() {
            self.stack.push(Screen::Home);
        }
        let c = &mut self.compare;
        for side in [&mut c.left, &mut c.right] {
            *side = side.and_then(|(m, s)| to(m).map(|m| (m, s)));
        }
        for side in [&mut c.pl_left, &mut c.pl_right] {
            *side = side.and_then(|(m, id)| if m == screens::SCOUT_KEY { Some((m, id)) } else { to(m).map(|m| (m, id)) });
        }
        if c.left.is_none() || c.right.is_none() {
            c.ran = false;
        }
        self.finder.asked = None;
        self.report_cache = None;
        self.manifest_cache = None;
    }

    /// Space between a page and the window: one step wider where there is no sidebar.
    pub fn page(&self) -> egui::Margin {
        egui::Margin::symmetric(if self.class == layout::Class::Compact { 16 } else { 12 }, 4)
    }

    pub fn toast(&mut self, ctx: &egui::Context, msg: &str) {
        self.toast = Some((msg.to_string(), ctx.input(|i| i.time) + 3.5));
    }
    pub fn board_path(&self, m: usize, board: &str) -> PathBuf {
        self.lib.entries[m].dir.join("boards").join(format!("{board}.svg"))
    }

    /// Interface size for this window: the Settings choice, else what the window size asks for.
    #[cfg(not(target_os = "android"))]
    fn apply_ui_scale(&self, ctx: &egui::Context) {
        // the window in logical pixels, whatever the current zoom
        let size = ctx.content_rect().size() * ctx.zoom_factor();
        let k = if self.prefs.ui_scale == 0 { layout::auto_scale(size.x, size.y) } else { self.prefs.ui_scale as f32 / 100.0 };
        if (ctx.zoom_factor() - k).abs() > 1e-3 {
            ctx.set_zoom_factor(k);
        }
    }

    /// Takes new portraits onto the screen, and looks for the missing ones once per start and per new catalog,
    /// after the crests, so Transfermarkt only ever sees one request at a time.
    fn poll_portraits(&mut self, ctx: &egui::Context) {
        let running = {
            let mut st = self.portrait_job.lock().unwrap();
            if let Some(ix) = st.fresh.take() {
                self.faces = ix;
                self.raster.forget_faces();
            }
            st.running
        };
        if !self.auto_crests || running || !self.prefs.portraits || self.crest_job.lock().unwrap().running {
            return;
        }
        // a new catalog or a newly built match brings new players
        let now = format!("{}/{}", self.data.catalog.as_ref().map(|c| c.generated_at.as_str()).unwrap_or(""), self.lib.entries.len());
        if self.portraits_for.as_ref() != Some(&now) {
            self.portraits_for = Some(now);
            portrait_fetch::spawn(&self.root, portrait_fetch::wanted(self.data.index.as_deref(), &self.lib.entries), &self.portrait_job, ctx);
        }
    }

    /// Takes finished crests onto the screen, and fetches the missing ones once per start and per new catalog.
    fn poll_crests(&mut self, ctx: &egui::Context) {
        let running = {
            let mut st = self.crest_job.lock().unwrap();
            if std::mem::take(&mut st.finished) {
                self.raster.forget_crests();
            }
            st.running
        };
        if !self.auto_crests || running {
            return;
        }
        let Some(now) = self.data.catalog.as_ref().map(|c| &c.generated_at) else { return };
        if self.crests_for.as_ref() != Some(now) {
            self.crests_for = Some(now.clone());
            crest_fetch::spawn(&self.root, &self.data.mode, &self.crest_job, ctx);
        }
    }

    /// Draw one frame for the current screen into `ui` (shared by eframe and tests).
    #[allow(deprecated)]
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        self.raster.poll(&ctx);
        self.poll_nightly(&ctx);
        if !self.prefs.reduced_motion && self.now - self.screen_t0 < 1.0 {
            ctx.request_repaint();
        }
        let scr = self.screen();
        if scr != Screen::Creator || ui.input(|i| i.viewport().close_requested()) {
            self.creator_flush();
        }
        let global = match self.prefs.theme.as_str() {
            "dark" => true,
            "light" | "print" => false,
            _ => true,
        };
        let key = match scr {
            Screen::Home => "home",
            Screen::Matches => "matches",
            Screen::Report(_) => "report",
            Screen::Settings => "settings",
            _ => "",
        };
        let force = match self.prefs.screen_theme.get(key).map(|s| s.as_str()) {
            Some("dark") => true,
            Some("light") => false,
            _ => global,
        };
        style::set_force_dark(force);
        style::set_still(self.prefs.reduced_motion);
        self.poll_system(&ctx);
        self.poll_data(&ctx);
        self.poll_crests(&ctx);
        self.poll_portraits(&ctx);
        style::set_text_scale(if self.prefs.text_scale == 0 { self.sys_text_scale } else { self.prefs.text_scale });
        self.exclusion = None;
        let dark = scr.dark() || force;
        // the sizes follow the window too: a phone that is turned, or a window dragged narrow
        let touch = layout::class_of(ctx.viewport_rect().width()) == layout::Class::Compact;
        let look = Some((dark, touch, style::text_scale_pct()));
        if self.last_dark != look {
            style::apply_visuals(&ctx, dark);
            self.last_dark = look;
        }
        // Cmd or Ctrl + Shift + F opens Fantasy
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::F)) && scr != Screen::Fantasy {
            self.tab(Screen::Fantasy);
        }
        // Ctrl or Cmd K finds anything; Ctrl or Cmd and a number opens that line of the menu
        // (AltGr counts as Ctrl and Alt on Windows, and types characters: anything with Alt is left alone)
        let alt = ctx.input(|i| i.modifiers.alt);
        if !alt && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) && self.prefs.onboarded {
            if self.finder.open { self.finder.open = false } else { self.open_search() }
        }
        let keys = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9, egui::Key::Num0];
        let menu = [Screen::Home, Screen::Matches, Screen::Bvb, Screen::Scout, Screen::Fantasy, Screen::Table, Screen::Compare, Screen::Designer, Screen::Creator, Screen::Settings];
        if let Some(i) = keys.iter().position(|k| !alt && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, *k))) {
            if self.prefs.onboarded && scr != menu[i] && !(phone() && menu[i].computer_only()) {
                self.finder.open = false;
                self.tab(menu[i].clone());
            }
        }
        // Android back button / desktop Escape
        // Escape first leaves a text field or closes an open list; only then does it go back
        let busy = self.typing || egui::Popup::is_any_open(&ctx);
        self.typing = ctx.egui_wants_keyboard_input();
        if !self.finder.open && ctx.input(|i| i.key_pressed(egui::Key::BrowserBack) || (!busy && i.key_pressed(egui::Key::Escape)) || i.pointer.button_pressed(egui::PointerButton::Extra1) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft))) && self.stack.len() > 1 {
            self.back();
        }
        // finished builds
        let (done, err) = {
            let mut g = self.build.lock().unwrap();
            (g.done.take(), g.error.take())
        };
        if let Some(id) = done {
            // pictures of an older build of the same match go
            if self.lib.entries.iter().any(|e| e.s.id == id) {
                self.raster.clear();
                self.scenes.clear();
                self.series_scenes.clear();
            }
            self.relist(|lib| lib.add(&id));
            self.build_error = None;
            // the match opens where its progress was being watched; anyone who went on to something else stays there
            let waiting = match self.screen() {
                Screen::Opening(x) => x == id,
                Screen::Home | Screen::Matches | Screen::Onboarding => self.open_on_done && self.opening.is_none(),
                _ => false,
            };
            self.stack.retain(|s| !matches!(s, Screen::Opening(_)));
            if self.stack.is_empty() {
                self.stack.push(Screen::Home);
            }
            if let Some(i) = self.lib.entries.iter().position(|e| e.s.id == id) {
                if waiting {
                    self.push(Screen::Hub(i));
                } else if self.open_on_done {
                    let s = &self.lib.entries[i].s;
                    let msg = format!("{} – {} is ready", s.home, s.away);
                    self.toast(&ctx, &msg);
                }
            }
            self.opening = None;
        }
        if let Some(e) = err {
            if e.trim_end().ends_with("Cancelled") {
                // the person pressed Cancel: not a failure, no banner
                self.toast(&ctx, "Cancelled");
                if matches!(self.screen(), Screen::Opening(_)) {
                    self.opening = None;
                    self.build_error = None;
                    self.back();
                }
            } else if matches!(self.screen(), Screen::Opening(_)) {
                // keep the door open: the viewer shows what went wrong and offers Retry
                self.build_error = Some(e.to_string());
                self.toast(&ctx, "The report could not be built");
            } else {
                self.failed = Some((self.input.clone(), e.to_string()));
                self.toast(&ctx, &format!("Build failed: {e}"));
            }
        }
        // a finished build may have moved the match of this screen in the list, or opened another screen
        let scr = self.screen();
        let bg = if dark { style::BG_BASE } else { style::LIGHT_BASE };
        let safe = self.safe_rect(&ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg).inner_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 0 })).show(ui, |ui| {
            let full = ui.max_rect();
            if dark {
                style::backdrop(ui, full);
            }
            let mut inner = full.intersect(safe);
            // the window decides the layout: a MacBook window gets the sidebar and wide pages, a phone the column
            let class = layout::class_of(inner.width());
            if (class == layout::Class::Compact) != (self.class == layout::Class::Compact) {
                // the phone and the desktop layout of a board number their marks differently
                self.viewer.selected = None;
            }
            self.class = class;
            let class = self.class;
            if class.sidebar() {
                let side = egui::Rect::from_min_max(inner.min, egui::pos2(inner.left() + class.sidebar_w(), inner.bottom()));
                self.sidebar(ui, side, &scr, dark);
                let mut c = egui::Rect::from_min_max(egui::pos2(side.right() + class.pad(), inner.top() + 8.0), egui::pos2(inner.right() - class.pad(), inner.bottom()));
                if c.width() > class.max_content() {
                    let pad = (c.width() - class.max_content()) / 2.0;
                    c = egui::Rect::from_min_max(egui::pos2(c.left() + pad, c.top()), egui::pos2(c.right() - pad, c.bottom()));
                }
                inner = c;
            } else {
                let top_level = matches!(scr, Screen::Home | Screen::Matches | Screen::Bvb | Screen::Fantasy | Screen::Table | Screen::Compare | Screen::Settings);
                if top_level {
                    let nav = egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - 80.0), inner.max);
                    inner.max.y = nav.top();
                    self.bottom_nav(ui, nav, &scr, dark);
                }
            }
            // the new screen arrives: a short fade with a few points of travel in the direction of the move
            let a = self.arrived();
            let shift = if self.nav_dir == 0.0 { egui::vec2(0.0, 10.0) } else { egui::vec2(22.0 * self.nav_dir, 0.0) } * (1.0 - a);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner.translate(shift)));
            child.multiply_opacity(a);
            match scr {
                Screen::Onboarding => self.onboarding(&mut child),
                Screen::Home => self.home(&mut child),
                Screen::Matches => self.matches(&mut child),
                Screen::Hub(m) => self.hub(&mut child, m),
                Screen::Opening(id) => self.opening(&mut child, &id),
                Screen::Viewer { m, board } => self.board_viewer(&mut child, m, &board),
                Screen::Report(m) => self.report(&mut child, m),
                Screen::Players(m) => self.players(&mut child, m),
                Screen::Player { m, id } => self.player(&mut child, m, id),
                Screen::Scout => self.scout_screen(&mut child),
                Screen::ScoutPlayer(id) => self.scout_player(&mut child, id),
                Screen::Table => self.table_screen(&mut child),
                Screen::Fantasy => self.fantasy_screen(&mut child),
                Screen::Bvb => self.bvb_screen(&mut child),
                Screen::Team { league, team } => self.team_screen(&mut child, &league, &team),
                Screen::Compare => self.compare_screen(&mut child),
                Screen::Designer => self.designer_screen(&mut child),
                Screen::Creator => self.creator_screen(&mut child),
                Screen::Settings => self.settings(&mut child),
            }
        });
        self.search_panel(&ctx);
        // toast
        if let Some((msg, until)) = self.toast.clone() {
            if ctx.input(|i| i.time) < until {
                let bar = if self.screen() == Screen::Fantasy { self.fantasy.bar } else { 0.0 };
                egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -bar + if self.class == layout::Class::Compact { safe.bottom() - ctx.content_rect().bottom() - 96.0 } else { -32.0 }]).show(&ctx, |ui| {
                    egui::Frame::new().fill(style::BG_CONTROL).stroke(egui::Stroke::new(1.0, style::ACCENT)).corner_radius(style::PILL_RADIUS).inner_margin(egui::Margin::symmetric(18, 12)).show(ui, |ui| {
                        ui.set_max_width((ui.ctx().content_rect().width() - 68.0).min(360.0));
                        ui.label(egui::RichText::new(msg).color(style::TEXT_PRIMARY));
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            } else {
                self.toast = None;
            }
        }
        if self.raster.is_pending() || self.build.lock().unwrap().running {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        self.soft_keyboard(&ctx);
        self.apply_gesture_exclusion(&ctx);
    }

    /// Drawable area: the window minus system bars. Android reports the content rect in pixels;
    /// when it claims the full window (edge-to-edge) fixed minimum insets keep the UI clear of
    /// the status bar and the navigation bar.
    #[allow(unused_variables)]
    fn safe_rect(&self, ctx: &egui::Context) -> egui::Rect {
        let full = ctx.content_rect();
        #[cfg(target_os = "android")]
        {
            let ppp = ctx.pixels_per_point().max(0.5);
            let mut top = 0.0f32;
            let mut bottom = 0.0f32;
            let mut left = 0.0f32;
            let mut right = 0.0f32;
            if let Some(a) = &self.android {
                let r = a.content_rect();
                if r.right > r.left && r.bottom > r.top {
                    top = r.top as f32 / ppp;
                    bottom = (full.bottom() - r.bottom as f32 / ppp).max(0.0);
                    left = r.left as f32 / ppp;
                    right = (full.right() - r.right as f32 / ppp).max(0.0);
                }
            }
            // landscape cutouts and side navigation bars come in as left/right insets
            return egui::Rect::from_min_max(egui::pos2(full.left() + left, full.top() + top.max(36.0)), egui::pos2(full.right() - right, full.bottom() - bottom.max(44.0).max(self.ime_bottom)));
        }
        #[cfg(not(target_os = "android"))]
        full
    }

    /// System font scale (every 2 s, so a change in Android settings applies on return) and the
    /// keyboard inset (every frame while the keyboard is up).
    #[allow(unused_variables)]
    fn poll_system(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "android")]
        if let Some(a) = &self.android {
            if self.now - self.last_sys_poll > 2.0 {
                self.last_sys_poll = self.now;
                if let Some(fs) = android_bridge::font_scale(a) {
                    self.sys_text_scale = ((fs * 100.0).round() as u32).clamp(100, 160);
                }
            }
            self.ime_bottom = if self.kb_shown { android_bridge::bottom_obscured_px(a).map(|px| px as f32 / ctx.pixels_per_point().max(0.5)).unwrap_or(0.0) } else { 0.0 };
        }
    }

    /// Shield the left and right edges of an interactive board from the edge-back gesture
    /// (Android caps exclusion at 200dp of height per edge).
    #[allow(unused_variables)]
    fn apply_gesture_exclusion(&mut self, ctx: &egui::Context) {
        if self.exclusion == self.applied_exclusion {
            return;
        }
        self.applied_exclusion = self.exclusion;
        #[cfg(target_os = "android")]
        if let Some(a) = &self.android {
            let ppp = ctx.pixels_per_point();
            let rects: Vec<[i32; 4]> = match self.exclusion {
                Some(r) => {
                    let mid = r.center().y;
                    let (top, bot) = (((mid - 100.0).max(r.top()) * ppp) as i32, ((mid + 100.0).min(r.bottom()) * ppp) as i32);
                    vec![[(r.left() * ppp) as i32, top, ((r.left() + 32.0) * ppp) as i32, bot], [((r.right() - 32.0) * ppp) as i32, top, (r.right() * ppp) as i32, bot]]
                }
                None => vec![],
            };
            let _ = android_bridge::set_gesture_exclusion(a, &rects);
        }
    }

    /// Clipboard text on Android (JNI); `None` on desktop, where Ctrl+V reaches the text fields directly.
    /// The built-in browser (Android WebView) as a page fetcher for challenge-protected pages.
    /// `None` on desktop, where the relay or a saved page covers that case.
    pub fn browser(&self) -> Option<matchhub::sources::whoscored::Browser> {
        #[cfg(target_os = "android")]
        {
            let app = self.android.clone()?;
            let f: matchhub::sources::whoscored::PageFetcher = std::sync::Arc::new(move |url: &str, progress: &mut dyn FnMut(&str)| {
                let mut page = android_bridge::WebPage::new(&app).map_err(|e| anyhow::anyhow!("{e}"))?;
                let data = matchhub::harvest::match_data_any(&mut page, url, &mut false, &mut |s| {
                    if !s.is_empty() {
                        progress(s);
                    }
                    !matchhub::cancel::requested()
                })?;
                let data = data.ok_or_else(|| anyhow::anyhow!("The page has no match data: the match may not have been played yet"))?;
                // the loader takes a page: hand it the part that matters
                Ok(format!("<script>matchCentreData: {data}</script>"))
            });
            Some(matchhub::sources::whoscored::Browser(f))
        }
        #[cfg(not(target_os = "android"))]
        None
    }

    /// The GitHub relay for a single link. The phone scrapes by itself and asks nobody unless a token was entered.
    pub fn relay(&self) -> Option<matchhub::sources::whoscored::Relay> {
        self.prefs.relay().filter(|r| !phone() || r.token.is_some())
    }

    #[allow(unused_variables)]
    pub fn clipboard_text(&self) -> Option<String> {
        #[cfg(target_os = "android")]
        return self.android.as_ref().and_then(android_bridge::get_clipboard_text);
        #[cfg(not(target_os = "android"))]
        None
    }

    #[allow(unused_variables)]
    fn soft_keyboard(&mut self, ctx: &egui::Context) {
        let wants = ctx.egui_wants_keyboard_input();
        if wants != self.kb_shown {
            self.kb_shown = wants;
            #[cfg(target_os = "android")]
            if let Some(a) = &self.android {
                if wants {
                    a.show_soft_input(true);
                } else {
                    a.hide_soft_input(true);
                }
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(not(target_os = "android"))]
        self.apply_ui_scale(ui.ctx());
        self.frame(ui);
    }

    /// egui lets a finger scroll only once it has seen a touch, so the first swipe after every start went nowhere: a phone
    /// says at once that it has a touch screen.
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if phone() && !ctx.input(|i| i.has_touch_screen()) {
            input.events.push(egui::Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(0), phase: egui::TouchPhase::Cancel, pos: egui::Pos2::ZERO, force: None });
        }
    }
}

pub const DEFAULT_OVERRIDES: &str = r##"# Theme overrides, keyed by team name or source id (e.g. "ws:13").
# Every other team resolves through FotMob / SofaScore / crest colours.
#
# [teams."Arsenal"]
# primary = "#EF0107"
# secondary = "#063672"
# short_name = "Arsenal"
#
# [teams."Borussia Dortmund"]
# primary = "#FDE100"
# short_name = "Dortmund"

[teams."Spain"]
primary = "#C60B1E"
secondary = "#FFC400"

[teams."England"]
primary = "#F5F5F5"
secondary = "#1D3B8B"
"##;

pub fn native_options() -> eframe::NativeOptions {
    #[cfg(target_os = "android")]
    let size = [412.0, 915.0];
    // a MacBook window: 1280 x 820 points fits every MacBook screen at its default scaling (the smallest is
    // 1280 x 800 with the menu bar and dock), resizes freely, and never gets smaller than a phone
    #[cfg(not(target_os = "android"))]
    let size = [1280.0, 780.0];
    #[allow(unused_mut)]
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([320.0, 560.0]).with_title("Data Hub").with_maximized(cfg!(target_os = "windows"));
    // the title bar and taskbar icon; a Mac takes it from the bundle
    #[cfg(target_os = "windows")]
    {
        let img = brand::window_icon();
        viewport = viewport.with_icon(egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() });
    }
    eframe::NativeOptions { viewport, ..Default::default() }
}

/// Where the data lives on a computer: `DATAHUB_DIR`, else the platform's application-data folder
/// (`~/Library/Application Support/Data Hub` on a Mac), else `./datahub_data`.
pub fn default_data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("DATAHUB_DIR") {
        return PathBuf::from(d);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if cfg!(target_os = "macos") {
            return home.join("Library").join("Application Support").join("Data Hub");
        }
    }
    if cfg!(target_os = "windows") {
        if let Some(app) = std::env::var_os("APPDATA") {
            return PathBuf::from(app).join("Data Hub");
        }
    }
    PathBuf::from("datahub_data")
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("datahub"));
    // stderr goes nowhere on a phone; the system log is where a panic can be read
    std::panic::set_hook(Box::new(|p| log::error!("{p}\n{}", std::backtrace::Backtrace::force_capture())));
    let root = app.internal_data_path().unwrap_or_else(|| PathBuf::from("/data/local/tmp/datahub"));
    let mut opts = native_options();
    opts.android_app = Some(app.clone());
    let _ = eframe::run_native(
        "Data Hub",
        opts,
        Box::new(move |cc| {
            let mut a = App::new(&cc.egui_ctx, root);
            a.android = Some(app);
            a.auto_crests = true;
            a.gl_stage = cc.gl.is_some();
            App::warm_up();
            a.repair_phone_data();
            Ok(Box::new(a))
        }),
    );
}
