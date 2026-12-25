//! Match clips on the desktop: runs `matchhub::clips` on a worker thread for the hub's card. First the moments are
//! found and placed in the recording, then the person ticks the ones to keep and they are cut into
//! `<data>/videos/clips/<match>/`. Nothing is uploaded or posted.

use crate::recap_video;
use matchhub::clips::cut::{self, Cut, Frame, Probe, Spot, Tools};
use matchhub::clips::{self, clock::MatchClock};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// What the card's fields hold.
#[derive(Default)]
pub struct Form {
    pub match_id: String,
    pub path: String,
    pub kick_offs: String,
    pub frame: Frame,
}

/// The moments of the match and their places in the recording.
pub struct Found {
    pub video: PathBuf,
    pub spots: Vec<Spot>,
    pub left_out: Vec<String>,
    m: matchhub::model::Match,
    probe: Probe,
    tools: Tools,
}

#[derive(Default)]
pub struct State {
    pub running: bool,
    pub match_id: String,
    pub line: String,
    pub frac: f32,
    pub cancel: bool,
    pub error: Option<String>,
    /// no clock on the picture: the card asks for the kick-off times
    pub ask_kick_offs: bool,
    pub found: Option<Arc<Found>>,
    pub ticks: Vec<bool>,
    pub done: Option<Arc<Cut>>,
}

pub type Shared = Arc<Mutex<State>>;

pub const CAN_PICK: bool = cfg!(any(windows, target_os = "macos"));
const KINDS: [&str; 7] = ["mp4", "mkv", "mov", "m4v", "ts", "webm", "avi"];

pub fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

/// The system's file window.
pub fn pick() -> Option<PathBuf> {
    #[cfg(any(windows, target_os = "macos"))]
    return rfd::FileDialog::new().add_filter("Video", &KINDS).pick_file();
    #[cfg(not(any(windows, target_os = "macos")))]
    None
}

pub fn out_dir(root: &Path, match_id: &str) -> PathBuf {
    root.join("videos").join("clips").join(match_id.replace(['/', ':', '\\'], "_"))
}

/// "1:02:40"
pub fn time(t: f64) -> String {
    let t = t.max(0.0) as u32;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}

fn sayer(job: &Shared, ctx: &egui::Context) -> impl Fn(&str, f32) -> bool + Sync + use<> {
    let (job, ctx) = (job.clone(), ctx.clone());
    move |line, frac| {
        let mut g = job.lock().unwrap();
        g.line = line.to_string();
        g.frac = frac;
        ctx.request_repaint();
        !g.cancel
    }
}

fn finish(job: &Shared, ctx: &egui::Context, r: Result<(), String>) {
    let mut g = job.lock().unwrap();
    g.running = false;
    g.error = r.err().filter(|_| !g.cancel);
    ctx.request_repaint();
}

/// ffmpeg as it is on this computer, else the one of the recap video tools, which npm fetches the first time.
fn tools(job: &Shared, ctx: &egui::Context) -> Result<Tools, String> {
    let dir = recap_video::video_dir();
    if let Some(t) = Tools::find(dir.as_deref()) {
        return Ok(t);
    }
    if let Some(m) = recap_video::missing() {
        return Err(m);
    }
    let dir = dir.ok_or("The video project is not next to the app.")?;
    sayer(job, ctx)("Installing the video tools (first time only, a few minutes)", 0.0);
    let state = recap_video::Shared::default();
    recap_video::install_tools(&dir, &state, ctx)?;
    Tools::find(Some(&dir)).ok_or_else(|| "The video tools came without ffmpeg. Install ffmpeg, then reopen Data Hub.".into())
}

/// Reads the match data and the clock of the recording, then lists the moments. `g` is the locked `job`.
pub fn find(g: &mut State, job: &Shared, form: &Form, packet: PathBuf, ctx: &egui::Context) {
    if g.running {
        return;
    }
    *g = State { running: true, match_id: form.match_id.clone(), line: "Opening the recording".into(), ask_kick_offs: g.ask_kick_offs && g.match_id == form.match_id, ..Default::default() };
    // Windows copies a path with quotes around it
    let video = PathBuf::from(form.path.trim().trim_matches('"'));
    let (typed, job, ctx) = (form.kick_offs.clone(), job.clone(), ctx.clone());
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            let say = sayer(&job, &ctx);
            let typed = cut::parse_times(&typed).map_err(|e| e.to_string())?;
            let t = tools(&job, &ctx)?;
            let p = t.probe(&video).map_err(|e| format!("{e:#}"))?;
            let clock = if typed.is_empty() { cut::sync(&t, &video, &p, &say).map_err(|e| format!("{e:#}"))? } else { Some(MatchClock::from_kick_offs(&typed)) };
            let Some(clock) = clock else {
                job.lock().unwrap().ask_kick_offs = true;
                return Err("No match clock could be read on the picture. Type when each half kicks off in the file, then press Find the moments again.".into());
            };
            say("Choosing the moments", 1.0);
            let (m, list) = clips::from_packet(&packet).map_err(|e| format!("{e:#}"))?;
            let spots = cut::place(&list, &clock, &p);
            let mut g = job.lock().unwrap();
            g.ticks = spots.iter().map(|s| s.m.pick && s.at.is_some()).collect();
            g.found = Some(Arc::new(Found { video, spots, left_out: list.left_out, m, probe: p, tools: t }));
            Ok(())
        })();
        finish(&job, &ctx, r);
    });
}

/// Cuts the ticked moments. `g` is the locked `job`.
pub fn cut(g: &mut State, job: &Shared, frame: Frame, dir: PathBuf, ctx: &egui::Context) {
    let Some(f) = g.found.clone().filter(|_| !g.running) else { return };
    let chosen: Vec<Spot> = f.spots.iter().zip(&g.ticks).filter(|x| *x.1).map(|x| x.0.clone()).collect();
    (g.running, g.cancel, g.error, g.done, g.frac) = (true, false, None, None, 0.0);
    g.line = "Starting".into();
    let (job, ctx) = (job.clone(), ctx.clone());
    std::thread::spawn(move || {
        let r = cut::cut(&f.tools, &f.video, &f.probe, &f.m, &chosen, frame, &dir, &sayer(&job, &ctx));
        let r = r.map(|c| job.lock().unwrap().done = Some(Arc::new(c))).map_err(|e| format!("{e:#}"));
        finish(&job, &ctx, r);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_and_times() {
        assert!(is_video(Path::new("a/Match.MP4")) && !is_video(Path::new("a/page.html")));
        assert_eq!((time(75.4), time(3760.0)), ("1:15".into(), "1:02:40".into()));
        assert!(out_dir(Path::new("d"), "ws:12").ends_with("videos/clips/ws_12"));
    }
}
