//! Best-effort cross-source enrichment: FotMob and SofaScore are located
//! automatically from the WhoScored date + team names, then provide team
//! colours, crests and per-shot xG / xGOT. Every failure is recorded as a
//! fallback in the manifest instead of aborting the build.

use crate::model::*;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::path::Path;

pub fn normalise(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ą' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ı' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ő' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' => 'u',
            'ñ' | 'ń' | 'ň' => 'n',
            'ç' | 'ć' | 'č' => 'c',
            'ß' => 's',
            'ł' => 'l',
            'ż' | 'ź' | 'ž' => 'z',
            'ś' | 'š' | 'ș' => 's',
            'ř' => 'r',
            'ý' => 'y',
            'ğ' => 'g',
            'ț' => 't',
            'đ' => 'd',
            c => c,
        };
        if c.is_alphanumeric() || c == ' ' {
            o.push(c);
        }
    }
    let stop = ["fc", "cf", "afc", "sc", "ac", "bv", "club", "de", "the", "calcio", "ssc", "as", "rc", "cd", "ud", "1", "09"];
    o.split_whitespace().filter(|w| !stop.contains(w)).collect::<Vec<_>>().join(" ")
}

pub fn name_sim(a: &str, b: &str) -> f64 {
    let a = normalise(a);
    let b = normalise(b);
    if a == b {
        return 1.0;
    }
    if a.contains(&b) || b.contains(&a) {
        return 0.9;
    }
    let ta: Vec<&str> = a.split_whitespace().collect();
    let tb: Vec<&str> = b.split_whitespace().collect();
    let inter = ta.iter().filter(|w| tb.iter().any(|v| v == *w || (v.len() > 4 && w.len() > 4 && (v.starts_with(*w) || w.starts_with(*v))))).count();
    inter as f64 / ta.len().max(tb.len()).max(1) as f64
}

fn get_cached(cache: &Path, key: &str, url: &str) -> Result<Value> {
    let p = cache.join(key);
    if p.exists() {
        return Ok(serde_json::from_str(&std::fs::read_to_string(&p)?)?);
    }
    // FotMob's api/data endpoints expect a site Referer (same approach as
    // ricardoherediaj/football-analytics-tutorials, Apache-2.0).
    let referer = if url.contains("fotmob.com") { "https://www.fotmob.com/" } else { "https://www.sofascore.com/" };
    let txt = crate::net::get_text(url, &[("Accept", "application/json"), ("Referer", referer)], 20)?;
    let v: Value = serde_json::from_str(&txt)?;
    std::fs::create_dir_all(p.parent().unwrap())?;
    std::fs::write(&p, txt)?;
    Ok(v)
}

pub fn enrich(m: &mut Match, cache: &Path, online: bool) {
    if !online {
        m.fallbacks.push("enrichment skipped (--offline): colours from overrides/crest/defaults, xGOT from in-house model".into());
        return;
    }
    if let Err(e) = sofascore(m, cache) {
        m.fallbacks.push(format!("SofaScore unavailable: {e}"));
    }
    if let Err(e) = fotmob(m, cache) {
        m.fallbacks.push(format!("FotMob unavailable: {e}"));
    }
    // a page without an event stream (WhoScored's new shell) has no shots at all: take SofaScore's
    // shot map, which the ingest script caches through the browser when the page is that shell.
    if !m.events.iter().any(|e| e.kind == Kind::Shot) {
        match merge_cached_shots(m, cache) {
            Ok(n) if n > 0 => {
                m.fallbacks.push(format!("SofaScore supplied {n} shots: the page carries no event stream"));
                super::finalize(m, false);
            }
            _ => {}
        }
    }
}

