//! ffmpeg work for the match clips: probe the file, read the clock over all of it, cut and frame the moments, then
//! check the finished files. Only what the small ffmpeg that comes with the recap video tools can do is asked of it;
//! the framing, the title and the sound edges are made here.

use super::clock::{self, Gray, LEARN_FPS, LEARN_SECS, Placed, Reader, Reading, Rect, MatchClock};
use super::{Moment, Moments};
use crate::model::Match;
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Progress: a line and 0..1; false stops the job.
pub type Say<'a> = &'a (dyn Fn(&str, f32) -> bool + Sync);

/// Bare pictures one after the other. The ffmpeg of the video tools has no "rawvideo" container, this one it has.
const RAW_OUT: [&str; 5] = ["-c:v", "rawvideo", "-f", "image2pipe", "pipe:1"];
const FPS: f64 = 30.0;
const RATE: usize = 48_000;
/// Everything to read stays inside this box of a 1080 x 1920 picture: x 120 to 888, y 288 to 1248.
pub const SAFE: [u32; 4] = [120, 288, 888, 1248];
/// The top edge of the title.
const TITLE_Y: u32 = 300;
/// Loudness of every clip, in LUFS.
const LOUDNESS: f64 = -14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Frame {
    /// 9:16, the middle two thirds of the picture on a soft fill of itself
    #[default]
    Vertical,
    /// 9:16, the middle third of the picture, full height
    Close,
    /// the picture as it is, 1080 high
    Wide,
}

#[derive(Debug, Clone)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Tools {
    /// `DATAHUB_FFMPEG`, ffmpeg next to the app or on PATH, else the one npm installed for the recap videos.
    pub fn find(video_dir: Option<&Path>) -> Option<Tools> {
        let exe = |d: &Path, n: &str| d.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
        let both = |d: &Path| {
            let t = Tools { ffmpeg: exe(d, "ffmpeg"), ffprobe: exe(d, "ffprobe") };
            (t.ffmpeg.is_file() && t.ffprobe.is_file()).then_some(t)
        };
        let mut dirs: Vec<PathBuf> = vec![];
        if let Some(p) = std::env::var_os("DATAHUB_FFMPEG").map(PathBuf::from) {
            dirs.push(if p.is_dir() { p } else { p.parent()?.to_path_buf() });
        }
        dirs.extend(std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())));
        dirs.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths));
        if let Some(rd) = video_dir.and_then(|v| std::fs::read_dir(v.join("node_modules").join("@remotion")).ok()) {
            dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("compositor-"))));
        }
        dirs.iter().find_map(|d| both(d))
    }

    fn cmd(&self, exe: &Path) -> Command {
        let mut c = Command::new(exe);
        // the npm one keeps its libraries beside it
        if let Some(d) = exe.parent().filter(|d| d.to_string_lossy().contains("compositor-")) {
            c.env(if cfg!(target_os = "macos") { "DYLD_LIBRARY_PATH" } else { "LD_LIBRARY_PATH" }, d);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW
            c.creation_flags(0x0800_0000);
        }
        c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        c
    }

    fn ff(&self) -> Command {
        let mut c = self.cmd(&self.ffmpeg);
        c.args(["-hide_banner", "-nostdin", "-loglevel", "error"]);
        c
    }

    fn output(&self, mut c: Command) -> Result<Vec<u8>> {
        let o = c.stderr(Stdio::piped()).output().context("could not start ffmpeg")?;
        ensure!(o.status.success(), "ffmpeg: {}", last_line(&o.stderr));
        Ok(o.stdout)
    }

    pub fn probe(&self, p: &Path) -> Result<Probe> {
        ensure!(p.is_file(), "There is no file at {}", p.display());
        let mut c = self.cmd(&self.ffprobe);
        c.args(["-v", "error", "-show_format", "-show_streams", "-of", "json"]).arg(p);
        let v: serde_json::Value = serde_json::from_slice(&self.output(c).context("This file cannot be read as a video")?)?;
        let none = vec![];
        let streams = v["streams"].as_array().unwrap_or(&none);
        let s = streams.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1).context("There is no picture in this file")?;
        let sar = s["sample_aspect_ratio"].as_str().and_then(|r| r.split_once(':')).and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))).filter(|r| r.0 > 0.0 && r.1 > 0.0).map_or(1.0, |r| r.0 / r.1);
        let num = |v: &serde_json::Value| v.as_str().and_then(|x| x.parse::<f64>().ok());
        let secs = num(&v["format"]["duration"]).or(num(&s["duration"])).context("The length of this file is unknown")?;
        let (w, h) = (s["width"].as_u64().unwrap_or(0) as u32, s["height"].as_u64().unwrap_or(0) as u32);
        ensure!(w >= 320 && h >= 180, "The picture is too small: {w} x {h}");
        let marked = s["color_space"].as_str().is_some_and(|c| c != "unknown");
        Ok(Probe { w, h, sar, secs, audio: streams.iter().any(|s| s["codec_type"] == "audio"), bt709: h >= 720 && !marked })
    }
}

