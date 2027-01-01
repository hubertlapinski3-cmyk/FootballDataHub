//! Recap video data from a real packet: the actions export and the video input pass the workflow's
//! sanity checks (goals match the score, coordinates on the pitch, every chain id exported, team VAEP
//! equals the sum of the rows), offline.

use matchhub::model::*;
use std::collections::HashSet;
use std::path::PathBuf;

fn built() -> matchhub::BuildOutput {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scout/sample_packet.json.gz");
    let out = std::env::temp_dir().join(format!("datahub_recap_{}", std::process::id()));
    let opts = matchhub::BuildOptions { cache_dir: out.join("cache"), online: false, ..Default::default() };
    matchhub::build(&matchhub::Input::Packet(p), &opts, &matchhub::embedded_models(), &mut |_, _| {}).unwrap()
}

#[test]
fn actions_export_passes_the_checks() {
    let o = built();
    let rows = matchhub::recap::actions(&o.m, &o.a);
    assert!(rows.len() > 500, "{} rows", rows.len());
    assert!(rows.iter().all(|r| (0.0..=105.0).contains(&r.x) && (0.0..=68.0).contains(&r.y)));
    let goals = rows.iter().filter(|r| r.goal).count();
    let own = o.m.goals_timeline().iter().filter(|(_, e)| e.shot.as_ref().unwrap().own_goal).count();
    let score = (o.m.team(Side::Home).score + o.m.team(Side::Away).score) as usize;
    assert_eq!(goals + own, score, "goal rows match the score");
    for s in Side::both() {
        let side = if s == Side::Home { "home" } else { "away" };
        let sum: f64 = rows.iter().filter(|r| r.side == side).map(|r| r.vaep_off + r.vaep_def).sum();
        assert!((sum - o.a.t(s).vaep).abs() < 0.05 * o.a.t(s).vaep.abs().max(1.0), "{side}: rows {sum} vs team {}", o.a.t(s).vaep);
    }
}

