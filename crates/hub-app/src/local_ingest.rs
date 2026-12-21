//! "Fetch on this Mac": runs the same nightly ingest on the computer the app is on. A real Chrome on a normal
//! connection passes WhoScored's bot wall, so no repository or runner is needed.
//!
//! Two steps, both writing the data-branch layout under `<data>/ingest/`:
//! 1. `scripts/ingest_leagues.py` (Python + Playwright, driving the installed Chrome) saves raw match files;
//! 2. `matchhub::ingest` (in this process) turns them into packets, the catalog and the scouting indexes.
//!
//! One-time setup (`scripts/mac_ingest_setup.sh`) creates the Python environment inside the data folder.

use crate::data::{SharedTask, WeeklySummary};
use anyhow::{bail, Context, Result};
use matchhub::catalog::*;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Status {
    pub ready: bool,
    pub python: Option<PathBuf>,
    pub scripts: Option<PathBuf>,
    pub chrome: bool,
    /// one line for Settings: what is missing, or that all is ready
    pub message: String,
}

fn venv_python(root: &Path) -> PathBuf {
    root.join("ingest-venv").join("bin").join("python")
}

pub fn scraper_src(root: &Path) -> PathBuf {
    root.join("fat").join("src")
}

/// Where the ingest scripts are: next to the app in a bundle (`Contents/Resources/scripts`), or in the repo.
pub fn scripts_dir() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Ok(p) = std::env::var("DATAHUB_SCRIPTS") {
        c.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            c.push(d.join("../Resources/scripts"));
            c.push(d.join("scripts"));
        }
    }
    c.push(PathBuf::from("scripts"));
    c.into_iter().find(|d| d.join("ingest_leagues.py").exists())
}

pub fn chrome_installed() -> bool {
    !cfg!(target_os = "macos") || Path::new("/Applications/Google Chrome.app").exists()
}

pub fn status(root: &Path) -> Status {
    let python = Some(venv_python(root)).filter(|p| p.exists());
    let scripts = scripts_dir();
    let have_scraper = scraper_src(root).exists();
    let chrome = chrome_installed();
    let message = if !chrome {
        "Google Chrome is not installed in Applications".to_string()
    } else if scripts.is_none() {
        "The ingest scripts are not next to the app".to_string()
    } else if python.is_none() || !have_scraper {
        "One-time setup needed: creates a Python environment in the app's data folder".to_string()
    } else {
        "Ready: uses the Chrome installed on this Mac".to_string()
    };
    Status { ready: python.is_some() && have_scraper && scripts.is_some() && chrome, python, scripts, chrome, message }
}

/// The command that fetches raw match files: program, arguments and the scraper's import path.
pub fn fetch_command(root: &Path, scripts: &Path, backfill: bool) -> (PathBuf, Vec<String>, PathBuf) {
    let mut args = vec![scripts.join("ingest_leagues.py").display().to_string(), "--out".into(), root.join("ingest").join("raw").display().to_string(), "--cache".into(), root.join("cache").display().to_string(), "--league".into(), "all".into(), "--channel".into(), "chrome".into()];
    if backfill {
        args.push("--backfill".into());
    }
    (venv_python(root), args, scraper_src(root))
}

/// True when a configured league has no raw match file yet: that league's first run needs the whole season.
fn first_run_leagues(root: &Path, scripts: &Path) -> bool {
    let Ok(bytes) = std::fs::read(scripts.join("leagues.json")) else { return false };
    let Ok(cfg) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return false };
    let Some(leagues) = cfg["leagues"].as_array() else { return false };
    leagues.iter().any(|l| {
        l["enabled"].as_bool() != Some(false)
            && l["url"].as_str().is_some_and(|u| !u.is_empty())
            && l["slug"].as_str().is_some_and(|s| {
                std::fs::read_dir(root.join("ingest").join("raw").join(s)).map(|mut d| d.next().is_none()).unwrap_or(true)
            })
    })
}