fn last_line(b: &[u8]) -> String {
    String::from_utf8_lossy(b).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it stopped without a message").chars().take(200).collect()
}

#[derive(Debug, Clone)]
pub struct Probe {
    pub w: u32,
    pub h: u32,
    /// width of a pixel over its height
    pub sar: f64,
    pub secs: f64,
    pub audio: bool,
    /// HD without a colour note: ffmpeg would take it for SD colours
    bt709: bool,
}

/// Stops its ffmpeg when it goes out of use before the end.
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn secs(t: f64) -> String {
    format!("{:.3}", t.max(0.0))
}

// ---------------------------------------------------------------- the clock over the whole file

/// Grey pictures of a part of the frame. `every` is None for one picture, else pictures per second over `dur`.
fn grays(t: &Tools, file: &Path, at: f64, dur: f64, fps: usize, r: Rect) -> Result<Vec<Gray>> {
    let mut c = t.ff();
    c.args(["-ss", &secs(at), "-i"]).arg(file).args(["-an", "-sn", "-vf", &format!("crop={}:{}:{}:{}:exact=1,format=gray", r.w, r.h, r.x, r.y)]);
    if fps == 0 {
        c.args(["-frames:v", "1"]);
    } else {
        c.args(["-t", &secs(dur), "-r", &fps.to_string()]);
    }
    c.args(RAW_OUT);
    let b = t.output(c)?;
    let n = (r.w * r.h) as usize;
    Ok(b.chunks_exact(n).map(|p| Gray { w: r.w as usize, h: r.h as usize, px: p.to_vec() }).collect())
}

/// Runs `f` for 0..n on a few threads, in no order; stops early when it says so.
fn each(n: usize, f: impl Fn(usize) -> bool + Sync) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |x| x.get()).clamp(1, 6);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n || !f(i) {
                        break;
                    }
                }
            });
        }
    });
}

/// Finds the match clock on the picture and reads it through the file.
pub fn sync(t: &Tools, file: &Path, p: &Probe, say: Say) -> Result<Option<MatchClock>> {
    ensure!(say("Looking for the match clock on the picture", 0.0), "Cancelled");
    // the clock sits in the top fifth
    let top = Rect { x: 0, y: 0, w: p.w as i32, h: (p.h / 5) as i32 };
    let tries = [0.2, 0.7, 0.3, 0.62, 0.12, 0.8, 0.38, 0.55, 0.25, 0.9, 0.06, 0.45];
    let stop = AtomicBool::new(false);
    let found: Mutex<Vec<(Reader, Reading)>> = Default::default();
    let broken: Mutex<Option<anyhow::Error>> = Default::default();
    let done = AtomicUsize::new(0);
    each(tries.len(), |i| {
        let at = (p.secs - LEARN_SECS as f64 - 1.0).max(0.0) * tries[i];
        match grays(t, file, at, LEARN_SECS as f64, LEARN_FPS, top) {
            Ok(g) => {
                if let Some((r, c)) = clock::learn(&g) {
                    found.lock().unwrap().push((r, Reading { t: at, clock: c }));
                }
            }
            Err(e) => *broken.lock().unwrap() = Some(e),
        }
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        if !say("Looking for the match clock on the picture", 0.3 * n as f32 / tries.len() as f32) {
            stop.store(true, Ordering::Relaxed);
        }
        !stop.load(Ordering::Relaxed) && found.lock().unwrap().len() < 4
    });
    ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
    let found = found.into_inner().unwrap();
    if let (true, Some(e)) = (found.is_empty(), broken.into_inner().unwrap()) {
        return Err(e);
    }
    // the place most stretches agree on
    let near = |a: &Reader, b: &Reader| (a.unit.x - b.unit.x).abs() <= 4 && (a.unit.y - b.unit.y).abs() <= 4;
    let Some((reader, _)) = found.iter().max_by_key(|a| found.iter().filter(|b| near(&a.0, &b.0)).count()) else { return Ok(None) };
    let mut r = reader.region();
    r.w = r.w.min(p.w as i32 - r.x);
    let small = reader.within(r);
    let n = ((p.secs / 20.0).ceil() as usize).clamp(12, 700);
    let all: Mutex<Vec<Reading>> = Mutex::new(found.iter().filter(|f| near(&f.0, reader)).map(|f| f.1).collect());
    let done = AtomicUsize::new(0);
    each(n, |i| {
        let at = p.secs * (i as f64 + 0.5) / n as f64;
        if let Some(c) = grays(t, file, at, 0.0, 0, r).ok().and_then(|g| small.read(g.first()?)) {
            all.lock().unwrap().push(Reading { t: at, clock: c });
        }
        let k = done.fetch_add(1, Ordering::Relaxed) + 1;
        if !say("Reading the match clock through the file", 0.3 + 0.7 * k as f32 / n as f32) {
            stop.store(true, Ordering::Relaxed);
        }
        !stop.load(Ordering::Relaxed)
    });
    ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
    let s = MatchClock::from_readings(all.into_inner().unwrap());
    Ok((s.readings() >= 6).then_some(s))
}

