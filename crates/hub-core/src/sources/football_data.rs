//! Importer for the season CSVs of www.football-data.co.uk: box scores of past matches, from 2000-01 on.
//!
//! The files also carry columns that are not about the match itself. They are never read: only the columns of `ALLOWED_COLUMNS` are picked out of each
//! line, everything else is dropped as the line is read, so nothing but sporting data reaches a struct or a cache.
//! Hard floor: a season code before `0001` (2000-01) and any match dated before 2000-01-01 are rejected.

use crate::catalog::*;
use crate::entities::entities;
use anyhow::{bail, Result};

/// The only columns read: match, result, half-time result and the counts of the match.
pub const ALLOWED_COLUMNS: [&str; 24] = [
    "Div", "Date", "Time", "HomeTeam", "AwayTeam", "Referee", "FTHG", "FTAG", "FTR", "HTHG", "HTAG", "HTR", "HS", "AS", "HST", "AST", "HC", "AC", "HF", "AF", "HY", "AY", "HR", "AR",
];

/// Divisions of the tracked leagues the site publishes in its season files. The Ekstraklasa is not in them (the site lists
/// it only in a separate file with another layout), and neither are the UEFA competitions.
pub const DIVISIONS: [(&str, &str); 6] = [("E0", "premier-league"), ("SP1", "la-liga"), ("D1", "bundesliga"), ("I1", "serie-a"), ("F1", "ligue-1"), ("B1", "pro-league")];

pub fn div_league(div: &str) -> Option<League> {
    DIVISIONS.iter().find(|(d, _)| *d == div).and_then(|(_, s)| League::from_slug(s))
}

/// First year of a season code: `0001` is 2000-01, `9900` is 1999-00. Codes are `YYZZ`, two years in a row.
pub fn season_start_year(code: &str) -> Option<i32> {
    if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (a, b): (i32, i32) = (code[..2].parse().ok()?, code[2..].parse().ok()?);
    if b != (a + 1) % 100 {
        return None;
    }
    Some(if a >= 90 { 1900 + a } else { 2000 + a })
}

/// `0001` -> `2000-01`.
pub fn season_label(code: &str) -> Option<String> {
    let y = season_start_year(code)?;
    Some(format!("{y}-{:02}", (y + 1) % 100))
}

/// The code of the season that starts in `year` (2000 -> `0001`). None before the floor.
pub fn season_code(year: i32) -> Option<String> {
    (year >= 2000).then(|| format!("{:02}{:02}", year % 100, (year + 1) % 100))
}

/// The codes from 2000-01 to the season that starts in `last_year`.
pub fn season_codes(last_year: i32) -> Vec<String> {
    (2000..=last_year).filter_map(season_code).collect()
}

pub fn url(code: &str, div: &str) -> String {
    format!("https://www.football-data.co.uk/mmz4281/{code}/{div}.csv")
}

