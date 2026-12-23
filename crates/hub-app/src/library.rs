//! On-device library of built matches: build jobs, persistence, summaries.

use anyhow::{Context, Result};
use matchhub::model::Side;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardMeta {
    pub id: String,
    pub title: String,
    pub section: String,
    pub how: String,
    pub width: f64,
    pub height: f64,
    /// Feeds this board draws on, e.g. ["whoscored", "sofascore"].
    #[serde(default)]
    pub sources: Vec<String>,
    /// No data for this board: the hub hides it instead of showing zeros.
    #[serde(default)]
    pub empty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerMeta {
    pub id: u64,
    pub name: String,
    pub short: String,
    pub side: usize,
    pub role: String,
    pub shirt: u32,
    pub minutes: f64,
    pub touches: usize,
    pub shots: usize,
    pub goals: usize,
    pub xg: f64,
    pub xa: f64,
    pub vaep: f64,
    pub board: String,
    /// Event-derived figures for the player comparison; absent in summaries built before they existed.
    #[serde(default)]
    pub extra: Option<PlayerExtra>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerExtra {
    pub passes: usize,
    pub pass_pct: f64,
    pub prog_passes: usize,
    pub line_breaks: usize,
    pub xgchain: f64,
    pub box_entries: usize,
    pub ft_receptions: usize,
    pub take_ons_won: usize,
    pub positive_xt: f64,
    pub recoveries: usize,
    pub aerials_won: usize,
    pub aerials: usize,
    pub def_actions: usize,
    pub key_passes: usize,
}

impl TeamCompare {
    /// PPDA by definition; a summary built before the variants were stored answers for the one it was built with.
    pub fn ppda_for(&self, v: matchhub::derive::metrics::PpdaVariant) -> Option<f64> {
        self.ppda_v[v.idx()].or(if v == matchhub::derive::metrics::PpdaVariant::Standard && self.ppda_v == [None, None] { self.ppda } else { None })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeamCompare {
    pub name: String,
    pub goals: usize,
    /// Headline xG: the source's own total when every shot carries one, else our model.
    pub xg: f64,
    /// Our model's total, always present, so a row can show it beside the headline.
    #[serde(default)]
    pub xg_model: f64,
    /// "SofaScore" when the headline is a source's number, empty when it is ours.
    #[serde(default)]
    pub xg_from: String,
    pub npxg: f64,
    pub xgot: f64,
    pub shots: usize,
    pub big_chances: usize,
    pub pass_xt: f64,
    pub progressive: usize,
    pub line_breaking: (usize, usize),
    pub box_entries: usize,
    pub box_entries_shot: usize,
    pub field_tilt: f64,
    pub possession: f64,
    pub ppda: Option<f64>,
    /// PPDA by definition, `PpdaVariant::idx` order (Standard, Hudl): lets the setting change the numbers without a rebuild
    #[serde(default)]
    pub ppda_v: [Option<f64>; 2],
    pub tackles: usize,
    pub interceptions: usize,
    pub blocks: usize,
    pub clearances: usize,
    pub recoveries: usize,
    pub regains: usize,
    pub high_regains: usize,
    pub fouls: usize,
    pub aerials: (usize, usize),
    pub transitions: usize,
    pub counterpress: (usize, usize),
}

impl Summary {
    /// PPDA of a side under a definition (0 home, 1 away); an older summary answers for the one it was built with.
    pub fn ppda_for(&self, v: matchhub::derive::metrics::PpdaVariant, side: usize) -> Option<f64> {
        self.ppda_v[v.idx()][side].or(if self.ppda_v == [[None; 2]; 2] && (self.ppda_variant.is_empty() || self.ppda_variant == v.key()) { self.ppda[side] } else { None })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub id: String,
    pub source: String,
    #[serde(deserialize_with = "matchhub::entities::de_name")]
    pub home: String,
    #[serde(deserialize_with = "matchhub::entities::de_name")]
    pub away: String,
    #[serde(deserialize_with = "matchhub::entities::de_name")]
    pub home_short: String,
    #[serde(deserialize_with = "matchhub::entities::de_name")]
    pub away_short: String,
    pub score: [u32; 2],
    pub competition: String,
    pub season: String,
    pub date: String,
    pub colours: [String; 2],
    pub muted: [String; 2],
    pub on_primary: [String; 2],
    pub headline: String,
    pub npxg: [f64; 2],
    /// Whose xG the chips are: "SofaScore" when the shots come from a source with its own model.
    #[serde(default)]
    pub xg_from: String,
    pub ppda: [Option<f64>; 2],
    /// [variant][side]
    #[serde(default)]
    pub ppda_v: [[Option<f64>; 2]; 2],
    /// the PPDA definition the boards of this match were built with (`PpdaVariant::key`)
    #[serde(default)]
    pub ppda_variant: String,
    pub xpts: [f64; 2],
    pub momentum: [Vec<f32>; 2],
    pub goals: Vec<(usize, f32, String)>,
    pub boards: Vec<BoardMeta>,
    pub players: Vec<PlayerMeta>,
    pub teams: [TeamCompare; 2],
    pub built_at: String,
    pub metric_version: String,
    pub fallbacks: Vec<String>,
    pub theme_decisions: Vec<String>,
    pub crest_files: [Option<String>; 2],
    /// Stamp of the packet this report was built from: a newer packet means the report is stale.
    #[serde(default)]
    pub packet_stamp: String,
    /// The boards were saved in the desktop layout too. False on reports built before that: opening one builds it again.
    #[serde(default)]
    pub wide_boards: bool,
}

#[derive(Clone)]
pub struct Entry {
    pub dir: PathBuf,
    pub s: Summary,
}

/// Bump when board colours change: boards are built once and cached, so they keep the colours they were
/// built with. A new stamp moves the built matches aside (`matches.old-palette`, not deleted) so they
/// are built again with the current theme constants.
pub const PALETTE_STAMP: &str = "black-lime-1";

pub fn migrate_palette(root: &Path) {
    let stamp = root.join("palette.stamp");
    if std::fs::read_to_string(&stamp).map(|s| s.trim() == PALETTE_STAMP).unwrap_or(false) {
        return;
    }
    let matches = root.join("matches");
    if matches.exists() {
        let old = root.join("matches.old-palette");
        let _ = std::fs::remove_dir_all(&old);
        let _ = std::fs::rename(&matches, &old);
    }
    let _ = std::fs::create_dir_all(root);
    let _ = std::fs::write(&stamp, PALETTE_STAMP);
}

/// The match itself, saved beside its report: the hub draws its pitches, its chart and the goal replays from it.
pub const PACKET_FILE: &str = "packet.json.gz";

pub struct Library {
    pub root: PathBuf,
    /// shared, immutable match summaries: screens take cheap `Arc` handles, never deep copies
    pub entries: Vec<std::sync::Arc<Entry>>,
}

impl Library {
    pub fn open(root: &Path) -> Library {
        migrate_palette(root);
        let mut lib = Library { root: root.to_path_buf(), entries: vec![] };
        lib.reload();
        lib
    }
    pub fn matches_dir(&self) -> PathBuf {
        self.root.join("matches")
    }
    pub fn reload(&mut self) {
        self.entries = Self::read_dir(&self.matches_dir());
    }
    /// Takes in one match that was just built, without reading all the others again.
    pub fn add(&mut self, id: &str) {
        let dir = self.matches_dir().join(id.replace(['/', ':'], "_"));
        let s = std::fs::read(dir.join("summary.json")).ok().and_then(|t| serde_json::from_slice::<Summary>(&t).ok());
        match s {
            Some(s) if s.id == id => {
                self.entries.retain(|e| e.s.id != id);
                let at = self.entries.partition_point(|e| e.s.built_at > s.built_at);
                self.entries.insert(at, std::sync::Arc::new(Entry { dir, s }));
            }
            _ => self.reload(),
        }
    }
    /// Every built match under `dir`, the newest build first.
    pub fn read_dir(dir: &Path) -> Vec<std::sync::Arc<Entry>> {
        let mut v = vec![];
        if let Ok(rd) = std::fs::read_dir(dir) {
            for d in rd.flatten() {
                let p = d.path().join("summary.json");
                if let Ok(s) = std::fs::read_to_string(&p) {
                    if let Ok(s) = serde_json::from_str::<Summary>(&s) {
                        v.push(std::sync::Arc::new(Entry { dir: d.path(), s }));
                    }
                }
            }
        }
        v.sort_by(|a, b| b.s.built_at.cmp(&a.s.built_at));
        v
    }
    pub fn delete(&mut self, idx: usize) {
        if let Some(e) = self.entries.get(idx) {
            let _ = std::fs::remove_dir_all(&e.dir);
        }
        self.reload();
    }
}

fn team_compare(a: &matchhub::derive::metrics::Analysis, s: Side) -> TeamCompare {
    let t = a.t(s);
    TeamCompare {
        name: t.name.clone(),
        goals: t.goals + t.own_goals_for,
        xg: t.xg_headline(),
        xg_model: t.xg,
        xg_from: if t.xg_is_source() { t.xg_label().to_string() } else { String::new() },
        npxg: t.npxg_headline(),
        xgot: t.xgot,
        shots: t.shots.len(),
        big_chances: t.clear_chances.len(),
        pass_xt: t.positive_xt,
        progressive: t.progressive_passes,
        line_breaking: t.line_breaking,
        box_entries: t.entries.len(),
        box_entries_shot: t.entries.iter().filter(|e| e.shot_followed).count(),
        field_tilt: t.field_tilt,
        possession: t.possession_pct,
        ppda: t.ppda,
        ppda_v: t.ppda_variants,
        tackles: t.tackles,
        interceptions: t.interceptions,
        blocks: t.blocks,
        clearances: t.clearances,
        recoveries: t.recoveries,
        regains: t.regains_all,
        high_regains: t.high_regains.len(),
        fouls: t.fouls,
        aerials: t.aerials,
        transitions: t.transitions.len(),
        counterpress: t.counterpress,
    }
}

/// Data-driven one-line headline for the match hub.
fn headline(o: &matchhub::BuildOutput) -> String {
    let a = &o.a;
    let lead = if a.t(Side::Home).npxg_headline() >= a.t(Side::Away).npxg_headline() { Side::Home } else { Side::Away };
    let t = a.t(lead);
    let shot_n = t.entries.iter().filter(|e| e.shot_followed).count();
    // a page without a pass stream has no box entries to count: lead with the shots it does carry
    if t.entries.is_empty() {
        let goals = if t.goals == 1 { "1 goal".to_string() } else { format!("{} goals", t.goals) };
        return format!("{} had {} shots, {} on target, {:.2} xG ({}), {goals}", t.name, t.shots.len(), t.on_target, t.xg_headline(), t.xg_label());
    }
    format!("{} got into the box {} times, {} led to a shot", t.name, t.entries.len(), shot_n)
}

#[derive(Clone, Default)]
pub struct BuildState {
    pub running: bool,
    pub step: String,
    /// what the step is doing right now (page fetch, browser, relay wait, ...)
    pub detail: String,
    pub frac: f32,
    pub error: Option<String>,
    pub done: Option<String>,
    /// match id this build belongs to, so the row that started it can show its progress
    pub target: Option<String>,
    pub log: Vec<String>,
}

pub type Shared = Arc<Mutex<BuildState>>;

pub enum Source {
    WhoScored(String),
    Sample,
    /// A match of the league catalog: its packet is downloaded (when not cached) and built offline.
    Packet(Box<PacketJob>),
}

pub struct PacketJob {
    /// None when the packet is already on the device and no repository is configured.
    pub remote: Option<matchhub::catalog::Remote>,
    pub entry: matchhub::catalog::CatalogMatch,
    /// Catalog directory holding this match's packet: the active data mode's store.
    pub store: PathBuf,
}

/// Counts up when a report says something new about the same match: older reports are then built again the next
/// time they are opened. 2: added time as 45+2', own goals named, one colour per side.
const REPORT_REV: u32 = 2;

/// Stamp of a packet file: its size and modification time, enough to notice a re-ingested match.
pub fn packet_stamp(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(m) => {
            let secs = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            format!("{}-{}-r{REPORT_REV}", m.len(), secs)
        }
        Err(_) => String::new(),
    }
}

/// Where a match's built report lives, keyed by the match id.
pub fn report_dir(root: &Path, id: &str) -> PathBuf {
    root.join("matches").join(id.replace(['/', ':'], "_"))
}

/// The packet stamp recorded in a built report, if it carries one.
pub fn report_stamp(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("summary.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(v.get("packet_stamp").and_then(|x| x.as_str()).unwrap_or("").to_string())
}

/// True when the match has no report yet, or its report was built from a different packet.
pub fn needs_build(root: &Path, id: &str, stamp: &str) -> bool {
    match report_stamp(&report_dir(root, id)) {
        None => true,
        Some(s) => s.is_empty() || s != stamp,
    }
}

static SCOUT: std::sync::OnceLock<Mutex<Option<Arc<matchhub::catalog::ScoutIndex>>>> = std::sync::OnceLock::new();

/// The season scouting index every build ranks its player cards against (None until one is cached).
pub fn set_scout(ix: Option<Arc<matchhub::catalog::ScoutIndex>>) {
    *SCOUT.get_or_init(Default::default).lock().unwrap() = ix;
}

static PPDA_VARIANT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The PPDA definition new builds use (the Settings choice); set by the app.
pub fn set_ppda_variant(v: matchhub::derive::metrics::PpdaVariant) {
    PPDA_VARIANT.store(v.idx() as u8, std::sync::atomic::Ordering::Relaxed);
}

fn current_ppda() -> matchhub::derive::metrics::PpdaVariant {
    matchhub::derive::metrics::PpdaVariant::ALL[(PPDA_VARIANT.load(std::sync::atomic::Ordering::Relaxed) as usize).min(1)]
}

fn current_scout() -> Option<Arc<matchhub::catalog::ScoutIndex>> {
    SCOUT.get_or_init(Default::default).lock().unwrap().clone()
}

/// Write the bundled StatsBomb sample (Euro 2024 final) into the data dir.
pub fn ensure_sample(root: &Path) -> Result<PathBuf> {
    use std::io::Read;
    let sb = root.join("statsbomb");
    let files: [(&str, &[u8]); 3] = [
        ("matches/55/282.json", include_bytes!("../assets/sample/matches/55/282.json")),
        ("events/3943043.json.gz", include_bytes!("../assets/sample/events/3943043.json.gz")),
        ("lineups/3943043.json", include_bytes!("../assets/sample/lineups/3943043.json")),
    ];
    for (rel, data) in files {
        let (rel, data): (String, Vec<u8>) = if let Some(r) = rel.strip_suffix(".gz") {
            let mut s = vec![];
            flate2::read::GzDecoder::new(data).read_to_end(&mut s)?;
            (r.to_string(), s)
        } else {
            (rel.to_string(), data.to_vec())
        };
        let p = sb.join(rel);
        if !p.exists() {
            std::fs::create_dir_all(p.parent().unwrap())?;
            std::fs::write(&p, data)?;
        }
    }
    Ok(sb)
}

pub fn build_match(root: &Path, src: Source, online: bool, relay: Option<matchhub::sources::whoscored::Relay>, browser: Option<matchhub::sources::whoscored::Browser>, state: Shared) -> Result<String> {
    let models = matchhub::embedded_models();
    let mut online = online;
    let mut stamp = String::new();
    let input = match src {
        Source::WhoScored(s) => matchhub::Input::WhoScored(s),
        Source::Sample => matchhub::Input::StatsBomb(ensure_sample(root)?, 3943043),
        Source::Packet(job) => {
            let store = matchhub::catalog::CatalogStore::new(&job.store);
            let path = match store.cached_packet(&job.entry) {
                Some(p) => p,
                None => {
                    let Some(remote) = job.remote.as_ref() else {
                        anyhow::bail!(
                            "{} v {} is not downloaded and no repository is set in Settings",
                            job.entry.home,
                            job.entry.away
                        );
                    };
                    {
                        let mut g = state.lock().unwrap();
                        g.step = "download".into();
                        g.detail = format!("{} v {}", job.entry.home, job.entry.away);
                        g.frac = 0.03;
                    }
                    store.packet(remote, &job.entry)?
                }
            };
            stamp = self::packet_stamp(&path);
            // the packet already carries what the nightly job fetched: build without any network
            online = false;
            matchhub::Input::Packet(path)
        }
    };
    let overrides = root.join("theme_overrides.toml");
    let opts = matchhub::BuildOptions {
        cache_dir: root.join("cache"),
        online,
        overrides: overrides.exists().then_some(overrides),
        creator: "Data Hub".into(),
        store_path: Some(root.join("cache").join("team_match.jsonl")),
        logo: None,
        relay,
        browser,
        scout: current_scout(),
        board_colors: matchhub::theme::BoardColorMode::MatchTeamColors,
        ppda_variant: current_ppda(),
    };
    let st = state.clone();
    let mut progress = move |step: &str, f: f32| {
        let mut g = st.lock().unwrap();
        // "ingest: fetching WhoScored" -> step "ingest", detail "fetching WhoScored"
        let (key, detail) = step.split_once(": ").unwrap_or((step, ""));
        g.step = key.to_string();
        g.detail = detail.to_string();
        g.frac = f;
        g.log.push(format!("{step} {:.0}%", f * 100.0));
    };
    let o = matchhub::build(&input, &opts, &models, &mut progress).context("build")?;
    let dir = root.join("matches").join(o.m.id.replace(['/', ':'], "_"));
    let _ = std::fs::remove_dir_all(&dir);
    matchhub::cancel::check()?;
    matchhub::write_output(&o, &dir, false)?;
    std::fs::write(dir.join(PACKET_FILE), matchhub::catalog::encode_packet(&o.m)?)?;
    // actions.json and recap_input.json: what the recap video (video/) renders from
    let scout = current_scout();
    matchhub::recap::write(&o.m, &o.a, &o.theme, scout.as_deref(), &dir)?;
    let mut crest_files: [Option<String>; 2] = [None, None];
    for i in 0..2 {
        if let Some(p) = &o.crest_paths[i] {
            let dst = dir.join(format!("crest_{i}.png"));
            if std::fs::copy(p, &dst).is_ok() {
                crest_files[i] = Some(dst.file_name().unwrap().to_string_lossy().into());
            }
        }
    }
    let side_idx = |s: Side| s.idx();
    let players = o
        .a
        .players
        .iter()
        .map(|p| {
            let sd = p.side.unwrap();
            PlayerMeta {
                id: p.id,
                name: p.name.clone(),
                short: p.short.clone(),
                side: side_idx(sd),
                role: p.role.map(|r| r.label().to_string()).unwrap_or_default(),
                shirt: p.shirt,
                minutes: p.minutes,
                touches: p.touches,
                shots: p.shots,
                goals: p.goals,
                xg: p.xg,
                xa: p.inferred_xa,
                vaep: p.vaep_off + p.vaep_def,
                board: format!("31_player_{}_{}", if sd == Side::Home { "home" } else { "away" }, p.id),
                extra: Some(PlayerExtra {
                    passes: p.passes,
                    pass_pct: if p.passes > 0 { p.passes_completed as f64 / p.passes as f64 } else { 0.0 },
                    prog_passes: p.progressive_passes,
                    line_breaks: p.line_breaks,
                    xgchain: p.xgchain,
                    box_entries: p.box_entries,
                    ft_receptions: p.ft_receptions,
                    take_ons_won: p.take_ons.0,
                    positive_xt: p.positive_xt,
                    recoveries: p.recoveries,
                    aerials_won: p.aerials.0,
                    aerials: p.aerials.1,
                    def_actions: p.def_actions,
                    key_passes: p.key_passes,
                }),
            }
        })
        .collect();
    let goals = o.m.goals_timeline().iter().map(|(s, e)| (s.idx(), (e.t / 60.0) as f32, format!("{}{} {}", o.m.player_name(e.side, e.player), if e.side != *s { " (own goal)" } else { "" }, e.label_minute()))).collect();
    let s = Summary {
        id: o.m.id.clone(),
        source: o.m.source.clone(),
        home: o.m.teams[0].name.clone(),
        away: o.m.teams[1].name.clone(),
        home_short: o.m.teams[0].short_name.clone(),
        away_short: o.m.teams[1].short_name.clone(),
        score: [o.m.teams[0].score, o.m.teams[1].score],
        competition: o.m.competition.clone(),
        season: o.m.season.clone(),
        date: o.m.date.clone(),
        colours: [o.theme.home.primary.clone(), o.theme.away.primary.clone()],
        muted: [o.theme.home.muted.clone(), o.theme.away.muted.clone()],
        on_primary: [o.theme.home.on_primary.clone(), o.theme.away.on_primary.clone()],
        headline: headline(&o),
        npxg: [o.a.t(Side::Home).npxg_headline(), o.a.t(Side::Away).npxg_headline()],
        xg_from: if o.a.t(Side::Home).xg_is_source() { o.a.t(Side::Home).xg_label().to_string() } else { String::new() },
        ppda: [o.a.t(Side::Home).ppda, o.a.t(Side::Away).ppda],
        ppda_v: [[o.a.t(Side::Home).ppda_variants[0], o.a.t(Side::Away).ppda_variants[0]], [o.a.t(Side::Home).ppda_variants[1], o.a.t(Side::Away).ppda_variants[1]]],
        ppda_variant: o.a.ppda_variant.key().to_string(),
        xpts: [o.a.win.xpts_home, o.a.win.xpts_away],
        momentum: [o.a.momentum.home.iter().map(|v| *v as f32).collect(), o.a.momentum.away.iter().map(|v| *v as f32).collect()],
        goals,
        boards: o.boards.iter().map(|b| BoardMeta { id: b.id.clone(), title: b.title.clone(), section: b.section.clone(), how: b.how.clone(), width: b.width, height: b.height, sources: b.sources.clone(), empty: b.empty }).collect(),
        players,
        teams: [team_compare(&o.a, Side::Home), team_compare(&o.a, Side::Away)],
        built_at: chrono::Utc::now().to_rfc3339(),
        metric_version: matchhub::METRIC_VERSION.into(),
        fallbacks: o.manifest.fallbacks.clone(),
        theme_decisions: o.theme.decisions.clone(),
        crest_files,
        packet_stamp: stamp,
        wide_boards: true,
    };
    std::fs::write(dir.join("summary.json"), serde_json::to_string(&s)?)?;
    {
        let mut g = state.lock().unwrap();
        g.step = "done".into();
        g.detail.clear();
        g.frac = 1.0;
    }
    Ok(s.id)
}

pub fn spawn_build(root: PathBuf, src: Source, online: bool, relay: Option<matchhub::sources::whoscored::Relay>, browser: Option<matchhub::sources::whoscored::Browser>, state: Shared, ctx: egui::Context) {
    let target = match &src {
        Source::Packet(j) => Some(j.entry.id.clone()),
        Source::WhoScored(s) => Some(s.clone()),
        Source::Sample => None,
    };
    {
        let mut g = state.lock().unwrap();
        *g = BuildState { running: true, step: "queued".into(), target, ..Default::default() };
    }
    matchhub::cancel::reset();
    std::thread::spawn(move || {
        let r = build_match(&root, src, online, relay, browser, state.clone());
        let mut g = state.lock().unwrap();
        g.running = false;
        match r {
            Ok(id) => g.done = Some(id),
            Err(e) => g.error = Some(format!("{e:#}")),
        }
        ctx.request_repaint();
    });
}

/// `dir_size` without the wait: measured on a worker at most every ten seconds, the last figure until then.
pub fn dir_size_soon(p: &Path) -> u64 {
    type Sizes = std::collections::HashMap<PathBuf, (std::time::Instant, u64)>;
    static SIZES: std::sync::LazyLock<Mutex<Sizes>> = std::sync::LazyLock::new(Default::default);
    let mut g = SIZES.lock().unwrap();
    let last = g.get(p).copied();
    if last.is_none_or(|(at, _)| at.elapsed().as_secs() >= 10) {
        g.insert(p.to_path_buf(), (std::time::Instant::now(), last.map(|l| l.1).unwrap_or(0)));
        let p = p.to_path_buf();
        std::thread::spawn(move || {
            let n = dir_size(&p);
            SIZES.lock().unwrap().insert(p, (std::time::Instant::now(), n));
        });
    }
    last.map(|l| l.1).unwrap_or(0)
}

pub fn dir_size(p: &Path) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let m = e.metadata();
            if let Ok(m) = m {
                if m.is_dir() {
                    n += dir_size(&e.path());
                } else {
                    n += m.len();
                }
            }
        }
    }
    n
}

#[cfg(test)]
mod build_click_tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("datahub_click_{}_{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn missing_report_needs_a_build() {
        let root = temp("missing");
        assert!(needs_build(&root, "ws-1", "100-1"));
        assert!(!report_dir(&root, "ws-1").exists(), "checking must not create the report");
    }

    #[test]
    fn cached_report_opens_without_a_build() {
        let root = temp("cached");
        let dir = report_dir(&root, "ws-1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("summary.json"), r#"{"packet_stamp":"100-1"}"#).unwrap();
        assert!(!needs_build(&root, "ws-1", "100-1"));
    }

    #[test]
    fn a_newer_packet_invalidates_the_report() {
        let root = temp("stale");
        let dir = report_dir(&root, "ws-1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("summary.json"), r#"{"packet_stamp":"100-1"}"#).unwrap();
        assert!(needs_build(&root, "ws-1", "120-2"), "a re-ingested packet rebuilds the boards");
    }

    #[test]
    fn a_failing_build_keeps_a_readable_reason_and_no_report() {
        let root = temp("failed");
        let e = build_match(
            &root,
            Source::WhoScored("/nonexistent/whoscored-page.html".into()),
            false,
            None,
            None,
            Shared::default(),
        )
        .unwrap_err()
        .to_string();
        assert!(!e.trim().is_empty(), "the viewer needs something to show");
        assert!(
            !root.join("matches").read_dir().map(|mut d| d.next().is_some()).unwrap_or(false),
            "a failed build must leave no half-written report"
        );
    }
}

#[cfg(test)]
mod palette_stamp_tests {
    use super::*;
    #[test]
    fn stale_boards_move_aside_once() {
        let d = std::env::temp_dir().join(format!("datahub_stamp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("matches").join("m1")).unwrap();
        migrate_palette(&d);
        assert!(!d.join("matches").exists() && d.join("matches.old-palette").join("m1").exists());
        std::fs::create_dir_all(d.join("matches")).unwrap();
        migrate_palette(&d);
        assert!(d.join("matches").exists(), "second run must leave matches alone");
        let _ = std::fs::remove_dir_all(&d);
    }
}
