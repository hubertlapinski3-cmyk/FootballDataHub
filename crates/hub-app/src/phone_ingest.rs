//! The phone does its own scraping: `matchhub::harvest` walks WhoScored in the phone's browser engine
//! (`android_bridge::WebPage`), and every match that arrives is turned into its packet, rows and catalog here,
//! in the pause before the next page. No computer, repository or token is involved.
//!
//! Everything lands under `<data>/ingest/`, the layout `local_ingest` uses on a computer.

use crate::data::SharedTask;
use crate::App;
use anyhow::Result;
use chrono::NaiveDate;
use matchhub::catalog::{League, LeagueFilter};
use matchhub::harvest::{self, Note, Page, Plan};
use matchhub::ingest;
use matchhub::leagues::LeagueConfig;
use std::path::Path;
use std::time::{Duration, Instant};

/// The task name the screens know this job by.
pub const KIND: &str = "phone fetch";
/// "Last month" on the card.
const RECENT_DAYS: i64 = 31;
/// The catalog and the season index are made again after this many new matches (they read every match so far).
const FRESHEN: usize = 20;
/// SofaScore and FotMob get this many tries in a run when neither answers.
const EXTRA_TRIES: u32 = 3;

/// WhoScored, or the stand-in a test build was compiled for.
pub const SITE: &str = match option_env!("DATAHUB_SITE") {
    Some(s) => s,
    None => harvest::SITE,
};

pub struct Outcome {
    pub summary: String,
    pub error: Option<String>,
    /// the run reached its last match
    pub complete: bool,
}

/// The leagues of a stored choice; an empty choice is all of them.
pub fn chosen(slugs: &[String]) -> Vec<LeagueConfig> {
    matchhub::leagues::enabled().into_iter().filter(|l| slugs.is_empty() || slugs.contains(&l.slug)).collect()
}

pub fn span(secs: f32) -> String {
    let m = (secs / 60.0).ceil().max(1.0) as u32;
    if m < 60 { format!("about {m} min left") } else { format!("about {} h {:02} min left", m / 60, m % 60) }
}

/// One at a time: the repair at the start and a fetch both write the lists.
static LISTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn make_lists(out: &Path) -> Result<()> {
    let _one = LISTS.lock().unwrap_or_else(|e| e.into_inner());
    ingest::finalize(out, &matchhub::leagues::season(), 270.0).map(|_| ())
}

/// Brings the lists up to date with the matches on the phone when the last fetch was cut short, without any
/// network. The app sees the new catalog by itself. True when there was something to do.
pub fn repair(root: &Path) -> Result<bool> {
    let out = root.join("ingest").join("data");
    if !ingest::stale(&out) {
        return Ok(false);
    }
    ingest::top_up(&out);
    make_lists(&out)?;
    Ok(true)
}

/// Fetches what is missing and builds it. What is done stays, whatever ends the run.
pub fn run(root: &Path, page: &mut dyn Page, site: &str, leagues: Vec<LeagueConfig>, since: Option<NaiveDate>, today: NaiveDate, task: &SharedTask, wake: &dyn Fn()) -> Result<Outcome> {
    let dir = root.join("ingest");
    let (out, cache) = (dir.join("data"), root.join("cache"));
    std::fs::create_dir_all(&out)?;
    let season = matchhub::leagues::season();
    let say = |label: &str, at: Option<(usize, usize)>| -> bool {
        let mut t = task.lock().unwrap();
        if t.label != label {
            log::info!("fetch: {label}");
            t.label = label.to_string();
        }
        if let Some((done, total)) = at {
            (t.done, t.total) = (done, total);
        }
        let go = !t.cancel;
        drop(t);
        wake();
        go
    };
    let freshen = || -> Result<()> {
        make_lists(&out)?;
        task.lock().unwrap().reload = true;
        wake();
        Ok(())
    };
    // raw files the last run saved but did not get to build (the app was closed)
    let opts = ingest::IngestOptions { raw_dir: dir.join("raw"), out_dir: out.clone(), cache_dir: cache.clone(), season: season.clone(), league: None, max_matches: None, online: false, force: false, pool_minutes: 270.0 };
    let left = ingest::ingest_while(&opts, &mut |s| say(&format!("Building {s}"), None))?;
    if left.processed + left.rebuilt > 0 || ingest::stale(&out) {
        freshen()?;
    }
    if left.cancelled {
        return Ok(Outcome { summary: "Stopped".into(), error: None, complete: false });
    }
    let plan = Plan { site: site.to_string(), season: season.clone(), leagues, dir: dir.clone(), today, since };
    let started = std::cell::Cell::new(None::<Instant>);
    let (mut built, mut unbuilt, mut unread, mut silent) = (0usize, 0usize, 0usize, 0u32);
    let rep = harvest::run(page, &plan, &mut |n| match n {
        Note::Say(s) => say(s, None),
        Note::Match { done, total, fixture } => {
            let t0 = started.get().unwrap_or_else(|| {
                let now = Instant::now();
                started.set(Some(now));
                now
            });
            // an estimate needs a few matches behind it
            let left = if done >= 3 { format!(" · {}", span(t0.elapsed().as_secs_f32() / done as f32 * (total - done) as f32)) } else { String::new() };
            let day = fixture.date.map(|d| format!(" · {}", d.format("%-d %b"))).unwrap_or_default();
            say(&format!("{}{day}{left}", fixture.league.pill()), Some((done, total)))
        }
        Note::Saved { league, path } => {
            match build(path, league, &out, &cache, &mut silent) {
                Ok(()) => {
                    built += 1;
                    unread += 1;
                    // the first ones show up quickly, later ones in bigger steps
                    if (built <= 3 || unread >= FRESHEN) && freshen().is_ok() {
                        unread = 0;
                    }
                }
                Err(e) => {
                    log::warn!("{}: {e:#}", path.display());
                    unbuilt += 1;
                }
            }
            !task.lock().unwrap().cancel
        }
    })?;
    if unread > 0 {
        say("Building the tables and the season figures", None);
        freshen()?;
    }
    let mut parts = vec![format!("{built} new {}", if built == 1 { "match" } else { "matches" })];
    if rep.known > 0 {
        parts.push(format!("{} already here", rep.known));
    }
    if rep.empty > 0 {
        parts.push(format!("{} without data yet", rep.empty));
    }
    let failed = rep.failed.len() - rep.leagues_failed.len() + unbuilt;
    if failed > 0 {
        parts.push(format!("{failed} failed, tried again next time"));
    }
    if !rep.leagues_failed.is_empty() {
        parts.push(format!("no fixtures for {}", rep.leagues_failed.join(", ")));
    }
    if rep.cancelled {
        parts.push("stopped, it goes on from here next time".into());
    }
    for (what, why) in &rep.failed {
        log::warn!("{what}: {why}");
    }
    Ok(Outcome { summary: parts.join(" · "), complete: !rep.cancelled && rep.stopped.is_none() && rep.leagues_failed.is_empty(), error: rep.stopped })
}

