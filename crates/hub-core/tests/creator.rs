//! The action creator: a drawn move becomes tracks nobody could not run, and an input the 3D engine reads.
use matchhub::creator::*;

fn top_speed(v: &[P2]) -> f32 {
    v.windows(2).map(|w| dist(w[0], w[1]) * FPS).fold(0.0, f32::max)
}

#[test]
fn the_example_plays_as_drawn() {
    let mut c = Creation::new("ex", Template::Example);
    let steps = c.steps.len();
    c.normalise();
    assert_eq!(c.steps.len(), steps, "the example is a chain that can happen");
    let s = simulate(&c);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    let (t0, t1) = s.shot.expect("a shot");
    assert!(t0 > 2.0 && t0 < 9.0, "shot at {t0}");
    assert!(s.dur > t1);
    // everybody runs like a person, without jumps
    for (p, v) in c.players.iter().zip(&s.tracks) {
        assert!(top_speed(v) < 10.0, "{} at {:.1} m/s", p.id, top_speed(v));
    }
    // the ball never jumps, and is at the receiver when a pass arrives
    let jump = s.ball.windows(2).map(|w| dist([w[0][0], w[0][1]], [w[1][0], w[1][1]]) * FPS).fold(0.0, f32::max);
    assert!(jump < 45.0, "ball at {jump} m/s");
    for t in s.touches.iter().filter(|t| t.kind == StepKind::Pass) {
        let r = c.index(t.to.as_ref().unwrap()).unwrap();
        let b = s.ball_at(t.t1);
        assert!(dist(s.pos(r, t.t1), [b[0], b[1]]) < 1.6, "pass at {} arrives away from {}", t.t0, c.players[r].id);
    }
}

#[test]
fn a_pass_into_space_is_run_onto() {
    let mut c = Creation::new("x", Template::Attack);
    let mut s = Step::new(StepKind::Pass, "h10");
    s.receiver = Some("h7".into());
    s.path = vec![[88.0, 10.0]];
    c.steps.push(s);
    let sim = simulate(&c);
    let end = sim.pos(c.index("h7").unwrap(), sim.dur);
    assert!(dist(end, [88.0, 10.0]) < 0.1);
    assert!(top_speed(&sim.tracks[c.index("h7").unwrap()]) < 11.0);
    // too far to be there in time is said, not hidden
    c.steps[0].path = vec![[60.0, 60.0]];
    assert!(!simulate(&c).warnings.is_empty());
}

#[test]
fn a_pass_to_a_runner_meets_him() {
    let mut c = Creation::new("x", Template::Attack);
    let mut r = Step::new(StepKind::Run, "h11");
    r.path = vec![[96.0, 50.0]];
    c.steps.push(r);
    let mut s = Step::new(StepKind::Pass, "h10");
    s.receiver = Some("h11".into());
    s.start = 1.0;
    c.steps.push(s);
    let sim = simulate(&c);
    let t = &sim.touches[0];
    let (b, p) = (sim.ball_at(t.t1), sim.pos(c.index("h11").unwrap(), t.t1));
    assert!(dist([b[0], b[1]], p) < 0.6, "{b:?} {p:?}");
    assert!(p[0] > 78.0, "he was already running: {p:?}");
}

#[test]
fn the_rest_of_the_team_moves_with_the_ball_or_stands() {
    let mut c = Creation::new("x", Template::Full);
    let mut s = Step::new(StepKind::Pass, "h6");
    s.receiver = Some("h7".into());
    c.steps.push(s);
    let mut d = Step::new(StepKind::Dribble, "h7");
    d.path = vec![[98.0, 12.0]];
    c.steps.push(d);
    let sim = simulate(&c);
    let i = c.index("a5").unwrap();
    assert_eq!(sim.tracks[i][0].map(|v| v.round()), c.players[i].at.map(|v| v.round()), "starts where he was put");
    assert!(dist(sim.tracks[i][0], sim.pos(i, sim.dur)) > 1.5);
    for v in &sim.tracks {
        assert!(top_speed(v) < 9.0, "{}", top_speed(v));
    }
    c.shape = false;
    let sim = simulate(&c);
    assert!(dist(sim.tracks[i][0], sim.pos(i, sim.dur)) < 0.01);
}

#[test]
fn steps_stay_a_chain_when_players_or_steps_go() {
    let mut c = Creation::new("ex", Template::Example);
    c.remove_player("h9");
    assert!(c.steps.iter().filter(|s| s.on_ball()).all(|s| s.player == "h10"));
    assert!(c.steps.iter().all(|s| s.kind != StepKind::Pass));
    simulate(&c);
    let mut c = Creation::new("ex", Template::Example);
    c.steps.remove(1);
    c.normalise();
    assert!(c.steps.iter().filter(|s| s.on_ball()).all(|s| s.receiver.as_deref() != Some(s.player.as_str())));
    for id in c.players.iter().map(|p| p.id.clone()).collect::<Vec<_>>() {
        c.remove_player(&id);
        simulate(&c);
        props(&c, None);
    }
    assert!(c.steps.is_empty());
}