/// SofaScore's shot map is drawn from behind the shooter: x runs from the goal line (0) to the far goal
/// line (100), y across the pitch. Our canonical frame points the attacking side at x = PITCH_L with y
/// rising to the shooter's right, so both axes are mirrored. Checked shot by shot against Bundesliga and
/// Premier League pages that still ship matchCentreData: `100 - x` and `100 - y` reproduced the feed's
/// coordinates to within 0.4 and 2.1 percent of the pitch, where taking y unmirrored was out by 20.
pub fn sofa_xy(x: f64, y: f64) -> (f64, f64) {
    let mx = (100.0 - x).clamp(0.0, 100.0);
    let my = (100.0 - y).clamp(0.0, 100.0);
    (mx * PITCH_L / 100.0, my * PITCH_W / 100.0)
}

/// Body part as SofaScore names it.
pub fn sofa_body(s: &str) -> Body {
    match s {
        "head" => Body::Head,
        "left-foot" => Body::Left,
        "right-foot" => Body::Right,
        _ => Body::Other,
    }
}

fn sofa_outcome(s: &str) -> ShotOutcome {
    match s {
        "goal" => ShotOutcome::Goal,
        "save" => ShotOutcome::Saved,
        "post" => ShotOutcome::Woodwork,
        "block" => ShotOutcome::Blocked,
        _ => ShotOutcome::OffTarget,
    }
}

/// Shots from `<cache>/sofascore/match_<id>.json` (written by scripts/ingest_leagues.py): the site's own
/// coordinates plus xG, xGOT, body part, situation and goal mouth.
pub fn merge_cached_shots(m: &mut Match, cache: &Path) -> Result<usize> {
    let id = m.id.trim_start_matches("ws-");
    let p = cache.join("sofascore").join(format!("match_{id}.json"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&p)?)?;
    if v["version"].as_u64() != Some(2) {
        return Err(anyhow!("stale SofaScore shot cache at {}: re-run the ingest prefetch", p.display()));
    }
    let shots = v["shots"].as_array().cloned().unwrap_or_default();
    let mut n = 0;
    for (i, s) in shots.iter().enumerate() {
        let side = if s["side"].as_u64() == Some(0) { Side::Home } else { Side::Away };
        let minute = s["minute"].as_u64().unwrap_or(0) as u32;
        let name = s["player"].as_str().unwrap_or("");
        let team = &m.teams[side.idx()];
        let player = team
            .players
            .iter()
            .max_by(|a, b| name_sim(&a.name, name).partial_cmp(&name_sim(&b.name, name)).unwrap())
            .filter(|p| name_sim(&p.name, name) > 0.35)
            .map(|p| p.id);
        let situation = s["situation"].as_str().unwrap_or("");
        let (x, y) = sofa_xy(s["x"].as_f64().unwrap_or(50.0), s["y"].as_f64().unwrap_or(50.0));
        m.events.push(Event {
            id: 9_000_000 + i as u64,
            period: if minute <= 45 { 1 } else { 2 },
            minute,
            second: 0,
            t: minute as f64 * 60.0,
            side,
            player,
            kind: Kind::Shot,
            success: s["outcome"].as_str() == Some("goal"),
            x,
            y,
            end_x: None,
            end_y: None,
            restart: None,
            pass: None,
            shot: Some(ShotInfo {
                outcome: sofa_outcome(s["outcome"].as_str().unwrap_or("")),
                body: sofa_body(s["body"].as_str().unwrap_or("")),
                first_time: false,
                big_chance: false,
                penalty: situation == "penalty",
                own_goal: false,
                direct_free_kick: situation == "free-kick",
                fast_break: situation == "fast-break",
                // goal mouth: y is 0..100 across the mouth (50 centre, above 50 to the shooter's left),
                // z is 0..100 of the height; the model wants u in -1..+1 and z in 0..1
                goal_u: s["goal_u"].as_f64().map(|u| ((u - 50.0) / 50.0).clamp(-1.0, 1.0)),
                goal_z: s["goal_z"].as_f64().map(|z| (z / 100.0).clamp(0.0, 1.0)),
                assist_cross: false,
                assist_through: false,
                assist_cutback: false,
                xg_ext: s["xg"].as_f64(),
                xgot_ext: s["xgot"].as_f64().filter(|v| *v > 0.0),
                xg: 0.0,
                psxg: None,
            }),
            handling: None,
            inferred: false,
            related: None,
            possession: 0,
            sequence: 0,
            related_player: None,
            card: None,
            source: "sofascore".into(),
        });
        n += 1;
    }
    Ok(n)
}