/// `dd/mm/yy` or `dd/mm/yyyy` to `YYYY-MM-DD`. Two-digit years below 70 are 20xx, the rest 19xx, so a 1999 match is
/// read as 1999 and then rejected by the floor.
pub fn parse_date(s: &str) -> Option<String> {
    let p: Vec<&str> = s.trim().split('/').collect();
    if p.len() != 3 {
        return None;
    }
    let (d, m, y): (u32, u32, i32) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    let y = if p[2].len() <= 2 { if y >= 70 { 1900 + y } else { 2000 + y } } else { y };
    if !(1..=31).contains(&d) || !(1..=12).contains(&m) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// One CSV record (RFC 4180 quoting), with a leading byte-order mark ignored.
fn split_record(line: &str) -> Vec<String> {
    let line = line.trim_start_matches('\u{feff}').trim_end_matches(['\r', '\n']);
    let mut out = vec![];
    let (mut cur, mut quoted) = (String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => out.push(std::mem::take(&mut cur)),
            (c, _) => cur.push(c),
        }
    }
    out.push(cur);
    out
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ImportReport {
    pub rows: usize,
    pub matches: usize,
    /// matches dated before 2000-01-01
    pub rejected_before_floor: usize,
    /// lines that are not a played match (no date, no teams, no score)
    pub skipped: usize,
    /// columns of the file that were not read
    pub columns_ignored: usize,
    /// club names the entity map does not know (kept under their own spelling)
    pub unknown_clubs: Vec<String>,
}

fn num(f: &[String], at: Option<usize>) -> Option<u32> {
    at.and_then(|i| f.get(i)).and_then(|v| v.trim().parse().ok())
}

/// Parses one season file. `div_hint` names the division when the file has no `Div` column. Errors on a season before the floor.
pub fn parse_csv(text: &str, season_code: &str, div_hint: Option<&str>) -> Result<(Vec<TeamMatchRow>, ImportReport)> {
    let Some(start) = season_start_year(season_code) else { bail!("season code {season_code:?} is not YYZZ") };
    if start < 2000 {
        bail!("season {season_code} is before 2000-01: rejected");
    }
    let label = season_label(season_code).unwrap();
    let mut lines = text.lines();
    let Some(head) = lines.next() else { bail!("empty file") };
    let head = split_record(head);
    // positions of the allowed columns only; every other column is never looked at
    let at = |name: &str| head.iter().position(|h| h.trim() == name);
    let col: std::collections::HashMap<&str, Option<usize>> = ALLOWED_COLUMNS.iter().map(|n| (*n, at(n))).collect();
    let mut rep = ImportReport { columns_ignored: head.iter().filter(|h| !ALLOWED_COLUMNS.contains(&h.trim())).count(), ..Default::default() };
    if col["HomeTeam"].is_none() || col["AwayTeam"].is_none() || col["Date"].is_none() || col["FTHG"].is_none() || col["FTAG"].is_none() {
        bail!("not a football-data match file: no HomeTeam, AwayTeam, Date, FTHG and FTAG columns");
    }
    let ent = entities();
    let mut out = vec![];
    let mut unknown: std::collections::BTreeSet<String> = Default::default();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let f = split_record(line);
        let get = |n: &str| col[n].and_then(|i| f.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
        let (Some(date), (Some(gh), Some(ga))) = (parse_date(&get("Date")), (num(&f, col["FTHG"]), num(&f, col["FTAG"]))) else {
            rep.skipped += 1;
            continue;
        };
        let (home, away) = (get("HomeTeam"), get("AwayTeam"));
        let div = if get("Div").is_empty() { div_hint.unwrap_or("").to_string() } else { get("Div") };
        let Some(league) = div_league(&div) else {
            rep.skipped += 1;
            continue;
        };
        if home.is_empty() || away.is_empty() {
            rep.skipped += 1;
            continue;
        }
        if !on_or_after_floor(&date) {
            rep.rejected_before_floor += 1;
            continue;
        }
        let country = crate::crests::country_of_slug(league.slug());
        let (hc, ac) = (ent.club(&home, country), ent.club(&away, country));
        for (raw, c) in [(&home, hc), (&away, ac)] {
            if c.is_none() {
                unknown.insert(raw.clone());
            }
        }
        let (hn, an) = (hc.map(|c| crate::entities::display_name(&c.name).to_string()).unwrap_or_else(|| home.clone()), ac.map(|c| crate::entities::display_name(&c.name).to_string()).unwrap_or_else(|| away.clone()));
        let (hk, ak) = (ent.club_key(&home, country), ent.club_key(&away, country));
        let id = format!("fd-{}-{}-{}-{}", div, date, crate::entities::key(&home), crate::entities::key(&away));
        let side = |h: &str, a: &str| -> Option<BoxScore> {
            let b = BoxScore { shots: num(&f, col[h]), shots_on_target: num(&f, col[if h == "HS" { "HST" } else { "AST" }]), corners: num(&f, col[if h == "HS" { "HC" } else { "AC" }]), fouls: num(&f, col[if h == "HS" { "HF" } else { "AF" }]), yellows: num(&f, col[if h == "HS" { "HY" } else { "AY" }]), reds: num(&f, col[if h == "HS" { "HR" } else { "AR" }]), ht_gf: num(&f, col[if h == "HS" { "HTHG" } else { "HTAG" }]), ht_ga: num(&f, col[if h == "HS" { "HTAG" } else { "HTHG" }]) };
            let _ = a;
            (b != BoxScore::default()).then_some(b)
        };
        for (team, tk, opp, ok, is_home, gf, gl) in [(hn.clone(), hk.clone(), an.clone(), ak.clone(), true, gh, ga), (an, ak, hn, hk, false, ga, gh)] {
            out.push(TeamMatchRow {
                match_id: id.clone(),
                league: league.slug().to_string(),
                date: date.clone(),
                team,
                opp,
                home: is_home,
                gf,
                ga: gl,
                season: label.clone(),
                capability: Capability::BoxScoreOnly,
                club: tk,
                opp_club: ok,
                box_score: if is_home { side("HS", "AS") } else { side("AS", "HS") },
                ..Default::default()
            });
        }
        rep.matches += 1;
    }
    rep.rows = out.len();
    rep.unknown_clubs = unknown.into_iter().collect();
    Ok((out, rep))
}

#[derive(Debug, Default, Clone)]
pub struct HistoryReport {
    pub files: usize,
    pub matches: usize,
    /// competition files the site does not have for a season
    pub missing: usize,
    pub failed: Vec<String>,
    pub rejected_before_floor: usize,
    pub unknown_clubs: Vec<String>,
    pub cancelled: bool,
}

/// Imports every season from 2000-01 to the one starting in `last_year` for the six divisions into the history file of
/// `store`. A season already in the store is left alone, except the current one. `fetch` returns (HTTP status, body);
/// `progress(done, total, what)` returns false to cancel. One request per file: the caller paces them.
pub fn import_history(store: &CatalogStore, last_year: i32, fetch: &mut dyn FnMut(&str) -> Result<(u16, Vec<u8>)>, progress: &mut dyn FnMut(usize, usize, &str) -> bool) -> HistoryReport {
    let mut rep = HistoryReport::default();
    let mut hist = store.load_history().unwrap_or_else(|| TeamMatches { version: 1, season: season_label(&season_code(last_year).unwrap_or_default()).unwrap_or_default(), generated_at: String::new(), rows: vec![] });
    hist.season = season_label(&season_code(last_year).unwrap_or_default()).unwrap_or_default();
    hist.normalise();
    let codes = season_codes(last_year);
    let total = codes.len() * DIVISIONS.len();
    let mut done = 0;
    let mut unknown: std::collections::BTreeSet<String> = Default::default();
    'seasons: for code in &codes {
        let label = season_label(code).unwrap();
        for (div, slug) in DIVISIONS {
            if !progress(done, total, &format!("{label} {div}")) {
                rep.cancelled = true;
                break 'seasons;
            }
            done += 1;
            let have = hist.rows.iter().any(|r| r.season == label && r.league == slug);
            if have && label != hist.season {
                continue;
            }
            match fetch(&url(code, div)) {
                Ok((200, body)) => match parse_csv(&String::from_utf8_lossy(&body), code, Some(div)) {
                    Ok((rows, r)) => {
                        rep.files += 1;
                        rep.matches += r.matches;
                        rep.rejected_before_floor += r.rejected_before_floor;
                        unknown.extend(r.unknown_clubs);
                        hist.merge(rows);
                    }
                    Err(e) => rep.failed.push(format!("{label} {div}: {e}")),
                },
                Ok((404, _)) => rep.missing += 1,
                Ok((s, _)) => rep.failed.push(format!("{label} {div}: HTTP {s}")),
                Err(e) => rep.failed.push(format!("{label} {div}: {e}")),
            }
        }
        let _ = store.save_history(&hist);
    }
    let _ = store.save_history(&hist);
    rep.unknown_clubs = unknown.into_iter().collect();
    rep
}
