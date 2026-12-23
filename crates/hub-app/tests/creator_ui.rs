//! Draws a move on the creator's board with a real pointer, headlessly, on a computer window and on a phone.
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use hub_app::screens::{Sel, Tool};
use hub_app::{App, Screen};
use matchhub::creator::{self as mc, Creation, StepKind, Template};
use std::path::PathBuf;

struct Hand {
    app: App,
    ctx: egui::Context,
    size: egui::Vec2,
    time: f64,
    dir: PathBuf,
}
impl Hand {
    fn new(name: &str, size: [f32; 2], t: Template) -> Hand {
        let dir = std::env::temp_dir().join(format!("datahub_creator_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        mc::save(&dir, &Creation::new("one", t)).unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, dir.clone());
        app.prefs.onboarded = true;
        app.stack = vec![Screen::Home, Screen::Creator];
        let mut h = Hand { app, ctx, size: size.into(), time: 1.0, dir };
        for _ in 0..4 {
            h.frame(vec![], Modifiers::NONE);
        }
        h
    }
    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        self.time += 0.03;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        self.ctx.run_ui(input, |ui| app.frame(ui)).textures_delta.clear();
    }
    fn at(&self, p: mc::P2) -> Pos2 {
        self.app.creator.map.expect("the board was not drawn").to(p)
    }
    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }], Modifiers::NONE);
    }
    fn click(&mut self, p: mc::P2) {
        let q = self.at(p);
        self.button(q, true);
        self.button(q, false);
        // clear of the double click
        self.time += 0.6;
        self.app.creator.playing = false;
        self.frame(vec![], Modifiers::NONE);
    }
    fn drag(&mut self, pts: &[mc::P2]) {
        let q = self.at(pts[0]);
        self.button(q, true);
        for w in pts.windows(2) {
            for i in 1..=8 {
                let k = i as f32 / 8.0;
                let q = self.at([w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k]);
                self.frame(vec![Event::PointerMoved(q)], Modifiers::NONE);
            }
        }
        let q = self.at(*pts.last().unwrap());
        self.button(q, false);
        self.time += 0.6;
        self.app.creator.playing = false;
        self.frame(vec![], Modifiers::NONE);
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], modifiers);
        self.app.creator.playing = false;
    }
    fn work(&self) -> &Creation {
        self.app.creator.work.as_ref().unwrap()
    }
    fn place(&self, id: &str, t: f32) -> mc::P2 {
        self.app.creator.sim.pos(self.work().index(id).unwrap(), t)
    }
}

