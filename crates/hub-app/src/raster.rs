//! Background SVG -> texture rasterisation with a small texture cache.
//! Boards are stored as SVG and rasterised on demand at the needed scale.

use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

const CREST: &str = "crest|";
const FACE: &str = "face|";

/// What a worker makes: a board from its SVG at a scale, or a club crest from its image file.
enum Kind {
    Board(f32),
    Crest,
    Face,
}

struct Job {
    key: String,
    path: PathBuf,
    kind: Kind,
}

/// Crest textures handed to the graphics card in one frame: a screen full of new clubs never stalls it.
const CRESTS_PER_FRAME: usize = 8;

pub struct Raster {
    tx: Sender<Job>,
    rx: Receiver<(String, Result<ColorImage, String>)>,
    pending: HashSet<String>,
    pub textures: HashMap<String, TextureHandle>,
    pub errors: HashMap<String, String>,
    order: Vec<String>,
    budget: usize,
    /// club and match crests by key, with the time each arrived (it fades in); None = there is no file
    crests: HashMap<String, Option<(TextureHandle, f64)>>,
}

impl Raster {
    pub fn new(ctx: &egui::Context, workers: usize) -> Raster {
        let (tx, jrx) = channel::<Job>();
        let (rtx, rx) = channel();
        let jrx = std::sync::Arc::new(std::sync::Mutex::new(jrx));
        for _ in 0..workers.max(1) {
            let jrx = jrx.clone();
            let rtx = rtx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || loop {
                let job = { jrx.lock().unwrap().recv() };
                let Ok(job) = job else { break };
                let r = match job.kind {
                    Kind::Board(scale) => std::fs::read_to_string(&job.path).map_err(|e| e.to_string()).and_then(|svg| {
                        matchhub::render::rasterize(&svg, scale).map_err(|e| e.to_string()).map(|(w, h, px)| ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px))
                    }),
                    Kind::Face => image::open(&job.path).map_err(|e| e.to_string()).map(|i| {
                        let i = i.to_rgba8();
                        ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i)
                    }),
                    Kind::Crest => image::open(&job.path).map_err(|e| e.to_string()).map(|i| crate::screens::crest_image(&i.to_rgba8())),
                };
                let _ = rtx.send((job.key, r));
                ctx.request_repaint();
            });
        }
        Raster { tx, rx, pending: HashSet::new(), textures: HashMap::new(), errors: HashMap::new(), order: vec![], budget: 90, crests: HashMap::new() }
    }

    /// Returns the texture if ready, otherwise queues it.
    pub fn get(&mut self, path: PathBuf, scale: f32) -> Option<TextureHandle> {
        let key = format!("{}@{scale:.2}", path.display());
        if let Some(t) = self.textures.get(&key) {
            return Some(t.clone());
        }
        if !self.pending.contains(&key) && !self.errors.contains_key(&key) {
            self.pending.insert(key.clone());
            let _ = self.tx.send(Job { key, path, kind: Kind::Board(scale) });
        }
        None
    }

    /// A crest and how far it has faded in (0 to 1), read and decoded off the interface thread. None while it
    /// loads and when there is no file; a missing file is asked for once, not on every frame.
    pub fn crest(&mut self, key: &str, path: impl FnOnce() -> PathBuf, now: f64) -> Option<(TextureHandle, f32)> {
        self.small(key, path, now, Kind::Crest)
    }

    /// A player's portrait, whole; loads and fades in like a crest.
    pub fn face(&mut self, id: u64, path: impl FnOnce() -> PathBuf, now: f64) -> Option<(TextureHandle, f32)> {
        self.small(&format!("{FACE}{id}"), path, now, Kind::Face)
    }

    /// Forget the portraits that were not there, so files that arrived since are found.
    pub fn forget_faces(&mut self) {
        self.crests.retain(|k, t| t.is_some() || !k.starts_with(FACE));
    }

    fn small(&mut self, key: &str, path: impl FnOnce() -> PathBuf, now: f64, kind: Kind) -> Option<(TextureHandle, f32)> {
        if let Some(c) = self.crests.get(key) {
            return c.as_ref().map(|(t, at)| (t.clone(), ((now - at) / 0.15).clamp(0.0, 1.0) as f32));
        }
        let key = format!("{CREST}{key}");
        if !self.pending.contains(&key) {
            self.pending.insert(key.clone());
            let _ = self.tx.send(Job { key, path: path(), kind });
        }
        None
    }

    /// Forget the crests, so files that arrived since are found.
    pub fn forget_crests(&mut self) {
        self.crests.clear();
    }

    pub fn is_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut crests = 0;
        while crests < CRESTS_PER_FRAME {
            let Ok((key, r)) = self.rx.try_recv() else { break };
            self.pending.remove(&key);
            if let Some(k) = key.strip_prefix(CREST) {
                let t = r.ok().map(|img| (ctx.load_texture(k, img, crate::screens::CREST_TEX), ctx.input(|i| i.time)));
                crests += t.is_some() as usize;
                self.crests.insert(k.to_string(), t);
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
                continue;
            }
            match r {
                Ok(img) => {
                    let t = ctx.load_texture(&key, img, TextureOptions::LINEAR);
                    self.textures.insert(key.clone(), t);
                    self.order.push(key);
                    // evict oldest big textures first
                    while self.order.len() > self.budget {
                        let k = self.order.remove(0);
                        self.textures.remove(&k);
                    }
                }
                Err(e) => {
                    self.errors.insert(key, e);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.textures.clear();
        self.order.clear();
        self.errors.clear();
        self.crests.clear();
    }
}
