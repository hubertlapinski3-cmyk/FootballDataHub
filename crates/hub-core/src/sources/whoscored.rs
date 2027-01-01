//! WhoScored (Opta) match centre parser and fetcher.
//!
//! Input: the `matchCentreData` object embedded in a WhoScored match page
//! (`require.config.params["args"] = { matchId, matchCentreData: {...}, ... }`).
//! Accepts a match id, a URL, a saved .html page or the extracted .json blob.

use crate::model::*;
use crate::scrape::{self, MatchLink};
use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::path::Path;

/// GitHub scrape relay: a repository running the `scrape-whoscored` workflow
/// (headless Chromium via ricardoherediaj/football-analytics-tutorials) that
/// commits `data/whoscored/<id>.json.gz`.
#[derive(Debug, Clone)]
pub struct Relay {
    /// "owner/repo"
    pub repo: String,
    pub branch: String,
    /// Optional token (stays on the device): needed to trigger the workflow,
    /// and to read the data when the repository is private.
    pub token: Option<String>,
    /// Max seconds to wait for a triggered run.
    pub wait_secs: u64,
}

impl Relay {
    fn auth(&self) -> Option<String> {
        self.token.as_ref().filter(|t| !t.trim().is_empty()).map(|t| format!("Bearer {}", t.trim()))
    }
    fn raw_url(&self, id: &str) -> String {
        format!("https://raw.githubusercontent.com/{}/{}/data/whoscored/{id}.json.gz", self.repo, self.branch)
    }
    /// Try to read an already-scraped match from the relay repository.
    pub fn fetch(&self, id: &str) -> Option<String> {
        let auth = self.auth();
        let mut h: Vec<(&str, &str)> = vec![("Cache-Control", "no-cache")];
        if let Some(a) = auth.as_deref() {
            h.push(("Authorization", a));
        }
        let (st, body) = crate::net::get(&self.raw_url(id), &h, 30).ok()?;
        if st != 200 {
            return None;
        }
        crate::net::gunzip_if_needed(&body).ok()
    }
    /// Trigger the scrape workflow for a match URL.
    pub fn dispatch(&self, url: &str) -> Result<()> {
        let auth = self.auth().ok_or_else(|| anyhow!("relay token not set"))?;
        let api = format!("https://api.github.com/repos/{}/actions/workflows/scrape-whoscored.yml/dispatches", self.repo);
        let body = serde_json::json!({ "ref": self.branch, "inputs": { "url": url } }).to_string();
        let (st, resp) = crate::net::post_json(&api, &[("Authorization", &auth), ("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")], &body, 30)?;
        if st != 204 {
            return Err(anyhow!("GitHub refused the scrape run (HTTP {st}): {}", String::from_utf8_lossy(&resp).chars().take(200).collect::<String>()));
        }
        Ok(())
    }
}

fn page_url(input: &str, id: &str) -> String {
    if input.starts_with("http") { input.to_string() } else { format!("https://www.whoscored.com/Matches/{id}/Live") }
}

/// A real browser engine as a fallback for pages behind a JavaScript challenge: given a URL and a
/// progress callback it returns the rendered page HTML. The Android app supplies a `WebView`
/// implementation; desktop has none and relies on the relay or a saved page.
pub type PageFetcher = std::sync::Arc<dyn Fn(&str, &mut dyn FnMut(&str)) -> Result<String> + Send + Sync>;

#[derive(Clone)]
pub struct Browser(pub PageFetcher);

impl std::fmt::Debug for Browser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Browser(..)")
    }
}

