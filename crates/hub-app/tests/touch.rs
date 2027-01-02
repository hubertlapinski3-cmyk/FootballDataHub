//! A finger on the phone: the bottom bar answers on every screen, and a drag up or down moves the page whatever it starts on.
use egui::{pos2, Event, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2};
use hub_app::{App, Screen};
use std::path::PathBuf;

struct Phone {
    app: App,
    ctx: egui::Context,
    size: Vec2,
    t: f64,
    /// what the last frame wrote, and where
    text: Vec<(String, Rect)>,
    /// the part of it that no scroll area hides
    seen: Vec<String>,
}

impl Phone {
    fn new(tag: &str) -> Phone {
        let dir = std::env::temp_dir().join(format!("datahub_touch_{}_{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hub-core/tests/fixtures/scout");
        std::fs::create_dir_all(dir.join("ingest/data")).unwrap();
        for f in ["catalog.json", "scout_index.json", "team_matches.json", "team_matches_history.json.gz"] {
            std::fs::copy(fx.join(f), dir.join("ingest/data").join(f)).unwrap();
        }
        hub_app::pretend_phone(true);
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, dir);
        app.prefs.onboarded = true;
        app.data.refresh_started = true;
        app.fantasy.plan_wait = true;
        app.fantasy.clock = Some("2027-01-02T12:00:00Z".parse().unwrap());
        app.fantasy_set(vec![], Default::default(), 0);
        let mut p = Phone { app, ctx, size: Vec2::new(412.0, 915.0), t: 1.0, text: vec![], seen: vec![] };
        p.idle(20);
        p
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.t += 1.0 / 60.0;
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.t), events, ..Default::default() };
        let app = &mut self.app;
        eframe::App::raw_input_hook(app, &self.ctx, &mut input);
        let mut out = self.ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
        fn walk(s: &egui::Shape, v: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => v.push((t.galley.text().to_string(), t.visual_bounding_rect())),
                egui::Shape::Vec(x) => x.iter().for_each(|s| walk(s, v)),
                _ => {}
            }
        }
        self.text.clear();
        self.seen.clear();
        for s in &out.shapes {
            let mut v = vec![];
            walk(&s.shape, &mut v);
            self.seen.extend(v.iter().filter(|t| s.clip_rect.contains(t.1.center())).map(|t| t.0.clone()));
            self.text.extend(v);
        }
    }
    fn idle(&mut self, n: usize) {
        (0..n).for_each(|_| self.frame(vec![]));
    }
    /// As winit reports a finger: the touch and a pointer that goes with it.
    fn finger(&mut self, phase: TouchPhase, at: Pos2) {
        let mut e = vec![Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1), phase, pos: at, force: None }, Event::PointerMoved(at)];
        if phase != TouchPhase::Move {
            e.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: phase == TouchPhase::Start, modifiers: Modifiers::NONE });
        }
        if phase == TouchPhase::End {
            e.push(Event::PointerGone);
        }
        self.frame(e);
    }
    fn tap(&mut self, at: Pos2) {
        self.finger(TouchPhase::Start, at);
        self.idle(3);
        self.finger(TouchPhase::End, at);
        self.idle(30);
    }
    fn drag(&mut self, from: Pos2, by: Vec2) {
        self.finger(TouchPhase::Start, from);
        for i in 1..=12 {
            self.finger(TouchPhase::Move, from + by * i as f32 / 12.0);
        }
        self.idle(12);
        self.finger(TouchPhase::End, from + by);
        self.idle(2);
    }
    fn at(&self, word: &str) -> Pos2 {
        self.text.iter().find(|t| t.0 == word).unwrap_or_else(|| panic!("no {word:?} in {:?}", self.text.iter().map(|t| &t.0).collect::<Vec<_>>())).1.center()
    }
    /// The place of a word in the bottom bar.
    fn bar(&self, word: &str) -> Pos2 {
        self.text.iter().find(|t| t.0 == word && t.1.top() > self.size.y - 60.0).unwrap_or_else(|| panic!("no {word} in the bar of {:?}: {:?}", self.app.screen(), self.text)).1.center()
    }
}

const BAR: [(&str, Screen); 6] = [("Home", Screen::Home), ("Matches", Screen::Matches), ("BVB", Screen::Bvb), ("Fantasy", Screen::Fantasy), ("Tables", Screen::Table), ("Compare", Screen::Compare)];

#[test]
fn every_screen_of_the_bottom_bar_opens_from_every_other() {
    let mut p = Phone::new("bar");
    for (from, a) in &BAR {
        for (to, b) in BAR.iter().filter(|x| x.0 != *from) {
            p.app.tab(a.clone());
            p.idle(30);
            p.tap(p.bar(to));
            assert!(p.app.screen() == *b, "{from} -> {to}: {:?}", p.app.stack);
        }
    }
}