fn draws_a_move(name: &str, size: [f32; 2]) {
    let mut h = Hand::new(name, size, Template::Attack);
    assert!(h.work().steps.is_empty());
    let owner = h.work().owner.clone();
    let side = h.work().actor(&owner).unwrap().side;
    let mate = h.work().players.iter().find(|p| p.side == side && !p.keeper && p.id != owner).unwrap().id.clone();

    // a dribble with the ball, a run without it, a pass to feet, a pass into space, a shot
    h.key(Key::D, Modifiers::NONE);
    assert_eq!(h.app.creator.tool, Tool::Dribble);
    let a = h.place(&owner, 0.0);
    h.drag(&[a, [a[0] + 6.0, a[1] + 1.0]]);
    assert_eq!(h.work().steps.len(), 1, "the dribble");
    assert_eq!(h.work().steps[0].kind, StepKind::Dribble);

    h.key(Key::R, Modifiers::NONE);
    h.app.creator.t = 0.5;
    let b = h.place(&mate, 0.5);
    h.drag(&[b, [b[0] + 5.0, b[1] + 3.0], [b[0] + 10.0, b[1] + 3.0]]);
    let s = h.work().steps[1].clone();
    assert_eq!((s.kind, s.player == mate, s.start), (StepKind::Run, true, 0.5));

    h.key(Key::P, Modifiers::NONE);
    let q = h.place(&mate, h.app.creator.sim.free);
    h.click(q);
    let s = h.work().steps[2].clone();
    assert_eq!((s.kind, s.receiver.as_deref(), s.path.len()), (StepKind::Pass, Some(mate.as_str()), 0));
    assert_eq!(h.work().owner_at_end().as_deref(), Some(mate.as_str()));

    h.key(Key::P, Modifiers::NONE);
    h.click([92.0, 62.0]);
    let s = h.work().steps[3].clone();
    assert_eq!((s.kind, s.path.len()), (StepKind::Pass, 1), "a pass into space");

    h.key(Key::S, Modifiers::NONE);
    h.click([105.0, 36.0]);
    assert!(h.work().has_shot());
    let n = h.work().steps.len();
    // nothing can follow the shot
    h.key(Key::P, Modifiers::NONE);
    h.click([80.0, 20.0]);
    assert_eq!(h.work().steps.len(), n);

    // back and forth
    h.key(Key::Z, Modifiers::COMMAND);
    assert!(!h.work().has_shot());
    h.key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(h.work().has_shot());

    // a player is moved in one step that one undo takes back
    h.key(Key::V, Modifiers::NONE);
    h.app.creator.t = 0.0;
    h.frame(vec![], Modifiers::NONE);
    let id = h.work().players.iter().find(|p| p.side != side && !p.keeper).unwrap().id.clone();
    let c = h.place(&id, 0.0);
    h.drag(&[c, [c[0] - 3.0, c[1] - 9.0]]);
    let now = h.work().actor(&id).unwrap().at;
    assert!(mc::dist(now, [c[0] - 3.0, c[1] - 9.0]) < 0.6, "{c:?} -> {now:?}");
    assert_eq!(h.app.creator.sel, Sel::Player(id.clone()));
    h.key(Key::Z, Modifiers::COMMAND);
    assert!(mc::dist(h.work().actor(&id).unwrap().at, c) < 0.1);

    // it is on disk a moment later, and the other pages draw
    h.time += 1.0;
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(&mc::load(&h.dir, "one").unwrap(), h.work());
    for tab in 0..3 {
        h.app.creator.tab = tab;
        for i in 0..h.work().steps.len() {
            h.app.creator.sel = Sel::Step(i);
            h.frame(vec![], Modifiers::NONE);
        }
    }
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[test]
fn draws_a_move_on_a_computer() {
    draws_a_move("wide", [1600.0, 860.0]);
}
#[test]
fn draws_a_move_on_a_phone() {
    draws_a_move("phone", [412.0, 915.0]);
}

#[test]
fn leaving_the_screen_saves_at_once() {
    let mut h = Hand::new("leave", [1600.0, 860.0], Template::Example);
    h.app.creator.edit("name", 0.0, |c| c.name = "Corner routine".into());
    h.app.stack = vec![Screen::Home];
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(mc::load(&h.dir, "one").unwrap().name, "Corner routine");
    let _ = std::fs::remove_dir_all(&h.dir);
}

/// The whole way from a move to a video file. Slow and needs the video project's packages:
/// `cargo test -p hub-app --test creator_ui makes_the_video -- --ignored`, the file is copied to CREATED_OUT.
#[cfg(not(target_os = "android"))]
#[test]
#[ignore]
fn makes_the_video() {
    use hub_app::recap_video::{out_path, spawn_created, Format};
    let dir = std::env::temp_dir().join(format!("datahub_created_{}", std::process::id()));
    let state = Default::default();
    let mut c = Creation::new("sample", Template::Example);
    // everyone wears a designed character, each with another haircut
    let hair = ["afro", "boxbraids", "mohawkfan", "ponytail", "mullet", "hitop", "curtains", "pompadour"];
    let beard = ["full", "none", "goatee", "stubble"];
    let cast: Vec<_> = c
        .players
        .iter_mut()
        .filter(|p| !p.keeper)
        .enumerate()
        .map(|(i, p)| {
            let id = format!("c{i}");
            p.character = Some(id.clone());
            let look = serde_json::json!({ "hair": hair[i % hair.len()], "beardStyle": beard[i % beard.len()] });
            matchhub::characters::Character { id, name: format!("Designed {i}"), look: look.as_object().unwrap().clone(), player: None }
        })
        .collect();
    matchhub::characters::save(&dir, &cast).unwrap();
    let f = if std::env::var("CREATED_VERTICAL").is_ok() { Format::Vertical } else { Format::Wide };
    spawn_created(&dir, &c, f, &state, &egui::Context::default());
    while state.lock().unwrap().running {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    assert_eq!(state.lock().unwrap().error, None);
    let out = out_path(&dir, "sample", f);
    assert!(std::fs::metadata(&out).unwrap().len() > 100_000);
    if let Ok(to) = std::env::var("CREATED_OUT") {
        std::fs::copy(&out, to).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