/// Season label of scripts/leagues.json ("2026-27").
fn season_of(scripts: &Path) -> String {
    std::fs::read(scripts.join("leagues.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["season"].as_str().map(String::from)).unwrap_or_else(|| "2026-27".into())
}

fn say(task: &SharedTask, ctx: &egui::Context, label: &str, done: usize, total: usize) -> bool {
    let mut t = task.lock().unwrap();
    t.label = label.to_string();
    t.done = done;
    t.total = total;
    ctx.request_repaint();
    !t.cancel
}

/// Runs a child process, mirroring its output lines into the task label; kills it when the task is cancelled.
fn run_child(mut cmd: Command, task: &SharedTask, ctx: &egui::Context) -> Result<bool> {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("could not start the fetch step")?;
    let out = BufReader::new(child.stdout.take().unwrap());
    // stderr is read on its own thread so a full pipe never stalls the child
    let err = child.stderr.take().unwrap();
    let (t2, c2) = (task.clone(), ctx.clone());
    let h = std::thread::spawn(move || {
        for l in BufReader::new(err).lines().map_while(|l| l.ok()) {
            if !l.trim().is_empty() {
                t2.lock().unwrap().label = l.chars().take(120).collect();
                c2.request_repaint();
            }
        }
    });
    for l in out.lines().map_while(|l| l.ok()) {
        if !say(task, ctx, &l.chars().take(120).collect::<String>(), 0, 0) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
    }
    let status = child.wait()?;
    let _ = h.join();
    Ok(status.success())
}

/// One-time setup: runs scripts/mac_ingest_setup.sh against the data folder.
pub fn setup(root: &Path, task: &SharedTask, ctx: &egui::Context) -> Result<()> {
    let Some(scripts) = scripts_dir() else { bail!("the ingest scripts are not next to the app") };
    let mut cmd = Command::new("bash");
    cmd.arg(scripts.join("mac_ingest_setup.sh")).arg(root);
    if !run_child(cmd, task, ctx)? {
        bail!("setup did not finish: {}", task.lock().unwrap().label);
    }
    Ok(())
}

fn counts(store: &CatalogStore) -> (usize, [usize; 3]) {
    match store.load_catalog() {
        Some(c) => {
            // Top 5 league matches, Champions League apart; dormant competitions are not counted
            let league = League::TOP5.iter().map(|l| c.league(l.slug()).map(|x| x.matches.len()).unwrap_or(0)).sum();
            let european = [c.league(League::ChampionsLeague.slug()).map(|x| x.matches.len()).unwrap_or(0), 0, 0];
            (league, european)
        }
        None => (0, [0; 3]),
    }
}

/// Fetch new matches with Chrome, then build packets, catalog and indexes; returns what is new, league
/// matches and Champions League matches counted apart.
pub fn run(root: &Path, task: &SharedTask, ctx: &egui::Context) -> Result<WeeklySummary> {
    let st = status(root);
    if !st.ready {
        bail!("{}", st.message);
    }
    let scripts = st.scripts.unwrap();
    let store = CatalogStore::new(&crate::data::store_dir(root, crate::data::MODE_MAC));
    let before = counts(&store);
    std::fs::create_dir_all(root.join("ingest").join("raw"))?;
    say(task, ctx, "Opening Chrome", 0, 0);
    // a league with nothing on disk yet gets the backfill walk; later runs only add the recent results
    let backfill = first_run_leagues(root, &scripts);
    let (python, args, src) = fetch_command(root, &scripts, backfill);
    let mut cmd = Command::new(python);
    cmd.args(args).env("PYTHONPATH", src).current_dir(root.join("ingest"));
    // a failed fetch step (bot wall, no new matches) still lets the ingest build what is already on disk
    let _fetched_ok = run_child(cmd, task, ctx)?;
    if task.lock().unwrap().cancel {
        return Ok(WeeklySummary { cancelled: true, ..Default::default() });
    }
    let season = season_of(&scripts);
    let opts = matchhub::ingest::IngestOptions { raw_dir: root.join("ingest").join("raw"), out_dir: root.join("ingest").join("data"), cache_dir: root.join("cache"), season: season.clone(), league: None, max_matches: None, online: true, force: false, pool_minutes: 270.0 };
    let (t2, c2) = (task.clone(), ctx.clone());
    let rep = matchhub::ingest::ingest(&opts, &mut |s| {
        say(&t2, &c2, &format!("Building {s}"), 0, 0);
    })?;
    say(task, ctx, "Building the catalog and scouting indexes", 0, 0);
    matchhub::ingest::finalize(&opts.out_dir, &season, 270.0)?;
    let after = counts(&store);
    Ok(WeeklySummary { league: after.0.saturating_sub(before.0), european: [0, 1, 2].map(|i| after.1[i].saturating_sub(before.1[i])), failed: rep.failed.len(), cancelled: false })
}