#[test]
fn a_tap_counts_when_the_finger_rests_or_rolls_a_little() {
    let mut p = Phone::new("tap");
    for (dt, roll) in [(1.5, Vec2::ZERO), (0.0, Vec2::new(4.0, 6.0))] {
        p.app.tab(Screen::Table);
        p.idle(30);
        let at = p.bar("Fantasy");
        p.finger(TouchPhase::Start, at);
        p.t += dt;
        p.finger(TouchPhase::Move, at + roll);
        p.finger(TouchPhase::End, at + roll);
        p.idle(2);
        assert!(p.app.screen() == Screen::Fantasy, "{dt} s, {roll:?}");
    }
}

#[test]
fn a_drag_goes_the_way_the_finger_sets_off() {
    let mut p = Phone::new("drag");
    p.size.y = 560.0;
    // (screen, page of Tables, a word on something that scrolls sideways, a word that only the page moves)
    for (s, page, on, fixed) in [(Screen::Table, 0, "La Liga", "CLUB"), (Screen::Table, 0, "MP", "CLUB"), (Screen::Table, 1, "Passing", "Player or club"), (Screen::Table, 1, "MP", "Player or club"), (Screen::Home, 0, "La Liga", "50 league matches · season 2026-27"), (Screen::Fantasy, 0, "90'", "Official points and minutes of every matchday. The mark below (started, substitute, out) is known from matchday 10 on.")] {
        p.app.data.p_ui.page = page;
        p.app.tab(s.clone());
        p.idle(30);
        if s == Screen::Fantasy {
            p.app.fantasy.selected = p.app.fantasy.rated.iter().find(|x| x.name.ends_with("Olise")).map(|x| x.id);
            p.idle(3);
            while p.at(on).y > 300.0 {
                p.drag(pos2(200.0, 300.0), Vec2::new(0.0, -50.0));
                p.idle(60);
            }
        }
        let (a, f) = (p.at(on), p.at(fixed));
        // the newest matchday is in view, so this one goes back
        let dx = if s == Screen::Fantasy { 60.0 } else { -60.0 };
        p.drag(a, Vec2::new(dx, 8.0));
        assert!((p.at(fixed).y - f.y).abs() < 1.0, "{s:?} {on}: sideways moved the page");
        if s != Screen::Fantasy {
            assert!((p.at(on).x - a.x).abs() > 20.0, "{s:?} {on}: the row stayed where it was");
        }
        p.idle(90);
        p.drag(pos2(200.0, a.y), Vec2::new(8.0, -60.0));
        assert!(p.at(fixed).y < f.y - 40.0, "{s:?} {on}: the page did not follow the finger");
    }
}

#[test]
fn the_list_of_hits_is_as_high_after_a_search_without_one() {
    let mut p = Phone::new("finder");
    let count = |p: &Phone| p.seen.iter().filter(|t| t.starts_with("North")).count();
    p.app.open_search();
    p.idle(20);
    p.frame(vec![Event::Text("north".into())]);
    p.idle(20);
    let n = count(&p);
    assert!(n > 4, "{n}");
    p.frame(vec![Event::Text("zzz".into())]);
    p.idle(20);
    assert_eq!(count(&p), 0);
    for _ in 0..3 {
        p.frame(vec![Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    }
    p.idle(20);
    assert_eq!(count(&p), n);
}

#[test]
fn the_team_tab_says_what_waits_and_what_a_star_counts() {
    let mut p = Phone::new("team");
    p.app.tab(Screen::Fantasy);
    p.app.fantasy.past = Some(14);
    p.size.y = 3000.0;
    p.idle(3);
    // 89 and 196 points then, both Stars today
    for v in ["134", "294"] {
        p.at(v);
    }
    let id = |p: &Phone, n: &str| p.app.fantasy.rated.iter().find(|x| x.name.ends_with(n)).unwrap().id;
    let (maza, banzuzi, out) = (id(&p, "Maza"), id(&p, "Banzuzi"), id(&p, "Eggestein"));
    p.app.fantasy.past = None;
    p.app.fantasy_sub(banzuzi);
    p.app.fantasy_sub(maza);
    p.idle(3);
    assert!(p.text.iter().any(|t| t.0.contains("is still a Star but on the bench")));
    p.app.fantasy_trade(out);
    p.idle(3);
    p.tap(p.at("1 transfer not confirmed yet"));
    assert_eq!(p.app.fantasy.tab, 1);
}
