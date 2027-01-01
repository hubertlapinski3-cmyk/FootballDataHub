//! The user-triggered pull of the external feeds: ESPN fixtures and standings notes for the tracked competitions, and the
//! Fantasy Premier League difficulty and availability for the Premier League. Everything lands in one cached file
//! (`feeds.json`). Nothing here polls: it runs when the person presses a button.

use crate::sources::{espn, fpl};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Feeds {
    pub version: u32,
    pub pulled_at: String,
    pub fixtures: Vec<espn::Fixture>,
    pub notes: Vec<espn::StandingNote>,
    pub fpl: Option<fpl::FplData>,
    /// ESPN team id -> canonical club key: what the app has matched before
    pub espn_ids: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Default, Clone)]
pub struct PullReport {
    pub fixtures: usize,
    pub notes: usize,
    pub fpl_fixtures: usize,
    pub fpl_players: usize,
    pub failed: Vec<String>,
    pub cancelled: bool,
}

impl PullReport {
    pub fn line(&self) -> String {
        let mut s = format!("{} fixtures, {} standings notes", self.fixtures, self.notes);
        if self.fpl_fixtures + self.fpl_players > 0 {
            s += &format!(", FPL {} fixtures and {} availability notes", self.fpl_fixtures, self.fpl_players);
        }
        if !self.failed.is_empty() {
            s += &format!(" · {} feeds failed ({})", self.failed.len(), self.failed[0]);
        }
        s
    }
}

fn json(fetch: &mut dyn FnMut(&str) -> Result<(u16, Vec<u8>)>, url: &str) -> Result<serde_json::Value> {
    let (status, body) = fetch(url)?;
    if status != 200 {
        anyhow::bail!("HTTP {status}");
    }
    Ok(serde_json::from_slice(&body)?)
}

impl Feeds {
    /// Club keys again from the names: a file saved with an older alias table may hold others.
    pub fn refresh_club_keys(&mut self) {
        let ent = crate::entities::entities();
        for f in &mut self.fixtures {
            let country = crate::crests::country_of_slug(&f.league);
            f.home_club = ent.club_key(&f.home, country);
            f.away_club = ent.club_key(&f.away, country);
        }
        for n in &mut self.notes {
            n.club = ent.club_key(&n.team, crate::crests::country_of_slug(&n.league));
        }
    }
    /// Upcoming fixtures of a club (by canonical key), soonest first. A club key matches either side.
    pub fn fixtures_of(&self, club: &str, n: usize) -> Vec<&espn::Fixture> {
        self.fixtures.iter().filter(|f| f.home_club == club || f.away_club == club).take(n).collect()
    }
    /// The next fixtures overall, soonest first.
    pub fn next(&self, n: usize) -> Vec<&espn::Fixture> {
        self.fixtures.iter().take(n).collect()
    }
    /// FPL difficulty (1 to 5) of a Premier League club in its next fixture against `opp_club`, from the club's side.
    pub fn fdr(&self, club: &str, opp_club: &str) -> Option<u8> {
        let f = self.fpl.as_ref()?.fixtures.iter().find(|f| (f.home_club == club && f.away_club == opp_club) || (f.away_club == club && f.home_club == opp_club))?;
        Some(if f.home_club == club { f.home_fdr } else { f.away_fdr })
    }
    /// FPL fixtures of a club, soonest first, with the difficulty from the club's own side.
    pub fn fpl_fixtures_of(&self, club: &str, n: usize) -> Vec<(&fpl::FplFixture, u8, bool)> {
        self.fpl.as_ref().map(|d| d.fixtures.iter().filter(|f| f.home_club == club || f.away_club == club).take(n).map(|f| if f.home_club == club { (f, f.home_fdr, true) } else { (f, f.away_fdr, false) }).collect()).unwrap_or_default()
    }
    /// Availability of a player by WhoScored id, else by name within the club.
    pub fn availability(&self, whoscored: u64, name: &str, club: &str) -> Option<&fpl::FplPlayer> {
        let d = self.fpl.as_ref()?;
        d.players.iter().find(|p| p.whoscored == Some(whoscored)).or_else(|| {
            let k = crate::entities::key(name);
            d.players.iter().find(|p| p.club == club && (crate::entities::key(&p.name) == k || crate::entities::key(&p.web_name) == k))
        })
    }
}

/// Pulls ESPN for every tracked competition and, when `with_fpl`, the FPL. `fetch` returns (HTTP status, body);
/// `progress(done, total, what)` returns false to cancel. A feed that fails is reported and skipped, never fatal.
pub fn pull(today: chrono::NaiveDate, with_fpl: bool, fetch: &mut dyn FnMut(&str) -> Result<(u16, Vec<u8>)>, progress: &mut dyn FnMut(usize, usize, &str) -> bool) -> (Feeds, PullReport) {
    let mut feeds = Feeds { version: 1, pulled_at: chrono::Utc::now().to_rfc3339(), ..Default::default() };
    let mut rep = PullReport::default();
    let total = espn::LEAGUES.len() * 2 + if with_fpl { 2 } else { 0 };
    let mut done = 0;
    'espn: for (code, _, name) in espn::LEAGUES {
        for kind in ["scoreboard", "standings"] {
            if !progress(done, total, &format!("{name} {kind}")) {
                rep.cancelled = true;
                break 'espn;
            }
            done += 1;
            let url = if kind == "scoreboard" { espn::scoreboard_url(code, today) } else { espn::standings_url(code) };
            match json(fetch, &url) {
                Ok(v) if kind == "scoreboard" => feeds.fixtures.extend(espn::parse_scoreboard(&v, code)),
                Ok(v) => feeds.notes.extend(espn::parse_standings(&v, code)),
                Err(e) => rep.failed.push(format!("{name} {kind}: {e}")),
            }
        }
    }
    if with_fpl && !rep.cancelled {
        progress(done, total, "Fantasy Premier League");
        let boot = json(fetch, fpl::BOOTSTRAP_URL);
        match boot {
            Ok(b) => {
                let (teams, players) = fpl::parse_bootstrap(&b);
                let fixtures = json(fetch, fpl::FIXTURES_URL).map(|f| fpl::parse_fixtures(&f, &teams)).unwrap_or_else(|e| {
                    rep.failed.push(format!("FPL fixtures: {e}"));
                    vec![]
                });
                rep.fpl_fixtures = fixtures.len();
                rep.fpl_players = players.len();
                feeds.fpl = Some(fpl::FplData { fixtures, players });
            }
            Err(e) => rep.failed.push(format!("FPL: {e}")),
        }
    }
    feeds.fixtures.sort_by(|a, b| a.kickoff.cmp(&b.kickoff).then(a.id.cmp(&b.id)));
    feeds.fixtures.dedup_by(|a, b| a.id == b.id && a.league == b.league);
    for f in &feeds.fixtures {
        feeds.espn_ids.insert(f.home_id.clone(), f.home_club.clone());
        feeds.espn_ids.insert(f.away_id.clone(), f.away_club.clone());
    }
    rep.fixtures = feeds.fixtures.len();
    rep.notes = feeds.notes.len();
    (feeds, rep)
}