/// "12:30, 1:14:05" -> the times of the file at which the periods kick off, in seconds.
pub fn parse_times(s: &str) -> Result<Vec<f64>> {
    let out: Vec<f64> = s
        .split([',', ';', ' '])
        .filter(|x| !x.is_empty())
        .map(|x| {
            let p: Vec<f64> = x.split(':').map(|n| n.parse::<f64>().ok().filter(|n| *n >= 0.0)).collect::<Option<_>>().with_context(|| format!("{x} is not a time: write 12:30 or 1:14:05"))?;
            ensure!((2..=3).contains(&p.len()), "{x} is not a time: write 12:30 or 1:14:05");
            Ok(p.iter().fold(0.0, |a, n| a * 60.0 + n))
        })
        .collect::<Result<_>>()?;
    ensure!(out.len() <= 4 && out.windows(2).all(|w| w[0] < w[1]), "The kick-offs have to be in order");
    Ok(out)
}

/// A moment and where it is in the file; None when the file does not have it.
#[derive(Debug, Clone, Serialize)]
pub struct Spot {
    #[serde(flatten)]
    pub m: Moment,
    pub at: Option<f64>,
    pub placed: Option<Placed>,
}

pub fn place(list: &Moments, s: &MatchClock, p: &Probe) -> Vec<Spot> {
    list.list
        .iter()
        .map(|m| {
            let x = s.locate(m.period, m.clock).filter(|(t, _)| t - m.lead >= -1.0 && t + m.tail <= p.secs + 1.0);
            Spot { m: m.clone(), at: x.map(|x| x.0), placed: x.map(|x| x.1) }
        })
        .collect()
}

// ---------------------------------------------------------------- sound