fn date_compact(d: &str) -> String {
    d.replace('-', "")
}

fn sofascore(m: &mut Match, cache: &Path) -> Result<()> {
    let date = &m.date;
    let v = get_cached(cache, &format!("sofascore/day_{date}.json"), &format!("https://api.sofascore.com/api/v1/sport/football/scheduled-events/{date}"))?;
    let (home, away) = (m.teams[0].name.clone(), m.teams[1].name.clone());
    let ev = v["events"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .map(|e| (name_sim(e["homeTeam"]["name"].as_str().unwrap_or(""), &home) + name_sim(e["awayTeam"]["name"].as_str().unwrap_or(""), &away), e))
                .filter(|(s, _)| *s >= 1.2)
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
                .map(|(_, e)| e.clone())
        })
        .ok_or_else(|| anyhow!("no SofaScore event matched {home} v {away} on {date}"))?;
    for (i, k) in ["homeTeam", "awayTeam"].iter().enumerate() {
        let tc = &ev[*k]["teamColors"];
        for c in ["primary", "secondary"] {
            if let Some(h) = tc[c].as_str() {
                m.teams[i].colour_hints.push((format!("sofascore:{c}"), h.to_string()));
            }
        }
        if let Some(sn) = ev[*k]["shortName"].as_str() {
            m.teams[i].short_name = crate::entities::display_name(sn).to_string();
        }
        if let Some(id) = ev[*k]["id"].as_u64() {
            m.teams[i].crest_url.get_or_insert(format!("https://api.sofascore.app/api/v1/team/{id}/image"));
        }
    }
    let eid = ev["id"].as_u64().ok_or_else(|| anyhow!("no event id"))?;
    let sm = get_cached(cache, &format!("sofascore/shotmap_{eid}.json"), &format!("https://api.sofascore.com/api/v1/event/{eid}/shotmap"))?;
    let shots: Vec<(Side, f64, String, Option<f64>, Option<f64>)> = sm["shotmap"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|s| {
                    (
                        if s["isHome"].as_bool().unwrap_or(true) { Side::Home } else { Side::Away },
                        s["time"].as_f64().unwrap_or(0.0) + s["addedTime"].as_f64().unwrap_or(0.0),
                        s["player"]["name"].as_str().unwrap_or("").to_string(),
                        s["xg"].as_f64(),
                        s["xgot"].as_f64(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    attach_shot_values(m, &shots, "sofascore");
    Ok(())
}

fn fotmob(m: &mut Match, cache: &Path) -> Result<()> {
    let d = date_compact(&m.date);
    let v = get_cached(cache, &format!("fotmob/day_{d}.json"), &format!("https://www.fotmob.com/api/data/matches?date={d}"))
        .or_else(|_| get_cached(cache, &format!("fotmob/day_{d}_legacy.json"), &format!("https://www.fotmob.com/api/matches?date={d}")))?;
    let (home, away) = (m.teams[0].name.clone(), m.teams[1].name.clone());
    let mut best: Option<(f64, u64, String)> = None;
    for lg in v["leagues"].as_array().cloned().unwrap_or_default() {
        for mt in lg["matches"].as_array().cloned().unwrap_or_default() {
            let s = name_sim(mt["home"]["name"].as_str().unwrap_or(""), &home) + name_sim(mt["away"]["name"].as_str().unwrap_or(""), &away);
            if s >= 1.2 && best.as_ref().map(|b| s > b.0).unwrap_or(true) {
                best = Some((s, mt["id"].as_u64().unwrap_or(0), lg["name"].as_str().unwrap_or("").to_string()));
            }
        }
    }
    let (_, fid, league) = best.ok_or_else(|| anyhow!("no FotMob match for {home} v {away} on {d}"))?;
    // WhoScored match pages scraped headlessly carry no breadcrumb: take the league name from FotMob
    if m.competition.is_empty() && !league.is_empty() {
        m.competition = league;
    }
    let md = get_cached(cache, &format!("fotmob/match_{fid}.json"), &format!("https://www.fotmob.com/api/data/matchDetails?matchId={fid}"))?;
    let tc = &md["general"]["teamColors"]["darkMode"];
    for (i, k) in ["home", "away"].iter().enumerate() {
        if let Some(h) = tc[*k].as_str() {
            m.teams[i].colour_hints.insert(0, ("fotmob:dark".into(), h.to_string()));
        }
        if let Some(t) = md["header"]["teams"].as_array().and_then(|a| a.get(i)) {
            if let Some(u) = t["imageUrl"].as_str() {
                m.teams[i].crest_url = Some(u.to_string());
            }
        }
    }
    let home_id = md["general"]["homeTeam"]["id"].as_u64();
    // Fallback: colours carried on each shot when general.teamColors is missing.
    if tc.is_null() {
        for shot in md["content"]["shotmap"]["shots"].as_array().cloned().unwrap_or_default() {
            if let Some(c) = shot["teamColor"].as_str() {
                let i = if shot["teamId"].as_u64() == home_id { 0 } else { 1 };
                if !m.teams[i].colour_hints.iter().any(|h| h.0 == "fotmob:shot") {
                    m.teams[i].colour_hints.insert(0, ("fotmob:shot".into(), c.to_string()));
                }
            }
        }
    }
    let shots: Vec<(Side, f64, String, Option<f64>, Option<f64>)> = md["content"]["shotmap"]["shots"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|s| {
                    (
                        if s["teamId"].as_u64() == home_id { Side::Home } else { Side::Away },
                        s["min"].as_f64().unwrap_or(0.0) + s["minAdded"].as_f64().unwrap_or(0.0),
                        s["playerName"].as_str().unwrap_or("").to_string(),
                        s["expectedGoals"].as_f64(),
                        s["expectedGoalsOnTarget"].as_f64(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    attach_shot_values(m, &shots, "fotmob");
    Ok(())
}

/// Match external shots to our shot events by side, minute (±1) and player surname.
fn attach_shot_values(m: &mut Match, ext: &[(Side, f64, String, Option<f64>, Option<f64>)], src: &str) {
    let names: Vec<(u64, String)> = m.teams.iter().flat_map(|t| t.players.iter().map(|p| (p.id, p.name.clone()))).collect();
    let mut matched = 0;
    for (side, minute, pname, xg, xgot) in ext {
        let best = m
            .events
            .iter_mut()
            .filter(|e| e.kind == Kind::Shot && e.side == *side && (e.minute as f64 + 1.0 - minute).abs() <= 1.5)
            .filter(|e| e.player.and_then(|p| names.iter().find(|n| n.0 == p)).map(|n| name_sim(&n.1, pname) > 0.3).unwrap_or(false))
            .find(|e| e.shot.as_ref().map(|s| s.xgot_ext.is_none() || src == "fotmob").unwrap_or(false));
        if let Some(e) = best {
            let s = e.shot.as_mut().unwrap();
            if xg.is_some() {
                s.xg_ext = *xg;
            }
            if xgot.is_some() {
                s.xgot_ext = *xgot;
            }
            matched += 1;
        }
    }
    if matched < ext.len() {
        m.fallbacks.push(format!("{src}: matched {matched}/{} shots", ext.len()));
    }
}