#[test]
fn video_input_is_complete() {
    let o = built();
    let v = matchhub::recap::input(&o.m, &o.a, &o.theme, None);
    let i = &v["input"];
    let ids: HashSet<String> = i["actions"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect();
    let players: HashSet<String> = i["players"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect();
    let kas = i["recap"]["key_actions"].as_array().unwrap();
    assert!(!kas.is_empty() && kas.len() <= matchhub::recap::MAX_KEY_ACTIONS.max(kas.iter().filter(|k| k["kind"] == "goal").count()));
    for k in kas {
        let chain = k["chain"].as_array().unwrap();
        assert!(!chain.is_empty() && chain.len() <= 6);
        assert!(chain.iter().all(|c| ids.contains(c.as_str().unwrap())), "every chain id is exported");
        assert!(players.contains(k["player"].as_str().unwrap()));
    }
    let goals = kas.iter().filter(|k| k["kind"] == "goal").count();
    let own = o.m.goals_timeline().iter().filter(|(_, e)| e.shot.as_ref().unwrap().own_goal).count();
    assert_eq!(kas.iter().filter(|k| k["own_goal"] == true).count(), own, "own goals are marked");
    assert_eq!(goals, (o.m.team(Side::Home).score + o.m.team(Side::Away).score) as usize);
    // minutes are in order and the copy has a line per action
    let mins: Vec<u64> = kas.iter().map(|k| k["minute"].as_u64().unwrap()).collect();
    assert!(mins.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(i["copy"]["actions"].as_array().unwrap().len(), kas.len());
    assert!(players.contains(i["recap"]["player_of_match"]["player"].as_str().unwrap()));
    // two national teams, no colour source: their own colours, not the default red and yellow
    assert_eq!(i["match"]["away"]["kit"]["shirt"], "#f4f5f7", "England in white");
    assert_ne!(i["match"]["home"]["keeper"]["shirt"], i["match"]["away"]["keeper"]["shirt"]);
    // the 3D finish needs to know how every replayed shot was struck and where it went
    for r in i["actions"].as_array().unwrap().iter().filter(|r| r["kind"] == "shot") {
        assert!(["right", "left", "head", "other"].contains(&r["body"].as_str().unwrap()));
        assert!(r["outcome"].is_string());
        if r["goal"] == true {
            assert!(r["goal_u"].as_f64().is_some_and(|u| u.abs() <= 1.05), "a goal crosses the line between the posts: {r}");
        }
    }
    if let Ok(p) = std::env::var("RECAP_DUMP") {
        std::fs::write(p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
}

#[test]
fn portraits_change_the_figure_only_when_the_match_is_safe() {
    let dir = std::env::temp_dir().join(format!("datahub_recap_portraits_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("1.png"), b"\x89PNG placeholder").unwrap();
    let look = serde_json::json!({ "skin": "#c99a7c", "hair": "#3a2a1e", "cut": "short", "beard": 0.6 });
    let e = |name: &str, status: &str| serde_json::json!({ "name": name, "status": status, "file": "1.png", "look": look, "author": "A. Photographer", "licence": "CC BY-SA 4.0" });
    let index = serde_json::json!({ "version": 1, "players": { "1": e("Álvaro Example", "ok"), "2": e("Someone Else", "ok"), "3": e("Third Player", "unsure") } });
    std::fs::write(dir.join("index.json"), index.to_string()).unwrap();
    let p = |id: &str, name: &str| serde_json::json!({ "id": id, "name": name, "look": { "hair": "long", "facial": "moustache" } });
    let mut v = serde_json::json!({ "input": { "players": [p("p1", "Alvaro Example"), p("p2", "Second Player"), p("p3", "Third Player"), p("p4", "Not Listed")] } });
    assert_eq!(matchhub::recap::add_portraits(&mut v, &dir), 1);
    let ps = &v["input"]["players"];
    assert!(ps[0]["portrait"].as_str().unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(ps[0]["look"], serde_json::json!({ "hair": "short", "hairColor": "#3a2a1e", "skin": "#c99a7c", "beard": 0.6 }));
    assert_eq!(ps[0]["portraitCredit"], "A. Photographer, CC BY-SA 4.0");
    for i in 1..4 {
        assert!(ps[i]["portrait"].is_null(), "player {i} keeps the default figure");
        assert_eq!(ps[i]["look"]["hair"], "long");
    }
    assert_eq!(matchhub::recap::add_portraits(&mut v, &dir.join("missing")), 0);

    // a player with a hand-written look keeps his haircut and beard; only the skin tone comes from the photo
    let index = serde_json::json!({ "version": 1, "players": { "68574": e("Another Man", "ok"), "1000000068574": { "name": "Nico Williams", "status": "ok", "file": "1.png", "look": look }, "17620": e("Other Cucurella", "ok") } });
    std::fs::write(dir.join("index.json"), index.to_string()).unwrap();
    let mut v = serde_json::json!({ "input": { "players": [p("p68574", "Nico Williams"), p("p17620", "Somebody Else")] } });
    assert_eq!(matchhub::recap::add_portraits(&mut v, &dir), 1);
    let ps = &v["input"]["players"];
    assert_eq!((ps[0]["look"]["hair"].as_str(), ps[0]["look"]["skin"].as_str()), (Some("locs"), Some("#c99a7c")));
    let mut old = serde_json::json!({ "input": { "players": [p("p68574", "Nico Williams"), p("p17620", "Somebody Else")] } });
    assert_eq!((matchhub::recap::add_looks(&mut old), matchhub::recap::add_looks(&mut old)), (1, 0));
    assert!(ps[0]["portrait"].is_null(), "a photo without a known licence is never shown");
    assert!(ps[0]["look"]["beard"].is_null() && ps[1]["look"]["hair"] == "long");
}