fn sound(t: &Tools, file: &Path, at: f64, dur: f64) -> Result<Vec<i16>> {
    let mut c = t.ff();
    c.args(["-ss", &secs(at), "-t", &secs(dur), "-i"]).arg(file).args(["-map", "0:a:0", "-vn", "-ac", "2", "-ar", &RATE.to_string(), "-c:a", "pcm_s16le", "-f", "wav", "pipe:1"]);
    let b = t.output(c)?;
    let from = b.windows(4).position(|w| w == b"data").map_or(b.len(), |i| (i + 8).min(b.len()));
    Ok(b[from..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
}

/// The quietest tenth of a second between two times, seconds from the start of `pcm` (stereo).
pub fn quiet(pcm: &[i16], from: f64, to: f64) -> Option<f64> {
    let frames = pcm.len() / 2;
    let (win, hop) = (RATE / 10, RATE / 50);
    let (a, b) = ((from.max(0.0) * RATE as f64) as usize, ((to * RATE as f64) as usize).min(frames));
    let mut best: Option<(f64, usize)> = None;
    let mut i = a;
    while i + win <= b {
        let e: f64 = pcm[i * 2..(i + win) * 2].iter().map(|&s| (s as f64).powi(2)).sum();
        if best.is_none_or(|x| e < x.0) {
            best = Some((e, i));
        }
        i += hop;
    }
    best.map(|x| (x.1 + win / 2) as f64 / RATE as f64)
}

fn wav(pcm: &[i16]) -> Vec<u8> {
    let n = (pcm.len() * 2) as u32;
    let mut v = Vec::with_capacity(n as usize + 44);
    v.extend(b"RIFF");
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend([1, 0, 2, 0]);
    v.extend((RATE as u32).to_le_bytes());
    v.extend((RATE as u32 * 4).to_le_bytes());
    v.extend([4, 0, 16, 0]);
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    pcm.iter().for_each(|s| v.extend(s.to_le_bytes()));
    v
}

/// What loudnorm measures: the loudness and the settings for the second pass; None for silence.
fn loudness(t: &Tools, file: &Path) -> Result<Option<(f64, String)>> {
    let mut c = t.cmd(&t.ffmpeg);
    c.args(["-hide_banner", "-nostdin", "-i"]).arg(file).args(["-vn", "-af", &format!("loudnorm=I={LOUDNESS}:TP=-1.5:LRA=20:print_format=json"), "-f", "null", "-"]).stderr(Stdio::piped());
    let o = c.output().context("could not start ffmpeg")?;
    ensure!(o.status.success(), "ffmpeg: {}", last_line(&o.stderr));
    let s = String::from_utf8_lossy(&o.stderr);
    let v: serde_json::Value = s.rfind('{').and_then(|i| serde_json::from_str(s[i..].get(..s[i..].find('}')? + 1)?).ok()).context("ffmpeg gave no loudness")?;
    let g = |k: &str| v[k].as_str().and_then(|x| x.parse::<f64>().ok()).filter(|x| x.is_finite());
    let (Some(i), Some(tp), Some(lra), Some(th), Some(off)) = (g("input_i"), g("input_tp"), g("input_lra"), g("input_thresh"), g("target_offset")) else { return Ok(None) };
    if i < -60.0 {
        return Ok(None);
    }
    Ok(Some((i, format!("loudnorm=I={LOUDNESS}:TP=-1.5:LRA=20:measured_I={i}:measured_TP={tp}:measured_LRA={lra}:measured_thresh={th}:offset={off}:linear=true"))))
}

// ---------------------------------------------------------------- picture

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

struct Layer {
    x: u32,
    y: u32,
    w: u32,
    px: Vec<u8>,
}

/// The title: the first line on a dark plate, the second on a lime one, as wide as their text.
fn title(lines: &[String; 2], frame: Frame, out_h: u32) -> Result<Layer> {
    let max = (SAFE[2] - SAFE[0]) as f32;
    let measure = |s: &str, size: f32| -> Result<f32> {
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="90"><text x="4" y="66" font-family="Inter" font-weight="700" font-size="{size}" fill="#fff">{}</text></svg>"##, esc(s));
        let (w, _, px) = crate::render::rasterize(&svg, 1.0)?;
        Ok(px.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 20).map(|(i, _)| i as u32 % w).max().unwrap_or(0) as f32 - 3.0)
    };
    let mut plates = String::new();
    let mut y = 0.0;
    for (i, l) in lines.iter().enumerate().filter(|x| !x.1.is_empty()) {
        let base = if i == 0 { 58.0 } else { 40.0 };
        let pad = 22.0;
        let w = measure(l, base)?;
        let size = base * ((max - 2.0 * pad) / w).min(1.0);
        let (pw, ph) = (w * size / base + 2.0 * pad, size * 1.55);
        let (bg, ink) = if i == 0 { ("#0A0B09", "#FFFFFF") } else { ("#B8F400", "#0A0B09") };
        plates += &format!(r##"<rect x="0" y="{y}" width="{pw}" height="{ph}" rx="14" fill="{bg}"/><text x="{pad}" y="{}" font-family="Inter" font-weight="700" font-size="{size}" fill="{ink}">{}</text>"##, y + ph / 2.0 + size * 0.36, esc(l));
        y += ph + 8.0;
    }
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{max}" height="{}">{plates}</svg>"##, y.max(1.0));
    let (w, h, px) = crate::render::rasterize(&svg, 1.0)?;
    let (x, y) = if frame == Frame::Wide { (64, out_h - h - 64) } else { (SAFE[0], TITLE_Y) };
    Ok(Layer { x, y, w, px })
}

fn blend(out: &mut [u8], w: u32, l: &Layer) {
    for (row, line) in l.px.chunks_exact(l.w as usize * 4).enumerate() {
        let o = ((l.y as usize + row) * w as usize + l.x as usize) * 3;
        for (d, s) in out[o..].chunks_exact_mut(3).zip(line.chunks_exact(4)) {
            let a = s[3] as u32;
            for c in 0..3 {
                d[c] = ((s[c] as u32 * a + d[c] as u32 * (255 - a)) / 255) as u8;
            }
        }
    }
}

/// How the picture goes into the clip.
struct Plan {
    /// the part of the source, in its pixels
    crop: Rect,
    /// its size in the clip
    inner: [u32; 2],
    out: [u32; 2],
    top: u32,
}

fn plan(p: &Probe, f: Frame) -> Plan {
    let shown = p.w as f64 * p.sar;
    // `ar`: width over height of the part that is shown, never more than there is
    let part = |ar: f64| -> Rect {
        let w = ((p.h as f64 * ar).min(shown) / p.sar) as i32 & !1;
        let h = ((w as f64 * p.sar / ar) as i32).min(p.h as i32) & !1;
        Rect { x: (p.w as i32 - w) / 2, y: (p.h as i32 - h) / 2, w, h }
    };
    match f {
        Frame::Vertical => Plan { crop: part(1.125), inner: [1080, 960], out: [1080, 1920], top: 520 },
        Frame::Close => Plan { crop: part(0.5625), inner: [1080, 1920], out: [1080, 1920], top: 0 },
        Frame::Wide => {
            let w = ((1080.0 * shown / p.h as f64) as u32).min(3840) & !1;
            Plan { crop: Rect { x: 0, y: 0, w: p.w as i32 & !1, h: p.h as i32 & !1 }, inner: [w, 1080], out: [w, 1080], top: 0 }
        }
    }
}

/// Fills the rows above and under the picture with a soft, darker enlargement of its middle.
fn fill(out: &mut [u8], pic: &[u8], pl: &Plan) {
    const GW: usize = 9;
    const GH: usize = 16;
    let [w, h] = pl.inner.map(|x| x as usize);
    // the middle 9:16 of the picture as a grid of means
    let (cw, x0) = (h * 9 / 16, (w - h * 9 / 16) / 2);
    let mut grid = [[[0f32; 3]; GW]; GH];
    for (gy, row) in grid.iter_mut().enumerate() {
        for (gx, cell) in row.iter_mut().enumerate() {
            let mut sum = [0u32; 3];
            let mut n = 0;
            for y in (gy * h / GH..(gy + 1) * h / GH).step_by(6) {
                for x in (x0 + gx * cw / GW..x0 + (gx + 1) * cw / GW).step_by(6) {
                    let o = (y * w + x) * 3;
                    (0..3).for_each(|c| sum[c] += pic[o + c] as u32);
                    n += 1;
                }
            }
            (0..3).for_each(|c| cell[c] = sum[c] as f32 / n.max(1) as f32 * 0.42);
        }
    }
    let [ow, oh] = pl.out.map(|x| x as usize);
    let at = |v: usize, size: usize, cells: usize| {
        let f = ((v as f32 + 0.5) / size as f32 * cells as f32 - 0.5).clamp(0.0, cells as f32 - 1.0);
        let i = (f as usize).min(cells - 2);
        (i, f - i as f32)
    };
    let cols: Vec<(usize, f32)> = (0..ow).map(|x| at(x, ow, GW)).collect();
    for y in (0..pl.top as usize).chain(pl.top as usize + h..oh) {
        let (gy, fy) = at(y, oh, GH);
        let mut line = [[0f32; 3]; GW];
        for (gx, c) in line.iter_mut().enumerate() {
            (0..3).for_each(|k| c[k] = grid[gy][gx][k] * (1.0 - fy) + grid[gy + 1][gx][k] * fy);
        }
        for (px, &(gx, fx)) in out[y * ow * 3..(y + 1) * ow * 3].chunks_exact_mut(3).zip(&cols) {
            (0..3).for_each(|k| px[k] = (line[gx][k] * (1.0 - fx) + line[gx + 1][k] * fx) as u8);
        }
    }
}

// ---------------------------------------------------------------- one clip

/// A finished clip and what the check of the file said.
#[derive(Debug, Clone, Serialize)]
pub struct Made {
    pub file: PathBuf,
    pub title: String,
    /// where the clip starts in the source, and how long it is
    pub from: f64,
    pub secs: f64,
    pub mark: f64,
    pub placed: Option<Placed>,
    pub problems: Vec<String>,
}

/// Start and end in the file: the moment with its lead and tail, both edges moved to a quiet spot of the sound.
fn edges(t: &Tools, file: &Path, p: &Probe, s: &Spot) -> Result<(f64, f64, Vec<i16>)> {
    let at = s.at.context("this moment is not in the file")?;
    let pad = 1.2;
    let from = (at - s.m.lead).max(0.0);
    let to = (at + s.m.tail).min(p.secs);
    if !p.audio {
        return Ok((from, to - from, vec![]));
    }
    let base = (from - pad).max(0.0);
    let pcm = sound(t, file, base, to + pad - base)?;
    // later at the start and at the end by a little: never into the move, never before the reaction
    let a = quiet(&pcm, from - base - 0.8, from - base + 0.4).unwrap_or(from - base).max(0.0);
    let b = quiet(&pcm, to - base - 0.3, to - base + 0.9).unwrap_or(to - base);
    let b = b.min(a + super::LENGTH[1]);
    let cut = |x: f64| ((x * RATE as f64) as usize * 2).min(pcm.len());
    let mut pcm = pcm[cut(a)..cut(b)].to_vec();
    // 12 ms in and out, so that no cut clicks
    let n = (RATE * 12 / 1000).min(pcm.len() / 4);
    let len = pcm.len() / 2;
    for i in 0..n {
        let g = i as f32 / n as f32;
        for c in 0..2 {
            for k in [i * 2 + c, (len - 1 - i) * 2 + c] {
                pcm[k] = (pcm[k] as f32 * g) as i16;
            }
        }
    }
    Ok((base + a, b - a, pcm))
}

fn one(t: &Tools, file: &Path, p: &Probe, s: &Spot, frame: Frame, out: &Path, step: &dyn Fn(f32) -> bool) -> Result<(f64, f64)> {
    let (from, dur, pcm) = edges(t, file, p, s)?;
    let pl = plan(p, frame);
    let top = title(&s.m.title, frame, pl.out[1])?;
    let snd = out.with_extension("wav");
    let mut af = None;
    if !pcm.is_empty() {
        std::fs::write(&snd, wav(&pcm))?;
        af = loudness(t, &snd)?.map(|x| x.1);
    }
    let mut c = t.ff();
    let conv = if p.bt709 { ":in_color_matrix=bt709" } else { "" };
    let r = pl.crop;
    c.args(["-ss", &secs(from), "-i"]).arg(file).args(["-t", &secs(dur), "-an", "-sn", "-vf", &format!("crop={}:{}:{}:{},scale={}:{}:flags=lanczos{conv},format=rgb24", r.w, r.h, r.x, r.y, pl.inner[0], pl.inner[1]), "-r", "30"]).args(RAW_OUT);
    let mut dec = Running(c.spawn().context("could not start ffmpeg")?);
    let mut e = t.ff();
    e.args(["-y", "-f", "image2pipe", "-frame_size", &(pl.out[0] * pl.out[1] * 3).to_string(), "-c:v", "rawvideo", "-pixel_format", "rgb24", "-video_size", &format!("{}x{}", pl.out[0], pl.out[1]), "-framerate", "30", "-i", "pipe:0"]);
    if !pcm.is_empty() {
        e.arg("-i").arg(&snd).args(["-map", "0:v", "-map", "1:a"]);
        if let Some(f) = &af {
            e.args(["-af", f]);
        }
        e.args(["-c:a", "aac", "-b:a", "192k", "-ar", &RATE.to_string()]);
    }
    e.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]);
    e.args(["-c:v", "libx264", "-preset", "fast", "-crf", "18", "-g", "60", "-movflags", "+faststart"]).arg(out).stdin(Stdio::piped()).stderr(Stdio::piped());
    let mut enc = Running(e.spawn().context("could not start ffmpeg")?);
    let mut src = dec.0.stdout.take().unwrap();
    let mut dst = enc.0.stdin.take().unwrap();
    let size = |a: [u32; 2]| (a[0] * a[1] * 3) as usize;
    let mut pic = vec![0u8; size(pl.inner)];
    let mut full = vec![0u8; size(pl.out)];
    let total = (dur * FPS).round() as usize;
    let mut n = 0;
    while n < total && src.read_exact(&mut pic).is_ok() {
        let o = pl.top as usize * pl.out[0] as usize * 3;
        full[o..o + pic.len()].copy_from_slice(&pic);
        if frame == Frame::Vertical {
            fill(&mut full, &pic, &pl);
        }
        blend(&mut full, pl.out[0], &top);
        if dst.write_all(&full).is_err() {
            break;
        }
        n += 1;
        if n % 15 == 0 && !step(n as f32 / total.max(1) as f32) {
            bail!("Cancelled");
        }
    }
    drop(dst);
    let mut msg = vec![];
    if let Some(mut x) = enc.0.stderr.take() {
        let _ = x.read_to_end(&mut msg);
    }
    let ok = enc.0.wait()?.success();
    let _ = std::fs::remove_file(&snd);
    ensure!(ok, "ffmpeg: {}", last_line(&msg));
    ensure!(n * 10 >= total * 9, "the picture stops {:.1} seconds into the clip", n as f64 / FPS);
    Ok((from, n as f64 / FPS))
}

