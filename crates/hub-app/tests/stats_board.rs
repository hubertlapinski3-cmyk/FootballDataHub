//! Opens every view of the stats board with a real match, headlessly, and drives it with a pointer and keys.
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use hub_app::screens::HubTab;
use hub_app::{App, Screen};
use std::path::PathBuf;

struct Hand {
    app: App,
    ctx: egui::Context,
    size: egui::Vec2,
    time: f64,
}
impl Hand {
    fn new(dir: PathBuf, size: [f32; 2]) -> Hand {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, dir);
        app.prefs.onboarded = true;
        app.lib.reload();
        app.stack = vec![Screen::Home, Screen::Hub(0)];
        let mut h = Hand { app, ctx, size: size.into(), time: 1.0 };
        h.frame(vec![]);
        for _ in 0..400 {
            if h.app.hub_data.is_some() && !h.app.hub_pending() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
            h.frame(vec![]);
        }
        assert!(h.app.hub_data.is_some() && !h.app.hub_pending(), "the match was not read: {:?}, {} matches", h.app.stack, h.app.lib.entries.len());
        h.app.hub_tab = HubTab::Boards;
        h.frame(vec![]);
        h
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        self.ctx.run_ui(input, |ui| app.frame(ui)).textures_delta.clear();
    }
    fn click(&mut self, pos: Pos2) {
        for pressed in [true, false] {
            self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.frame(vec![]);
    }
    fn key(&mut self, key: Key) {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    }
}

#[test]
fn every_view_opens_and_the_time_line_runs() {
    let dir = std::env::temp_dir().join(format!("datahub_stats_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // the first start sets the folder up
    drop(App::new(&egui::Context::default(), dir.clone()));
    hub_app::library::build_match(&dir, hub_app::library::Source::Sample, false, None, None, Default::default()).unwrap();
    // more matches of the competition, so the season views have something to compare with
    let store = dir.join("cache").join("team_match.jsonl");
    let rows = std::fs::read_to_string(&store).unwrap();
    std::fs::write(&store, format!("{rows}{}", rows.replace("sb-3943043", "other"))).unwrap();

    for size in [[1600.0, 900.0], [1000.0, 760.0], [412.0, 2600.0]] {
        let mut h = Hand::new(dir.clone(), size);
        let slot = h.app.hub_data.as_ref().unwrap().2.clone();
        let d = &slot.get().unwrap().stats;
        assert_eq!(d.views.len(), 28, "{:?}", d.views.iter().map(|v| v.key).collect::<Vec<_>>());
        // every board of the report has its view, but the player cards, which have their own page
        for b in h.app.lib.entries[0].s.boards.iter().filter(|b| !b.empty && !b.id.starts_with("31_")) {
            assert!(d.views.iter().any(|v| v.boards.iter().any(|x| b.id.starts_with(x.0))), "no view shows {}", b.id);
        }
        let shots = d.views.iter().find(|v| v.key == "shots").unwrap();
        for k in 0..2 {
            assert_eq!(shots.marks().iter().filter(|m| m.side == k).count(), [16, 9][k]);
            let goals = shots.marks().iter().filter(|m| m.side == k && shots.layers()[m.layer].name == "Goal").count();
            assert_eq!(goals, [2, 1][k]);
        }
        // every view, page and team is drawn, with the pointer over it
        for v in &d.views {
            for side in [None, Some(0), Some(1)] {
                h.app.stats.open(v.key);
                h.app.stats.side = side;
                for part in 0..v.parts.len().max(1) {
                    h.app.stats.part = part;
                    for t in [None, Some(0.0), Some(50.0)] {
                        h.app.stats.t = t;
                        h.frame(vec![]);
                        let r = h.app.stats.board.unwrap();
                        assert!(r.width() > 250.0 && r.right() <= size[0] + 0.5, "{} at {size:?}: {r:?}", v.key);
                        h.frame(vec![Event::PointerMoved(r.center())]);
                    }
                }
            }
        }
        // play from the start, pause, step to the next stat
        h.app.stats.open("shots");
        h.frame(vec![]);
        h.key(Key::Space);
        assert!(h.app.stats.playing);
        for _ in 0..10 {
            h.frame(vec![]);
        }
        assert!(h.app.stats.t.is_some_and(|t| t > 0.5 && t < 40.0), "{:?}", h.app.stats.t);
        h.key(Key::Space);
        assert!(!h.app.stats.playing);
        // the time line goes where it is clicked
        let line = h.app.stats.line.unwrap();
        if line.bottom() < size[1] {
            h.click(line.center());
            assert!(h.app.stats.t.is_some_and(|t| (t - d.end / 2.0).abs() < 1.0), "{:?} of {}", h.app.stats.t, d.end);
        }
        h.key(Key::ArrowDown);
        assert_eq!((h.app.stats.view, h.app.stats.t), (d.views[1].key, None));
        h.key(Key::ArrowUp);
        assert_eq!(h.app.stats.view, d.views[0].key);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