/// Packet and rows of one raw file. `silent` counts the matches in a row neither extra source answered for:
/// after a few the rest of the run leaves both alone.
fn build(raw: &Path, league: League, out: &Path, cache: &Path, silent: &mut u32) -> Result<()> {
    let mut m = matchhub::sources::whoscored::load(raw.to_str().unwrap_or(""), cache, None, None, &mut |_| {})?;
    let online = *silent < EXTRA_TRIES;
    matchhub::sources::enrich::enrich(&mut m, cache, online);
    if online {
        *silent = if m.fallbacks.iter().filter(|f| f.contains("unavailable")).count() >= 2 { *silent + 1 } else { 0 };
    }
    ingest::store_match(m, league, out)?;
    Ok(())
}

impl App {
    /// Starts the phone's own fetch in the background.
    pub fn start_phone_fetch(&mut self, ctx: &egui::Context) {
        let Some(task) = self.begin_task(KIND) else { return };
        let today = self.data.today();
        let since = self.prefs.phone_recent.then(|| today - chrono::Duration::days(RECENT_DAYS));
        let leagues = chosen(&self.prefs.phone_leagues);
        let (root, store, ctx) = (self.root.clone(), self.data.store.clone(), ctx.clone());
        #[cfg(target_os = "android")]
        let android = self.android.clone();
        std::thread::spawn(move || {
            #[cfg(target_os = "android")]
            let r = android.ok_or_else(|| anyhow::anyhow!("the app has no window yet")).and_then(|app| {
                let mut page = crate::android_bridge::WebPage::new(&app).map_err(|e| anyhow::anyhow!("{e}"))?;
                run(&root, &mut page, SITE, leagues, since, today, &task, &|| ctx.request_repaint())
            });
            // a computer has no browser engine of its own to offer: `local_ingest` drives Chrome there
            #[cfg(not(target_os = "android"))]
            let r: Result<Outcome> = {
                let _ = (&root, leagues, since);
                Err(anyhow::anyhow!("This build has no built-in browser"))
            };
            let feeds = matches!(&r, Ok(o) if o.complete).then(|| crate::data::pull_feeds(&store, today, &task, &ctx));
            match &r {
                Ok(o) => log::info!("fetch ended: {} {}", o.summary, o.error.as_deref().unwrap_or("")),
                Err(e) => log::warn!("fetch ended: {e:#}"),
            }
            let mut t = task.lock().unwrap();
            t.running = false;
            t.reload = true;
            match r {
                Ok(o) => {
                    t.weekly_done = o.complete;
                    t.summary = Some(match feeds { Some(f) => format!("{} · {f}", o.summary), None => o.summary });
                    t.error = o.error;
                }
                Err(e) => t.error = Some(format!("{e:#}")),
            }
            drop(t);
            ctx.request_repaint();
        });
    }

    /// How many matches of the season are on this phone.
    pub fn phone_matches(&self) -> usize {
        self.data.catalog.as_ref().map(|c| c.matches(LeagueFilter::All, "").len()).unwrap_or(0)
    }
}

/// Keeps `Duration` out of the callers of a page that has to wait for real.
pub fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