/// Looks at the finished file, not at what went into it. Returns what is wrong and leaves a sheet with a picture
/// every two seconds beside it.
pub fn check(t: &Tools, file: &Path, frame: Frame, want: f64, audio: bool) -> Result<Vec<String>> {
    let p = t.probe(file)?;
    let mut bad = vec![];
    if frame != Frame::Wide && (p.w, p.h) != (1080, 1920) {
        bad.push(format!("{} x {} instead of 1080 x 1920", p.w, p.h));
    }
    if (p.secs - want).abs() > 0.35 {
        bad.push(format!("{:.1} s long instead of {want:.1} s", p.secs));
    }
    let (w, h) = (270usize, 270 * p.h as usize / p.w as usize / 2 * 2);
    let mut c = t.ff();
    c.arg("-i").arg(file).args(["-an", "-vf", &format!("scale={w}:{h},format=rgb24"), "-r", "5"]).args(RAW_OUT);
    let b = t.output(c)?;
    let f: Vec<&[u8]> = b.chunks_exact(w * h * 3).collect();
    if f.is_empty() {
        bail!("the finished file has no picture");
    }
    // the picture itself, without title and fill
    let mid = |x: &'_ [u8]| x[w * 3 * (h * 45 / 100)..w * 3 * (h * 72 / 100)].iter().step_by(7).map(|&v| v as i32).collect::<Vec<_>>();
    let still: Vec<bool> = f.windows(2).map(|p| mid(p[0]).iter().zip(mid(p[1])).map(|(a, b)| (a - b).abs()).sum::<i32>() < mid(p[0]).len() as i32 / 5).collect();
    let mut run = 0;
    for (i, s) in still.iter().enumerate() {
        run = if *s { run + 1 } else { 0 };
        if run == 7 {
            bad.push(format!("the picture stands still at 0:{:02}", (i + 1).saturating_sub(7) / 5));
        }
    }
    let dark = |y: usize| f.iter().all(|x| x[y * w * 3..(y + 1) * w * 3].iter().all(|&v| v < 14));
    if dark(2) && dark(h / 20) || dark(h - 3) && dark(h - h / 20) {
        bad.push("black bars".into());
    }
    if f.iter().any(|x| mid(x).iter().all(|&v| v < 14)) {
        bad.push("a black picture".into());
    }
    if audio && !p.audio {
        bad.push("no sound".into());
    } else if p.audio {
        match loudness(t, file)? {
            None => bad.push("the sound is silent".into()),
            Some((l, _)) if (l - LOUDNESS).abs() > 2.5 => bad.push(format!("{l:.1} LUFS instead of {LOUDNESS:.0}")),
            _ => {}
        }
    }
    let pics: Vec<&&[u8]> = f.iter().step_by(10).collect();
    let mut sheet = image::RgbImage::new((pics.len() * (w + 6)) as u32, h as u32);
    for (i, x) in pics.iter().enumerate() {
        if let Some(im) = image::RgbImage::from_raw(w as u32, h as u32, x.to_vec()) {
            image::imageops::replace(&mut sheet, &im, (i * (w + 6)) as i64, 0);
        }
    }
    let dir = file.parent().unwrap_or(Path::new(".")).join("check");
    std::fs::create_dir_all(&dir)?;
    sheet.save(dir.join(file.with_extension("jpg").file_name().unwrap()))?;
    Ok(bad)
}

fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    s.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-").chars().take(40).collect()
}

/// Longest joined video, in seconds: the same file goes on every network.
const REEL: f64 = 90.0;

pub struct Cut {
    pub clips: Vec<Made>,
    /// the clips one after the other, the strongest of them when all are too long
    pub reel: Option<PathBuf>,
    pub dir: PathBuf,
}

/// Cuts every spot that is in the file into `dir`. What was there before moves to `dir/older`.
pub fn cut(t: &Tools, file: &Path, p: &Probe, m: &Match, spots: &[Spot], frame: Frame, dir: &Path, say: Say) -> Result<Cut> {
    let todo: Vec<&Spot> = spots.iter().filter(|s| s.at.is_some()).collect();
    ensure!(!todo.is_empty(), "None of the chosen moments is in this file");
    std::fs::create_dir_all(dir)?;
    set_aside(dir)?;
    let mut clips: Vec<Made> = vec![];
    let mut text = String::new();
    for (i, s) in todo.iter().enumerate() {
        let line = format!("Cutting {} of {}: {}", i + 1, todo.len(), s.m.title[0]);
        let part = |f: f32| (i as f32 + f) / todo.len() as f32;
        ensure!(say(&line, part(0.0)), "Cancelled");
        let out = dir.join(format!("{:02}_{}.mp4", i + 1, slug(&format!("{} {}", s.m.minute, s.m.title[0]))));
        let r = one(t, file, p, s, frame, &out, &|f| say(&line, part(f * 0.9)));
        if r.is_err() {
            let _ = std::fs::remove_file(&out);
        }
        let (from, secs) = r.with_context(|| s.m.title[0].clone())?;
        let problems = check(t, &out, frame, secs, p.audio)?;
        text += &format!("=== {} ===\n{}\n", out.file_name().unwrap().to_string_lossy(), super::captions(m, &s.m));
        clips.push(Made { file: out, title: s.m.title[0].clone(), from, secs, mark: s.m.mark, placed: s.placed, problems });
    }
    std::fs::write(dir.join("captions.txt"), text)?;
    std::fs::write(dir.join("clips.json"), serde_json::to_string_pretty(&serde_json::json!({ "source": file, "frame": frame, "clips": clips, "not_checked": "Nobody has listened to the sound." }))?)?;
    ensure!(say("Joining the clips", 1.0), "Cancelled");
    let reel = if clips.len() > 1 { join(t, &clips, dir).map(Some)? } else { None };
    Ok(Cut { clips, reel, dir: dir.to_path_buf() })
}

