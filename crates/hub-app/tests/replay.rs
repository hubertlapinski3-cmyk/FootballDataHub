//! Goal replays and the match list on the bundled sample (Spain v England, 14 July 2024).

use hub_app::library::{self, Source};
use hub_app::replay::{self, SetPiece};
use hub_app::{App, Screen};
use matchhub::model::{Match, Restart, ShotOutcome, Side};

fn sample(name: &str) -> (std::path::PathBuf, std::path::PathBuf, Match, serde_json::Value) {
    let root = std::env::temp_dir().join(format!("datahub_replay_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    library::Library::open(&root); // writes the palette stamp, so the reports built next are kept
    let id = library::build_match(&root, Source::Sample, false, None, None, Default::default()).unwrap();
    let dir = library::report_dir(&root, &id);
    let m = matchhub::catalog::read_packet(&dir.join(library::PACKET_FILE)).unwrap();
    let a = serde_json::from_slice(&std::fs::read(dir.join("analysis.json")).unwrap()).unwrap();
    (root, dir, m, a)
}

#[test]
fn every_goal_ends_between_the_posts_of_the_right_goal() {
    let (root, _, m, a) = sample("goals");
    let plays = replay::plays(&m, Some(&a));
    let goals: Vec<_> = plays.iter().filter(|p| p.goal).collect();
    assert_eq!(goals.iter().map(|p| (p.side, p.scorer.as_str(), p.minute.as_str())).collect::<Vec<_>>(), [(0, "Williams", "47'"), (1, "Palmer", "73'"), (0, "Oyarzabal", "86'")]);
    for p in &goals {
        let b = p.ball_at(p.hit_t);
        let line = if p.side == 0 { 105.0 } else { 0.0 };
        assert!((b[0] - line).abs() < 0.8, "{} crosses the goal line, not {b:?}", p.scorer);
        assert!((b[1] - 34.0).abs() < 3.66 && b[2] < 2.44, "{} between the posts: {b:?}", p.scorer);
        assert_eq!(p.actors.len(), 22, "{}: both elevens", p.scorer);
    }
    for p in &plays {
        assert!(p.shot_t < p.hit_t && p.hit_t < p.dur);
        assert!(p.actors.iter().all(|a| a.pos.len() == p.ball.len()));
        assert!(p.ball.iter().flatten().chain(p.actors.iter().flat_map(|a| a.pos.iter().flatten())).all(|v| v.is_finite()));
        // nobody covers the ground faster than a sprinter with some allowance for the time that is made up
        for a in p.actors.iter().filter(|a| !a.keeper && !a.involved) {
            let top = a.pos.windows(31).map(|w| (w[30][0] - w[0][0]).hypot(w[30][1] - w[0][1])).fold(0.0f32, f32::max);
            assert!(top < 12.0, "{} runs {top:.1} m in a second", a.name);
        }
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn dead_balls_have_their_own_line_up() {
    let (root, _, mut m, a) = sample("dead");
    let shots: Vec<usize> = a["goals"].as_array().unwrap().iter().map(|g| g["shot"].as_u64().unwrap() as usize).collect();
    let e = &mut m.events[shots[2]];
    (e.x, e.y, e.restart) = (94.0, 34.0, Some(Restart::Penalty));
    e.shot.as_mut().unwrap().penalty = true;
    let e = &mut m.events[shots[1]];
    (e.x, e.y, e.restart) = (80.0, 28.0, Some(Restart::FreeKick));
    let plays = replay::plays(&m, Some(&a));
    let (pen, kick) = (&plays[2], &plays[1]);
    assert_eq!((pen.set, kick.set), (SetPiece::Penalty, SetPiece::FreeKick));
    // everyone but the taker and the keeper is outside the area when the penalty is struck
    let t = pen.shot_t - 0.05;
    for a in pen.actors.iter().filter(|a| !a.involved && !a.keeper) {
        assert!(a.at(t)[0] < 105.0 - 16.0, "{} stands in the area at {:?}", a.name, a.at(t));
    }
    let keeper = pen.actors.iter().find(|a| a.keeper && a.side == 1).unwrap();
    assert!(keeper.at(t)[0] > 104.0, "on the line: {:?}", keeper.at(t));
    // the wall is four men nine metres from the ball
    let t = kick.shot_t - 0.05;
    let ball = kick.ball_at(t);
    let wall = kick.actors.iter().filter(|a| a.side == 0 && !a.keeper && ((a.at(t)[0] - ball[0]).hypot(a.at(t)[1] - ball[1]) - 9.4).abs() < 1.0).count();
    assert_eq!(wall, 4);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn added_time_and_own_goals_are_named() {
    let (root, _, mut m, _) = sample("minutes");
    let i = m.events.iter().position(|e| e.shot.as_ref().is_some_and(|s| s.outcome == ShotOutcome::Goal)).unwrap();
    let e = &mut m.events[i];
    (e.period, e.minute) = (1, 46);
    assert_eq!(e.label_minute(), "45+2'");
    (e.period, e.minute) = (2, 46);
    assert_eq!(e.label_minute(), "47'");
    (e.period, e.minute) = (2, 93);
    assert_eq!(e.label_minute(), "90+4'");
    e.shot.as_mut().unwrap().own_goal = true;
    assert_eq!(m.goals_timeline().iter().find(|g| g.1.id == m.events[i].id).unwrap().0, Side::Away, "an own goal counts for the other side");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn open_screens_follow_their_match_when_the_list_changes() {
    let (root, dir, _, _) = sample("relist");
    // a second, newer report beside the sample
    let copy = library::report_dir(&root, "copy-1");
    std::fs::create_dir_all(&copy).unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, root.clone());
    app.data.refresh_started = true;
    app.stack = vec![Screen::Home, Screen::Hub(0), Screen::Report(0)];
    app.compare.left = Some((0, 1));
    let mut s: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("summary.json")).unwrap()).unwrap();
    s["id"] = "copy-1".into();
    s["built_at"] = "2099-01-01T00:00:00Z".into();
    std::fs::write(copy.join("summary.json"), s.to_string()).unwrap();
    let id = app.lib.entries[0].s.id.clone();
    app.build.lock().unwrap().done = Some("copy-1".into());
    app.open_on_done = true;
    ctx.run_ui(Default::default(), |ui| app.frame(ui)).textures_delta.clear();
    assert_eq!(app.lib.entries.len(), 2);
    let at = app.lib.entries.iter().position(|e| e.s.id == id).unwrap();
    assert_eq!(at, 1, "the newer report comes first");
    assert_eq!(app.stack, vec![Screen::Home, Screen::Hub(1), Screen::Report(1)], "the reader stays in the report they had open");
    assert_eq!(app.compare.left, Some((1, 1)));
    let _ = std::fs::remove_dir_all(root);
}