/// Load a WhoScored match from a file, the local cache, the scrape relay or the
/// site itself; if the site bot-walls us and a relay token is set, the relay's
/// headless-browser workflow is triggered and polled until the data lands.
pub fn load(input: &str, cache_dir: &Path, relay: Option<&Relay>, browser: Option<&Browser>, progress: &mut dyn FnMut(&str)) -> Result<Match> {
    let p = Path::new(input);
    let raw = if p.exists() {
        let bytes = std::fs::read(p).with_context(|| format!("reading {input}"))?;
        crate::net::gunzip_if_needed(&bytes)?
    } else {
        let id = match_id_from(input).ok_or_else(|| anyhow!("not a file, id or WhoScored URL: {input}"))?;
        let cached = cache_dir.join("whoscored").join(format!("{id}.json"));
        let blob = if cached.exists() {
            std::fs::read_to_string(&cached)?
        } else {
            let mut got: Option<String> = None;
            if let Some(r) = relay {
                progress("checking scrape relay");
                got = r.fetch(&id);
            }
            if got.is_none() {
                crate::cancel::check()?;
                let link = MatchLink::parse(input).unwrap_or(MatchLink { id: id.clone(), host: "www.whoscored.com".into() });
                progress("fetching WhoScored");
                match fetch_page(&link).and_then(|html| extract_blob(&html)) {
                    Ok(b) => got = Some(b),
                    Err(direct_err) => {
                        crate::cancel::check()?;
                        // 1. a real browser engine on this device (Android WebView) passes JavaScript challenges
                        let mut browser_err: Option<anyhow::Error> = None;
                        if crate::scrape::is_blocked(&direct_err) {
                            if let Some(b) = browser {
                                progress("opening the page in the built-in browser");
                                match (b.0)(&link.page_url(), progress).and_then(|html| extract_blob(&html)) {
                                    Ok(blob) => got = Some(blob),
                                    Err(e) => {
                                        if e.to_string() == "Cancelled" {
                                            return Err(e);
                                        }
                                        browser_err = Some(e);
                                    }
                                }
                            }
                        }
                        // 2. the GitHub relay (headless Chromium on Actions)
                        if got.is_none() {
                            match relay {
                                Some(r) if r.auth().is_some() => {
                                    progress("blocked: starting the headless scraper on GitHub Actions");
                                    r.dispatch(&page_url(input, &id))?;
                                    let t0 = std::time::Instant::now();
                                    while got.is_none() {
                                        crate::cancel::check()?;
                                        if t0.elapsed().as_secs() > r.wait_secs {
                                            return Err(anyhow!("scraper run did not deliver match {id} within {} s; check the Actions tab of {}", r.wait_secs, r.repo));
                                        }
                                        std::thread::sleep(std::time::Duration::from_secs(5));
                                        progress(&format!("waiting for scraper run · {} s", t0.elapsed().as_secs()));
                                        if t0.elapsed().as_secs() % 15 < 5 {
                                            got = r.fetch(&id);
                                        }
                                    }
                                }
                                Some(r) => {
                                    let extra = browser_err.map(|e| format!(" The built-in browser also failed: {e:#}.")).unwrap_or_default();
                                    return Err(anyhow!("{direct_err:#}{extra} Run the scrape-whoscored workflow in {} (Actions > scrape-whoscored > Run workflow, paste the URL), add a relay token in Settings so the app can start it, or import a saved page.", r.repo));
                                }
                                None => {
                                    let extra = browser_err.map(|e| format!(" The built-in browser also failed: {e:#}.")).unwrap_or_default();
                                    return Err(anyhow!("{direct_err:#}{extra}"));
                                }
                            }
                        }
                    }
                }
            }
            let b = got.unwrap();
            std::fs::create_dir_all(cached.parent().unwrap())?;
            std::fs::write(&cached, &b)?;
            b
        };
        blob
    };
    let is_html = !raw.trim_start().starts_with('{');
    let json_text = if is_html { extract_blob(&raw)? } else { raw.clone() };
    let mut v: Value = serde_json::from_str(&json_text).context("parsing matchCentreData JSON")?;
    if is_html {
        if let Some((comp, season)) = breadcrumb(&raw) {
            v["competitionName"] = Value::String(comp);
            v["seasonName"] = Value::String(season);
        }
        if let Some(c) = regex::Regex::new(r#""?matchId"?\s*:\s*(\d+)"#).unwrap().captures(&raw) {
            v["matchId"] = Value::from(c[1].parse::<u64>().unwrap_or(0));
        }
    }
    let id = match_id_from(input).or_else(|| v["matchId"].as_u64().map(|x| x.to_string())).unwrap_or_else(|| "unknown".into());
    parse(&v, &id)
}

/// Competition and season from the breadcrumb ("LaLiga - 2022/2023").
fn breadcrumb(html: &str) -> Option<(String, String)> {
    let i = html.find("id=\"breadcrumb-nav\"")?;
    let frag = &html[i..(i + 4000).min(html.len())];
    let re = regex::Regex::new(r"<a[^>]*>([^<]+)</a>").unwrap();
    let txt = re.captures(frag)?[1].trim().to_string();
    let parts: Vec<&str> = txt.split(" - ").collect();
    if parts.len() >= 2 {
        Some((parts[0].trim().to_string(), parts[1].trim().to_string()))
    } else {
        Some((txt, String::new()))
    }
}

pub fn match_id_from(s: &str) -> Option<String> {
    if let Some(l) = MatchLink::parse(s) {
        return Some(l.id);
    }
    let re = regex::Regex::new(r"(?i)matches/(\d+)").unwrap();
    re.captures(s).map(|c| c[1].to_string())
}