fn join(t: &Tools, clips: &[Made], dir: &Path) -> Result<PathBuf> {
    let mut best: Vec<usize> = (0..clips.len()).collect();
    best.sort_by(|&a, &b| clips[b].mark.total_cmp(&clips[a].mark).then(a.cmp(&b)));
    let mut total = 0.0;
    let mut take: Vec<usize> = best.into_iter().filter(|&i| total + clips[i].secs <= REEL && { total += clips[i].secs; true }).collect();
    take.sort();
    let list = dir.join("reel.txt");
    // names only, from the same folder: nothing in them needs escaping
    std::fs::write(&list, take.iter().map(|&i| format!("file {}\n", clips[i].file.file_name().unwrap().to_string_lossy())).collect::<String>())?;
    let out = dir.join("reel.mp4");
    let mut c = t.ff();
    c.args(["-y", "-f", "concat", "-safe", "0", "-i"]).arg(&list).args(["-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]).arg(&out);
    let r = t.output(c);
    let _ = std::fs::remove_file(&list);
    r?;
    Ok(out)
}

/// Nothing is deleted: the files of an earlier cut go to `older/<n>`.
fn set_aside(dir: &Path) -> Result<()> {
    let old: Vec<PathBuf> = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != "older")).collect();
    if old.is_empty() {
        return Ok(());
    }
    let to = (1..).map(|n| dir.join("older").join(n.to_string())).find(|p| !p.exists()).unwrap();
    std::fs::create_dir_all(&to)?;
    for p in old {
        std::fs::rename(&p, to.join(p.file_name().unwrap()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(parse_times("12:30, 1:14:05").unwrap(), [750.0, 4445.0]);
        assert!(parse_times("12.30").is_err() && parse_times("1:10:00, 12:30").is_err() && parse_times("a:b").is_err());
        assert!(parse_times("").unwrap().is_empty());
    }

    #[test]
    fn quiet_spot() {
        let pcm: Vec<i16> = (0..RATE * 2).flat_map(|i| [if (RATE..RATE + RATE / 5).contains(&i) { 10 } else { if i % 2 == 0 { 9000 } else { -9000 } }; 2]).collect();
        let q = quiet(&pcm, 0.0, 2.0).unwrap();
        assert!((1.04..1.16).contains(&q), "{q}");
    }

    #[test]
    fn the_framing_fits_every_source() {
        for (w, h, sar) in [(1920, 1080, 1.0), (1280, 720, 1.0), (720, 576, 16.0 / 15.0), (720, 576, 64.0 / 45.0), (3840, 2160, 1.0), (640, 480, 1.0)] {
            let p = Probe { w, h, sar, secs: 1.0, audio: true, bt709: false };
            for f in [Frame::Vertical, Frame::Close, Frame::Wide] {
                let pl = plan(&p, f);
                let r = pl.crop;
                assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= w as i32 && r.y + r.h <= h as i32);
                // nothing is stretched
                let (a, b) = (r.w as f64 * sar / r.h as f64, pl.inner[0] as f64 / pl.inner[1] as f64);
                assert!((a / b - 1.0).abs() < 0.02, "{w}x{h} {f:?}: {a} {b}");
            }
        }
    }

    #[test]
    fn the_title_stays_in_the_safe_zone() {
        let l = title(&["W".repeat(32), "90+12' Mönchengladbach v Hoffenheim".into()], Frame::Vertical, 1920).unwrap();
        let h = l.px.len() as u32 / 4 / l.w;
        assert!(l.x >= SAFE[0] && l.x + l.w <= SAFE[2] && l.y == TITLE_Y && l.y + h < 520);
    }
}
