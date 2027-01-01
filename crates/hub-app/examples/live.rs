//! The real window with real OpenGL, driven by itself: opens the goal replays of the first match and saves what
//! the window shows. For checking the 3D stage, which the headless screenshots cannot draw.
//!
//! usage: live <data_dir> <out_dir> [play:view:seconds ...]   view: stand | goal | ball | above, seconds from the shot;
//! or 0:overview:0 for the match page and 0:players:0 for its players;
//! or 2:face:1 and 2:body:1 for character 2 of characters.json in the designer, with its page 1 (hair, beard, ...) open

use hub_app::screens::HubTab;
use hub_app::{App, Screen};
use std::path::PathBuf;

struct Live {
    app: App,
    out: PathBuf,
    shots: Vec<(usize, String, f32)>,
    at: usize,
    wait: usize,
    asked: bool,
    img: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
    began: std::time::Instant,
    frames: usize,
}

impl eframe::App for Live {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.set_zoom_factor(1.0);
        ctx.request_repaint();
        let character = self.shots.get(self.at).filter(|s| s.1 == "face" || s.1 == "body").cloned();
        if let Some((n, view, page)) = &character {
            if self.app.screen() != Screen::Designer {
                self.app.tab(Screen::Designer);
            }
            let d = &mut self.app.designer;
            (d.at, d.tab, d.whole) = (*n, *page as usize, view == "body");
            // the figure is unpacked on a worker first
            if !hub_app::figure_ready() {
                self.wait = 0;
            }
        } else if self.app.stack.len() == 1 {
            self.app.push(Screen::Hub(0));
        }
        if let Some(d) = self.app.hub_data.as_ref().filter(|_| character.is_none()).and_then(|d| d.2.get()) {
            if let Some((play, view, dt)) = self.shots.get(self.at).cloned() {
                if view == "overview" || view == "players" {
                    self.app.hub_tab = HubTab::Overview;
                    if view == "players" && self.app.stack.len() == 2 {
                        self.app.push(Screen::Players(0));
                    }
                } else {
                self.app.hub_tab = HubTab::Goals;
                let p = d.plays[play.min(d.plays.len() - 1)].clone();
                self.app.goal_play.show(play.min(d.plays.len() - 1), &view, (p.shot_t + dt).max(0.0));
                }
            }
        }
        self.app.frame(ui);
        self.wait += 1;
        self.frames += 1;
        if self.wait == 12 {
            if self.at == 0 && !self.asked {
                self.began = std::time::Instant::now();
                self.frames = 0;
            }
            let slot = self.img.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |i: std::sync::Arc<egui::ColorImage>| *slot.lock().unwrap() = Some(i))));
            self.asked = true;
        }
        let img = self.img.lock().unwrap().take();
        if let Some(img) = img {
            let px: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let (p, v, t) = &self.shots[self.at];
            let f = self.out.join(format!("live_{p}_{v}_{t}.png"));
            image::save_buffer(&f, &px, img.size[0] as u32, img.size[1] as u32, image::ColorType::Rgba8).unwrap();
            println!("{} stage error: {:?} {:?}", f.display(), self.app.stage.error(), self.app.designer.error());
            self.at += 1;
            self.wait = 0;
            if self.at >= self.shots.len() {
                println!("{:.1} ms a frame", self.began.elapsed().as_secs_f64() * 1000.0 / self.frames.max(1) as f64);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (data, out) = (PathBuf::from(&args[1]), PathBuf::from(&args[2]));
    std::fs::create_dir_all(&out).unwrap();
    let mut shots: Vec<(usize, String, f32)> = args[3..]
        .iter()
        .map(|a| {
            let mut p = a.split(':');
            (p.next().unwrap().parse().unwrap(), p.next().unwrap().to_string(), p.next().unwrap().parse().unwrap())
        })
        .collect();
    if shots.is_empty() {
        shots = vec![(0, "stand".into(), -1.0)];
    }
    // LIVE_SIZE=412x915: another window; LIVE_FLAT=1: as on a computer without 3D
    let size: Vec<f32> = std::env::var("LIVE_SIZE").unwrap_or_default().split('x').filter_map(|v| v.parse().ok()).collect();
    let size = if let [w, h] = size[..] { [w, h] } else { [1600.0, 900.0] };
    let mut opts = hub_app::native_options();
    opts.viewport = egui::ViewportBuilder::default().with_inner_size(size);
    eframe::run_native("Data Hub", opts, Box::new(move |cc| {
        let mut app = App::new(&cc.egui_ctx, data);
        app.prefs.onboarded = true;
        app.prefs.reduced_motion = true;
        app.stack = vec![Screen::Home];
        app.data.refresh_started = true;
        app.gl_stage = cc.gl.is_some() && std::env::var("LIVE_FLAT").is_err();
        Ok(Box::new(Live { app, out, shots, at: 0, wait: 0, asked: false, img: Default::default(), began: std::time::Instant::now(), frames: 0 }))
    }))
}