/// One request per match with browser headers; classified errors instead of a bare status.
fn fetch_page(link: &MatchLink) -> Result<String> {
    let url = link.page_url();
    let referer = format!("https://{}/", link.host);
    let r = crate::net::get_page_cancellable(&url, &[("Referer", &referer)], 30).with_context(|| format!("GET {url}"))?;
    let body = String::from_utf8_lossy(&r.body).into_owned();
    if let Some(e) = scrape::status_error(&link.host, r.status, r.retry_after, &body) {
        return Err(e.into());
    }
    scrape::require_match_page(&body, &link.host, Some(r.status))?;
    Ok(body)
}

/// Extract the matchCentreData JSON object from page HTML with a brace matcher
/// (regex alone is unreliable on nested objects).
pub fn extract_blob(html: &str) -> Result<String> {
    match scrape::classify(html) {
        scrape::PageKind::BotWall(vendor) => return Err(scrape::ScrapeError::Blocked { host: "the site".into(), vendor, status: None }.into()),
        _ => {}
    }
    scrape::match_centre_blob(html).map_err(|e| {
        if html.contains("matchCentreData") {
            e
        } else {
            anyhow!("matchCentreData not found in page (not a match-centre page?)")
        }
    })
}

fn qnames(e: &Value) -> Vec<(String, String)> {
    e["qualifiers"]
        .as_array()
        .map(|a| {
            a.iter()
                .flat_map(|q| {
                    // the value is text in the feed, but a number in some exports
                    let val = q["value"].as_str().map(|s| s.to_string()).or_else(|| q["value"].as_f64().map(|n| n.to_string())).unwrap_or_default();
                    super::opta_ids::qualifier_names(q).into_iter().map(move |n| (n, val.clone()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn has(q: &[(String, String)], name: &str) -> bool {
    q.iter().any(|(n, _)| n == name)
}
fn qval(q: &[(String, String)], name: &str) -> Option<f64> {
    q.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.parse().ok())
}

fn fmt_formation(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_digit()) {
        s.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("-")
    } else {
        s.to_string()
    }
}

pub fn parse(v: &Value, id: &str) -> Result<Match> {
    let mut teams: Vec<Team> = vec![];
    let mut team_ids: Vec<i64> = vec![];
    let mut gk_ids = std::collections::HashSet::new();
    for key in ["home", "away"] {
        let t = &v[key];
        let tid = t["teamId"].as_i64().ok_or_else(|| anyhow!("missing {key}.teamId"))?;
        team_ids.push(tid);
        let mut players = vec![];
        for p in t["players"].as_array().cloned().unwrap_or_default() {
            let pid = p["playerId"].as_u64().unwrap_or(0);
            let name = p["name"].as_str().unwrap_or("?").to_string();
            let pos = p["position"].as_str().unwrap_or("Sub").to_string();
            let starter = p["isFirstEleven"].as_bool().unwrap_or(false);
            if pos == "GK" {
                gk_ids.insert(pid);
            }
            players.push(Player {
                id: pid,
                short: short_name(&name),
                name,
                shirt: p["shirtNo"].as_u64().unwrap_or(0) as u32,
                role: Role::from_position(&pos),
                position: pos,
                starter,
                age: p["age"].as_f64(),
                on_t: if starter { 0.0 } else { p["subbedInExpandedMinute"].as_f64().map(|m| m * 60.0).unwrap_or(f64::NAN) },
                off_t: p["subbedOutExpandedMinute"].as_f64().map(|m| m * 60.0),
                replaced: p["subbedOutPlayerId"].as_u64(),
            });
        }
        // Subs inherit the role of the player they replaced.
        let roles: Vec<(u64, Role, String)> = players.iter().map(|p| (p.id, p.role, p.position.clone())).collect();
        for p in players.iter_mut() {
            if p.position == "Sub" {
                if let Some(r) = p.replaced.and_then(|rid| roles.iter().find(|x| x.0 == rid)) {
                    p.role = r.1;
                    p.position = r.2.clone();
                }
            }
        }
        let formations = t["formations"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|f| FormationSpell {
                        name: fmt_formation(f["formationName"].as_str().unwrap_or("?")),
                        start_t: f["startMinuteExpanded"].as_f64().unwrap_or(0.0) * 60.0,
                        end_t: f["endMinuteExpanded"].as_f64().unwrap_or(0.0) * 60.0,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let name = crate::entities::display_name(t["name"].as_str().unwrap_or("?")).to_string();
        teams.push(Team {
            source_id: format!("ws:{tid}"),
            short_name: name.clone(),
            name,
            manager: t["managerName"].as_str().map(|s| s.to_string()),
            players,
            formations,
            score: t["scores"]["fulltime"].as_u64().or(t["scores"]["running"].as_u64()).unwrap_or(0) as u32,
            colour_hints: vec![],
            crest_url: Some(format!("https://d2zywfiolv4f83.cloudfront.net/img/teams/{tid}.png")),
        });
    }

    let mut events = vec![];
    for e in v["events"].as_array().cloned().unwrap_or_default() {
        let tname_owned = super::opta_ids::event_name(&e);
        let tname = tname_owned.as_str();
        let tid = e["teamId"].as_i64().unwrap_or(-1);
        let side = if tid == team_ids[0] { Side::Home } else if tid == team_ids[1] { Side::Away } else { continue };
        let period = e["period"]["value"].as_u64().unwrap_or(1) as u8;
        if period > 5 {
            continue;
        }
        let ok = e["outcomeType"]["value"].as_u64() == Some(1);
        let q = qnames(&e);
        let player = e["playerId"].as_u64();
        let x = e["x"].as_f64().unwrap_or(0.0) * PITCH_L / 100.0;
        let y = e["y"].as_f64().unwrap_or(0.0) * PITCH_W / 100.0;
        let end_x = e["endX"].as_f64().map(|v| v * PITCH_L / 100.0).or(qval(&q, "PassEndX").map(|v| v * PITCH_L / 100.0));
        let end_y = e["endY"].as_f64().map(|v| v * PITCH_W / 100.0).or(qval(&q, "PassEndY").map(|v| v * PITCH_W / 100.0));
        let is_gk = player.map(|p| gk_ids.contains(&p)).unwrap_or(false);
        // shots are types 13 to 16; the feed's own flag is an extra, never required (a penalty awarded is a foul, not a shot)
        // a shell without an event stream carries no coordinates: never invent a shot at (0, 0)
        let has_position = e["x"].is_number() && e["y"].is_number();
        if !has_position && matches!(tname, "Goal" | "SavedShot" | "MissedShots" | "ShotOnPost") {
            continue;
        }
        let is_shot = has_position && (matches!(tname, "Goal" | "SavedShot" | "MissedShots" | "ShotOnPost") || e["isShot"].as_bool().unwrap_or(false));
        let restart = if has(&q, "CornerTaken") {
            Some(Restart::Corner)
        } else if has(&q, "FreekickTaken") || has(&q, "IndirectFreekickTaken") {
            Some(Restart::FreeKick)
        } else if has(&q, "ThrowIn") {
            Some(Restart::ThrowIn)
        } else if has(&q, "GoalKick") {
            Some(Restart::GoalKick)
        } else if has(&q, "KickOff") {
            Some(Restart::KickOff)
        } else if has(&q, "Penalty") && is_shot {
            Some(Restart::Penalty)
        } else if has(&q, "DirectFreekick") && is_shot {
            Some(Restart::FreeKick)
        } else {
            None
        };
        let body = if has(&q, "Head") {
            Body::Head
        } else if has(&q, "RightFoot") {
            Body::Right
        } else if has(&q, "LeftFoot") {
            Body::Left
        } else {
            Body::Other
        };
        let (kind, success) = match tname {
            "Pass" | "OffsidePass" => (Kind::Pass, ok && tname == "Pass"),
            "TakeOn" => (Kind::TakeOn, ok),
            "Foul" => {
                if ok {
                    continue; // the "fouled" half of the pair
                }
                (Kind::Foul, false)
            }
            "Tackle" => (Kind::Tackle, ok),
            "Interception" => (Kind::Interception, true),
            "BallRecovery" => (Kind::Recovery, true),
            "Clearance" => (Kind::Clearance, true),
            "BlockedPass" => (Kind::Block, true),
            "Save" => {
                if is_gk {
                    (Kind::Save, true)
                } else {
                    (Kind::Block, true)
                }
            }
            "Claim" | "KeeperPickup" | "Punch" => (Kind::Claim, ok || tname == "KeeperPickup"),
            "KeeperSweeper" | "Smother" => (Kind::Sweeper, ok),
            "Aerial" => (Kind::Aerial, ok),
            "Challenge" => (Kind::Challenge, false),
            "Dispossessed" => (Kind::Dispossessed, false),
            "Error" => (Kind::Error, false),
            "BallTouch" => (Kind::BadTouch, ok),
            "Card" => (Kind::Card, true),
            "SubstitutionOff" => (Kind::SubOff, true),
            "SubstitutionOn" => (Kind::SubOn, true),
            "Goal" | "SavedShot" | "MissedShots" | "ShotOnPost" => (Kind::Shot, tname == "Goal"),
            _ => continue,
        };
        let mut ev = Event {
            id: e["eventId"].as_u64().unwrap_or(0) + if side == Side::Away { 1_000_000 } else { 0 },
            period,
            minute: e["minute"].as_u64().unwrap_or(0) as u32,
            second: e["second"].as_u64().unwrap_or(0) as u32,
            t: e["expandedMinute"].as_f64().unwrap_or(e["minute"].as_f64().unwrap_or(0.0)) * 60.0 + e["second"].as_f64().unwrap_or(0.0),
            side,
            player,
            kind,
            success,
            x,
            y,
            end_x,
            end_y,
            restart,
            pass: None,
            shot: None,
            handling: None,
            inferred: false,
            related: e["relatedEventId"].as_u64().map(|r| r + if side == Side::Away { 1_000_000 } else { 0 }),
            possession: 0,
            sequence: 0,
            related_player: e["relatedPlayerId"].as_u64(),
            card: if kind == Kind::Card { if has(&q, "SecondYellow") { Some(CardKind::SecondYellow) } else if has(&q, "Red") { Some(CardKind::Red) } else { Some(CardKind::Yellow) } } else { None },
            source: "whoscored".into(),
        };
        match kind {
            Kind::Pass => {
                let pi = PassInfo {
                    cross: has(&q, "Cross"),
                    through: has(&q, "Throughball") || has(&q, "ThroughBall"),
                    key_pass: has(&q, "KeyPass") || has(&q, "Assist") || has(&q, "IntentionalAssist") || has(&q, "ShotAssist"),
                    assist: has(&q, "IntentionalGoalAssist"),
                    long: has(&q, "Longball"),
                    launch: has(&q, "Launch"),
                    head: has(&q, "HeadPass"),
                    cutback: false,
                };
                ev.pass = Some(pi);
            }
            Kind::Shot => {
                let outcome = match tname {
                    "Goal" => ShotOutcome::Goal,
                    "ShotOnPost" => ShotOutcome::Woodwork,
                    "MissedShots" => ShotOutcome::OffTarget,
                    _ => {
                        if has(&q, "Blocked") {
                            ShotOutcome::Blocked
                        } else {
                            ShotOutcome::Saved
                        }
                    }
                };
                let gmy = e["goalMouthY"].as_f64().or(qval(&q, "GoalMouthY"));
                let gmz = e["goalMouthZ"].as_f64().or(qval(&q, "GoalMouthZ"));
                ev.shot = Some(ShotInfo {
                    outcome,
                    body,
                    first_time: has(&q, "FirstTouch"),
                    big_chance: has(&q, "BigChance"),
                    penalty: has(&q, "Penalty"),
                    own_goal: e["isOwnGoal"].as_bool().unwrap_or(false) || has(&q, "OwnGoal"),
                    direct_free_kick: has(&q, "DirectFreekick"),
                    fast_break: has(&q, "FastBreak"),
                    goal_u: gmy.map(|g| (g - 50.0) / 4.8),
                    goal_z: gmz.map(|g| g / 38.0),
                    assist_cross: false,
                    assist_through: false,
                    assist_cutback: false,
                    xg_ext: None,
                    xgot_ext: None,
                    xg: 0.0,
                    psxg: None,
                });
                if ev.shot.as_ref().unwrap().own_goal {
                    ev.success = true;
                }
            }
            Kind::Save => {
                ev.handling = Some(if has(&q, "ParriedDanger") {
                    Handling::ParriedDanger
                } else if has(&q, "ParriedSafe") || has(&q, "Fingertip") {
                    Handling::ParriedSafe
                } else {
                    Handling::Held
                });
            }
            _ => {}
        }
        events.push(ev);
    }

    let date = v["startDate"].as_str().or(v["startTime"].as_str()).unwrap_or("").chars().take(10).collect();
    let teams: [Team; 2] = [teams.remove(0), teams.remove(0)];
    let mut m = Match {
        id: format!("ws-{id}"),
        source: "whoscored".into(),
        competition: v["competitionName"].as_str().unwrap_or("").to_string(),
        season: v["seasonName"].as_str().unwrap_or("").to_string(),
        date,
        teams,
        events,
        periods: vec![],
        fallbacks: vec![],
    };
    if v["dataLevel"].as_str() == Some("incidents") {
        m.fallbacks.push("WhoScored's new match page carries incidents and lineups only: no shot, pass or xG events".into());
    }
    super::finalize(&mut m, false);
    Ok(m)
}