#[test]
fn words_steer_a_step() {
    let mut s = Step::new(StepKind::Shot, "h10");
    s.note = "First time, left foot, into the top far corner. Off the post!".into();
    assert!(read_note(&mut s, 0, [90.0, 20.0]));
    let k = s.shot.clone().unwrap();
    assert_eq!((k.body, k.outcome), (Body::Left, Outcome::Woodwork));
    assert!(k.u > 0.5, "from his right the far corner is the left one: {}", k.u);
    let mut s = Step::new(StepKind::Pass, "h10");
    s.note = "wait 1.5 seconds then chip it".into();
    read_note(&mut s, 0, [50.0, 30.0]);
    assert!(s.lofted && s.start == 1.5);
    let mut s = Step::new(StepKind::Run, "h10");
    s.note = "nothing it knows".into();
    assert!(!read_note(&mut s, 0, [50.0, 30.0]));
}

#[test]
fn the_video_input_has_everything_it_reads() {
    let chars = serde_json::json!({ "version": 1, "characters": [{ "id": "c1", "name": "El Toro", "look": { "hair": "mohawk" } }] });
    let mut c = Creation::new("ex", Template::Example);
    let i = c.index("h10").unwrap();
    c.players[i].character = Some("c1".into());
    let v = props(&c, Some(&chars));
    let v = &v["input"];
    assert_eq!(v["players"][i]["look"]["hair"], "mohawk");
    assert_eq!(v["recap"]["key_actions"][0]["kind"], "goal");
    assert_eq!(v["recap"]["key_actions"][0]["assist"], "h9");
    assert_eq!(v["actions"].as_array().unwrap().len(), 4);
    let n = v["created"]["ball"].as_array().unwrap().len();
    assert!(v["created"]["players"].as_object().unwrap().values().all(|t| t.as_array().unwrap().len() == n));
    // an attack of the away side leaves mirrored, so the scene always attacks one way
    let mut c = Creation::new("aw", Template::Full);
    c.owner = "a9".into();
    c.steps.push(Step::new(StepKind::Shot, "a9"));
    c.normalise();
    let v = props(&c, None);
    let b = &v["input"]["created"]["ball"];
    assert_eq!(v["input"]["created"]["att"], "away");
    assert!(b.as_array().unwrap().last().unwrap()[0].as_f64().unwrap() > 104.0);
}

#[test]
fn saved_and_read_again() {
    let root = std::env::temp_dir().join(format!("creator_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let c = Creation::new("ex-1", Template::Example);
    save(&root, &c).unwrap();
    assert_eq!(load(&root, "ex-1").unwrap(), c);
    assert_eq!(list(&root), vec![("ex-1".to_string(), c.name.clone())]);
    delete(&root, "ex-1");
    assert!(list(&root).is_empty());
    let mut bad = c;
    bad.id = "../up".into();
    assert!(save(&root, &bad).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_match_dresses_the_board_and_keeps_the_move() {
    let demo: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../video/examples/demo-input.json")).unwrap()).unwrap();
    let mut c = Creation::new("ex", Template::Example);
    let (steps, at) = (c.steps.clone(), c.players[0].at);
    assert_eq!(c.take_match(&demo), c.players.len());
    assert_eq!((c.steps.clone(), c.players[0].at), (steps, at));
    assert!(c.players.iter().all(|p| !p.name.starts_with("Player ")));
    assert_eq!(c.teams[1].name, "SV Nordhafen");
}

/// Writes the example the `Created` composition opens with: cargo test -p hub-core --test creator example_input -- --ignored
#[test]
#[ignore]
fn example_input() {
    let c = Creation::new("example", Template::Example);
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../video/examples/created-input.json"), props(&c, None).to_string()).unwrap();
}

/// A character saved by the designer is worn in the video exactly as designed.
#[test]
fn a_designed_character_plays() {
    use matchhub::characters::{save, Character};
    let dir = std::env::temp_dir().join(format!("datahub_cast_{}", std::process::id()));
    let look = serde_json::json!({ "hair": "mohawk", "beardStyle": "full" }).as_object().unwrap().clone();
    save(&dir, &[Character { id: "c7".into(), name: "El Toro".into(), look: look.clone(), player: None }]).unwrap();
    let mut c = Creation::new("cast", Template::Example);
    let id = c.players[0].id.clone();
    c.players[0].character = Some("c7".into());
    let v = props(&c, characters(&dir).as_ref());
    let p = v["input"]["players"].as_array().unwrap().iter().find(|p| p["id"] == id.as_str()).unwrap();
    for (k, x) in &look {
        assert_eq!(&p["look"][k], x);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
