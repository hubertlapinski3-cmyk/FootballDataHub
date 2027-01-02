//! The official side of the Fantasy screens: a dated price snapshot read from the official app, the person's own team from
//! the same session, the next DFL fixtures, and the matching of the snapshot's names to the players of the app.
//!
//! A newer extraction is a drop-in: `fantasy-prices-YYYY-MM-DD.csv` with the same columns (and, for the team,
//! `fantasy-team-YYYY-MM-DD.json`, for the players' own pages `fantasy-player-details-` and `fantasy-matchday-points-`), either in place of the bundled files below or in the app's import folder. The date of
//! the label comes from the file name. A snapshot is never a feed: it goes stale at the deadline it was taken for.

use crate::entities::entities;
use crate::fantasy::{Appeared, Day, Details, Evidence, Extras, Keep, MAX_PER_CLUB, Next, Official, PlayerSeason, Pos, Src};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

/// The bundled snapshot: file name (its date is the label) and content.
pub const PRICES: (&str, &str) = ("fantasy-prices-2027-01-02.csv", include_str!("../data/fantasy/fantasy-prices-2027-01-02.csv"));
/// The same players' own pages, read in the same session.
pub const DETAILS: (&str, &str) = ("fantasy-player-details-2027-01-02.csv", include_str!("../data/fantasy/fantasy-player-details-2027-01-02.csv"));
pub const DAYS: (&str, &str) = ("fantasy-matchday-points-2027-01-02.csv", include_str!("../data/fantasy/fantasy-matchday-points-2027-01-02.csv"));
pub const TEAM: &str = include_str!("../data/fantasy/fantasy-team-2027-01-02.json");
/// Shown in place of a club nobody could read.
pub const NO_CLUB: &str = "Club unknown";
/// The largest real club list of 2026/27 has 36 players (Werder Bremen), five of them goalkeepers at most.
/// More official players than this, or more goalkeepers, in one club mean that its label was given to others too.
pub const CLUB_MAX: usize = 40;
pub const CLUB_MAX_GK: usize = 6;
/// Matchdays 15 to 17 as the DFL scheduled them (bundesliga.com, read 2027-01-02), kickoffs in UTC.
pub const FIXTURES: &str = include_str!("../data/fantasy/bundesliga-fixtures-2026-27.csv");

// ------------------------------------------------------------------ the price sheet

#[derive(Debug, Clone, PartialEq)]
pub struct PriceRow {
    pub name: String,
    pub pos: Pos,
    /// empty where the club could not be read
    pub club: String,
    pub price_m: f32,
    pub overall: i32,
    /// points per match; `None` where the screenshot cut it off
    pub avg: Option<i32>,
    pub owned: bool,
    pub unavailable: bool,
    /// the last five matches, oldest first; empty where the list does not say
    pub last5: Vec<Appeared>,
    pub details: Option<Details>,
    pub days: Vec<Day>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PriceSheet {
    pub captured: NaiveDate,
    /// read row by row from the app itself, not from pictures of it
    pub direct: bool,
    pub rows: Vec<PriceRow>,
    /// lines that could not be read, with the reason: reported, never dropped in silence
    pub rejected: Vec<String>,
}

/// One CSV line: commas separate, double quotes protect.
fn cells(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (vec![], String::new(), false);
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn date_in(name: &str) -> Option<NaiveDate> {
    (0..name.len().saturating_sub(9)).filter_map(|i| name.get(i..i + 10)).filter(|s| s.starts_with(|c: char| c.is_ascii_digit())).find_map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}

impl PriceSheet {
    /// Reads a snapshot. The columns are found by their header, in any order. A file without a date in its name or without
    /// one of the columns is refused; a single unreadable line goes to `rejected`.
    pub fn parse(file_name: &str, text: &str) -> Result<PriceSheet, String> {
        let captured = date_in(file_name).ok_or_else(|| format!("{file_name}: no capture date (YYYY-MM-DD) in the file name"))?;
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
        let head = cells(lines.next().ok_or_else(|| format!("{file_name}: empty"))?.1);
        let col = |n: &str| head.iter().position(|h| h.eq_ignore_ascii_case(n)).ok_or_else(|| format!("{file_name}: column {n} is missing"));
        let (name, pos, club, price, overall, avg, owned, un) = (col("name")?, col("pos")?, col("club")?, col("price_m")?, col("overall_pts")?, col("avg_pts")?, col("owned")?, col("unavailable")?);
        let last5 = col("last5_oldest_first").ok();
        let yes = |s: &str| matches!(s.to_ascii_lowercase().as_str(), "yes" | "true" | "1");
        let (mut rows, mut rejected) = (vec![], vec![]);
        for (i, l) in lines {
            let c = cells(l);
            let row = || -> Result<PriceRow, String> {
                if c.len() != head.len() {
                    return Err(format!("{} cells instead of {}", c.len(), head.len()));
                }
                let price_m: f32 = c[price].parse().map_err(|_| format!("price {:?}", c[price]))?;
                if c[name].is_empty() || !price_m.is_finite() || price_m <= 0.0 {
                    return Err("no name or no price".into());
                }
                Ok(PriceRow {
                    name: c[name].clone(),
                    pos: Pos::ALL.into_iter().find(|p| p.label() == c[pos]).ok_or_else(|| format!("position {:?}", c[pos]))?,
                    club: c[club].clone(),
                    price_m,
                    overall: c[overall].parse().map_err(|_| format!("points {:?}", c[overall]))?,
                    avg: if c[avg].is_empty() { None } else { Some(c[avg].parse().map_err(|_| format!("average {:?}", c[avg]))?) },
                    owned: yes(&c[owned]),
                    unavailable: yes(&c[un]),
                    last5: last5.map(|k| c[k].split_whitespace().filter_map(Appeared::parse).collect()).unwrap_or_default(),
                    details: None,
                    days: vec![],
                })
            };
            match row() {
                Ok(r) => rows.push(r),
                Err(e) => rejected.push(format!("line {}: {e}: {l}", i + 1)),
            }
        }
        if rows.is_empty() {
            return Err(format!("{file_name}: no player in it"));
        }
        Ok(PriceSheet { captured, direct: last5.is_some(), rows, rejected })
    }

    pub fn bundled() -> Option<PriceSheet> {
        let mut s = PriceSheet::parse(PRICES.0, PRICES.1).ok()?;
        for (name, text) in [DETAILS, DAYS] {
            s.add_pages(name, text).ok()?;
        }
        Some(s)
    }

    /// Adds what the players' own pages say: ownership, minutes, starts and last season, or the points of every matchday,
    /// told apart by the columns. Players are found by name and club as the list spells them; a line that fits nobody or
    /// cannot be read goes to `rejected`.
    pub fn add_pages(&mut self, file_name: &str, text: &str) -> Result<(), String> {
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
        let head = cells(lines.next().ok_or_else(|| format!("{file_name}: empty"))?.1);
        let col = |n: &str| head.iter().position(|h| h.eq_ignore_ascii_case(n)).ok_or_else(|| format!("{file_name}: column {n} is missing"));
        let (name, club) = (col("name")?, col("club")?);
        let by_day = col("matchday").is_ok();
        let c = if by_day { [col("matchday")?, col("points")?, col("minutes")?, col("status")?] } else { [col("owned_pct")?, col("avg_minutes")?, col("starts")?, col("last_season_pts")?] };
        let at: HashMap<(String, String), usize> = self.rows.iter().enumerate().map(|(i, r)| ((r.name.clone(), r.club.clone()), i)).collect();
        for (i, l) in lines {
            let v = cells(l);
            let mut read = || -> Option<()> {
                let row = &mut self.rows[*at.get(&(v.get(name)?.clone(), v.get(club)?.clone()))?];
                let cell = |k: usize| v.get(c[k]).map(String::as_str);
                if by_day {
                    let day = Day { matchday: cell(0)?.parse().ok()?, points: cell(1)?.parse().ok()?, minutes: cell(2)?.parse().ok()?, status: cell(3).and_then(Appeared::parse) };
                    row.days.retain(|d| d.matchday != day.matchday);
                    row.days.push(day);
                } else {
                    row.details = Some(Details { owned_pct: cell(0)?.parse().ok()?, avg_minutes: cell(1)?.parse().ok()?, starts: cell(2)?.parse().ok()?, last_season: cell(3)?.parse().ok()? });
                }
                Some(())
            };
            if read().is_none() {
                self.rejected.push(format!("{file_name} line {}: {l}", i + 1));
            }
        }
        for r in &mut self.rows {
            r.days.sort_by_key(|d| d.matchday);
            // nobody opened the first matchdays of players without a minute all season
            if let (Some(first), 0, Some(0)) = (r.days.first().map(|d| d.matchday), r.overall, r.details.map(|d| d.avg_minutes)) {
                r.days.splice(0..0, (1..first).map(|matchday| Day { matchday, points: 0, minutes: 0, status: Some(Appeared::Out) }));
            }
        }
        Ok(())
    }

    /// The source line every official number carries.
    pub fn label(&self) -> String {
        format!("Official Bundesliga Fantasy data, read {} on {}", if self.direct { "in the official app" } else { "from app screenshots" }, self.captured.format("%-d %b %Y"))
    }

    /// The moment the snapshot stops describing the coming matchday: the team sheet's deadline, else a week after capture.
    pub fn valid_until(&self, team: Option<&TeamSheet>) -> DateTime<Utc> {
        team.filter(|t| t.captured == self.captured).map(|t| t.deadline).unwrap_or_else(|| (self.captured + Duration::days(7)).and_hms_opt(0, 0, 0).unwrap().and_utc())
    }
}

impl PriceRow {
    /// The appearances the two point figures imply, when they agree: the total is the average times a whole number of
    /// matches, up to rounding, and not more than `played` matchdays. `None` marks a probable misreading.
    pub fn appearances(&self, played: u32) -> Option<u32> {
        let avg = self.avg?;
        if avg == 0 {
            return (self.overall == 0).then_some(0);
        }
        let n = (self.overall as f64 / avg as f64).round();
        (n >= 1.0 && n <= played as f64 && (self.overall as f64 - n * avg as f64).abs() <= n).then_some(n as u32)
    }
}

// ------------------------------------------------------------------ the team sheet

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TeamPlayer {
    pub name: String,
    pub pos: Pos,
    #[serde(default)]
    pub star: bool,
    /// the crest in the team tab, where it was read: it beats the price list
    #[serde(default)]
    pub club: String,
}

/// The TEAM tab of the same session. Market value and bank are two official numbers; the app never merges them into an
/// invented one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TeamSheet {
    pub captured: NaiveDate,
    /// the matchday the team was being set for
    pub matchday: u32,
    pub deadline: DateTime<Utc>,
    pub market_value_m: f64,
    pub bank_m: f64,
    pub start_budget_m: f64,
    pub unlimited_transfers: bool,
    /// (matchday, official points of the team) of the last matchdays, oldest first
    #[serde(default)]
    pub past: Vec<(u32, i32)>,
    pub xi: Vec<TeamPlayer>,
    pub bench: Vec<TeamPlayer>,
}

impl TeamSheet {
    pub fn parse(text: &str) -> Result<TeamSheet, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
    pub fn bundled() -> Option<TeamSheet> {
        TeamSheet::parse(TEAM).ok()
    }
    pub fn players(&self) -> impl Iterator<Item = &TeamPlayer> {
        self.xi.iter().chain(&self.bench)
    }
    /// What a full rebuild of the squad can cost: the official market value plus the official bank.
    pub fn spend_m(&self) -> f64 {
        self.market_value_m + self.bank_m
    }
    /// The mismatch to show when value and bank together are not the starting budget.
    pub fn discrepancy(&self) -> Option<String> {
        let d = self.spend_m() - self.start_budget_m;
        (d.abs() > 0.005).then(|| format!("{:.2}M + {:.2}M = {:.2}M, {:.2}M {} the {:.0}M every team started with. The app does not say why, so both stay as the app showed them.", self.market_value_m, self.bank_m, self.spend_m(), d.abs(), if d > 0.0 { "above" } else { "below" }, self.start_budget_m))
    }
}

/// The newest snapshot and team sheet of the import folder, where they are newer than the bundled ones. A file that
/// cannot be read is reported beside the sheet that is used instead.
pub fn load(import: &Path) -> (Option<PriceSheet>, Option<TeamSheet>, Vec<String>) {
    let (mut sheet, mut team, mut errors) = (PriceSheet::bundled(), TeamSheet::bundled(), vec![]);
    for f in std::fs::read_dir(import).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().to_lowercase();
        let (csv, json) = (name.contains("price") && name.ends_with(".csv"), name.contains("team") && name.ends_with(".json"));
        if !name.contains("fantasy") || !(csv || json) {
            continue;
        }
        let text = std::fs::read_to_string(f.path()).map_err(|e| format!("{name}: {e}"));
        if csv {
            match text.and_then(|t| PriceSheet::parse(&name, &t)) {
                Ok(s) if sheet.as_ref().is_none_or(|b| s.captured > b.captured) => sheet = Some(s),
                Ok(_) => {}
                Err(e) => errors.push(e),
            }
        } else {
            match text.and_then(|t| TeamSheet::parse(&t).map_err(|e| format!("{name}: {e}"))) {
                Ok(s) if team.as_ref().is_none_or(|b| s.captured > b.captured) => team = Some(s),
                Ok(_) => {}
                Err(e) => errors.push(e),
            }
        }
    }
    // the pages of the players belong to the list of the same day
    if let Some(s) = &mut sheet {
        for f in std::fs::read_dir(import).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().to_lowercase();
            if (name.contains("player-details") || name.contains("matchday-points")) && name.ends_with(".csv") && date_in(&name) == Some(s.captured) {
                if let Err(e) = std::fs::read_to_string(f.path()).map_err(|e| format!("{name}: {e}")).and_then(|t| s.add_pages(&name, &t)) {
                    errors.push(e);
                }
            }
        }
    }
    (sheet, team, errors)
}

// ------------------------------------------------------------------ fixtures

/// Where the coming fixtures start: `today`, or the end of a matchday that is under way on it. Its deadline has passed, and
/// without the cut the clubs still to play would show this matchday beside the next one of the others.
pub fn fixtures_from(today: &str) -> String {
    let mut days: BTreeMap<String, (String, String)> = BTreeMap::new();
    for c in FIXTURES.lines().skip(1).map(cells).filter(|c| c.len() == 4) {
        let d = days.entry(c[0].clone()).or_insert_with(|| (c[1].clone(), c[1].clone()));
        *d = (d.0.clone().min(c[1].clone()), d.1.clone().max(c[1].clone()));
    }
    days.into_values().find(|d| d.0.as_str() < today && today <= d.1.as_str()).map(|d| d.1 + "~").unwrap_or_else(|| today.to_string())
}

/// The coming fixtures of every club from the bundled DFL schedule, soonest first; what kicked off before `today` is gone.
pub fn scheduled_next(today: &str) -> BTreeMap<String, Vec<Next>> {
    let mut out: BTreeMap<String, Vec<Next>> = BTreeMap::new();
    for l in FIXTURES.lines().skip(1) {
        let c = cells(l);
        if c.len() != 4 || c[1].as_str() < today {
            continue;
        }
        let (h, a) = (club_key(&c[2]), club_key(&c[3]));
        for (club, opp, name, home) in [(&h, &a, &c[3], true), (&a, &h, &c[2], false)] {
            out.entry(club.clone()).or_default().push(Next { opponent_club: opp.clone(), opponent: name.clone(), home, date: c[1].clone(), estimated: false });
        }
    }
    out
}

/// The three-letter code of a Bundesliga club of 2026/27 by its key, as German tables print it.
pub fn code(club: &str) -> Option<&'static str> {
    static CODES: std::sync::OnceLock<HashMap<String, &'static str>> = std::sync::OnceLock::new();
    CODES.get_or_init(|| {
        [("FC Bayern München", "FCB"), ("Borussia Dortmund", "BVB"), ("Bayer 04 Leverkusen", "B04"), ("RB Leipzig", "RBL"), ("VfB Stuttgart", "VFB"), ("Eintracht Frankfurt", "SGE"), ("TSG Hoffenheim", "TSG"), ("SC Freiburg", "SCF"), ("SV Werder Bremen", "SVW"), ("FC Augsburg", "FCA"), ("1. FSV Mainz 05", "M05"), ("Borussia Mönchengladbach", "BMG"), ("1. FC Union Berlin", "FCU"), ("1. FC Köln", "KOE"), ("Hamburger SV", "HSV"), ("FC Schalke 04", "S04"), ("SC Paderborn 07", "SCP"), ("SV Elversberg", "ELV")].into_iter().map(|(n, c)| (club_key(n), c)).collect()
    }).get(club).copied()
}

pub fn club_key(name: &str) -> String {
    entities().club_key(name, Some("Germany"))
}

// ------------------------------------------------------------------ names

/// Lowercase ASCII words of a person's name. Accents go, ß is ss, hyphens and apostrophes split, and the German spellings
/// ae, oe, ue fall together with the plain vowel, on both sides of a comparison.
pub fn fold(name: &str) -> Vec<String> {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ą' | 'ă' | 'ā' | 'æ' => s.push('a'),
            'ç' | 'ć' | 'č' => s.push('c'),
            'ď' | 'đ' | 'ð' => s.push('d'),
            'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' | 'ē' | 'ė' | 'ə' => s.push('e'),
            'ğ' | 'ģ' => s.push('g'),
            'í' | 'ì' | 'î' | 'ï' | 'ı' | 'ī' | 'į' => s.push('i'),
            'ķ' => s.push('k'),
            'ł' | 'ľ' | 'ļ' => s.push('l'),
            'ñ' | 'ń' | 'ň' | 'ņ' => s.push('n'),
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ő' | 'ō' | 'œ' => s.push('o'),
            'ř' => s.push('r'),
            'ś' | 'š' | 'ş' | 'ș' => s.push('s'),
            'ß' => s.push_str("ss"),
            'ť' | 'ţ' | 'ț' => s.push('t'),
            'þ' => s.push_str("th"),
            'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' | 'ū' | 'ų' => s.push('u'),
            'ý' | 'ÿ' => s.push('y'),
            'ź' | 'ż' | 'ž' => s.push('z'),
            // combining accents (a decomposed spelling) vanish instead of splitting the word
            '\u{300}'..='\u{36f}' => {}
            c if c.is_ascii_alphanumeric() => s.push(c),
            _ => s.push(' '),
        }
    }
    let s = s.replace("ae", "a").replace("oe", "o").replace("ue", "u").replace("ss", "s");
    s.split_whitespace().map(String::from).collect()
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let d = diag + (x != *y) as usize;
            diag = row[j + 1];
            row[j + 1] = d.min(diag + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// How a row found its player, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    Name,
    KnownAlias,
    PartOfName,
    InitialAndSurname,
    OneLetterOff,
    Surname,
}

impl How {
    pub fn label(self) -> &'static str {
        ["same name", "known alias", "part of the name", "initial and surname", "a letter off", "surname at the same club"][self as usize]
    }
}

struct Named {
    words: Vec<String>,
    sorted: Vec<String>,
    joined: String,
    club: String,
}

impl Named {
    fn new(name: &str, club: String) -> Named {
        let words = fold(name);
        let mut sorted = words.clone();
        sorted.sort();
        Named { joined: words.join(" "), words, sorted, club }
    }
    fn fits(&self, o: &Named, how: How) -> bool {
        let (Some(a), Some(b)) = (self.words.last(), o.words.last()) else { return false };
        let same_club = self.club == o.club && !self.club.is_empty();
        match how {
            // "Minjae Kim" is "Kim Min-Jae": the same letters in the same round order, however they are split
            How::Name => self.sorted == o.sorted || {
                let (a, b) = (self.words.concat(), o.words.concat());
                a.len() == b.len() && (a.clone() + &a).contains(&b)
            },
            How::KnownAlias => false,
            How::PartOfName => {
                let (s, l) = if self.words.len() <= o.words.len() { (self, o) } else { (o, self) };
                s.words.iter().all(|w| l.words.contains(w)) && (s.words.len() > 1 || same_club && s.words[0].len() >= 4)
            }
            How::InitialAndSurname => same_club && a == b && self.words[0].chars().next() == o.words[0].chars().next(),
            How::OneLetterOff => distance(&self.joined, &o.joined) <= if same_club && self.joined.len() >= 12 { 2 } else { 1 } && (same_club || self.joined.len() >= 10),
            How::Surname => same_club && a == b && a.len() >= 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Matched {
    pub row: usize,
    pub id: u64,
    pub how: How,
}

/// What the matching did, kept whole: nothing is dropped without a line here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchReport {
    pub matched: Vec<Matched>,
    /// snapshot rows without a player in the app (they stay in the lists with their official numbers only)
    pub unmatched_rows: Vec<String>,
    /// of those, the ones at 9M or more: the target is none
    pub unmatched_dear: Vec<String>,
    /// app players without a row in the snapshot
    pub unmatched_players: Vec<String>,
    /// club or position differ from the match data: the official value stands
    pub conflicts: Vec<String>,
    /// point figures that contradict each other: shown as captured, left out of the calibration
    pub doubtful: Vec<String>,
    pub rejected: Vec<String>,
    /// the matches that did not rest on the whole name
    pub loose: Vec<String>,
    /// notes about the person's own fifteen
    pub squad: Vec<String>,
    /// players whose club is still unknown: outside the limit of three per club, and flagged
    pub no_club: Vec<String>,
    /// clubs with impossibly many players: the snapshot cannot be trusted, and no plan is made from it
    pub alarm: Vec<String>,
}

impl MatchReport {
    pub fn summary(&self) -> String {
        format!("{} of {} official players matched to match data", self.matched.len(), self.matched.len() + self.unmatched_rows.len())
    }
    /// The log file.
    pub fn text(&self, label: &str) -> String {
        let mut s = format!("{label}\n{}\n", self.summary());
        for (t, v) in [("ALARM: clubs with too many players, the club column is wrong", &self.alarm), ("Club unknown (not counted in the limit per club)", &self.no_club), ("Official players of 9M or more without match data", &self.unmatched_dear), ("Official players without match data", &self.unmatched_rows), ("Players with match data but no official price", &self.unmatched_players), ("Club or position differ from the match data (the official value is used)", &self.conflicts), ("Points that contradict the average (not used to calibrate)", &self.doubtful), ("Matched on less than the whole name", &self.loose), ("Own squad", &self.squad), ("Lines that could not be read", &self.rejected)] {
            s += &format!("\n{t}: {}\n", v.len());
            for l in v {
                s += &format!("  {l}\n");
            }
        }
        s
    }
}

/// Matches rows to players, strongest evidence first. A step only pairs a row and a player that single each other out among
/// those still free, so two candidates are left open and reported instead of guessed; a shared club settles namesakes.
pub fn match_rows(rows: &[PriceRow], players: &[PlayerSeason]) -> Vec<Matched> {
    let r: Vec<Named> = rows.iter().map(|x| Named::new(&x.name, if x.club.is_empty() { String::new() } else { club_key(&x.club) })).collect();
    let p: Vec<Named> = players.iter().map(|x| Named::new(&x.name, x.club.clone())).collect();
    let by_id: HashMap<u64, usize> = players.iter().enumerate().map(|(i, x)| (x.id, i)).collect();
    let (mut row_free, mut player_free) = (vec![true; r.len()], vec![true; p.len()]);
    let mut out = vec![];
    for how in [How::Name, How::KnownAlias, How::PartOfName, How::InitialAndSurname, How::OneLetterOff, How::Surname] {
        let mut pairs: Vec<(usize, usize)> = vec![];
        for i in (0..r.len()).filter(|&i| row_free[i]) {
            if how == How::KnownAlias {
                let ids: BTreeSet<usize> = entities().players_named(&rows[i].name).iter().flat_map(|e| &e.whoscored).filter_map(|id| by_id.get(id).copied()).filter(|&k| player_free[k]).collect();
                pairs.extend(ids.into_iter().map(|k| (i, k)));
            } else {
                pairs.extend((0..p.len()).filter(|&k| player_free[k] && r[i].fits(&p[k], how)).map(|k| (i, k)));
            }
        }
        for same_club in [true, false] {
            let open: Vec<(usize, usize)> = pairs.iter().copied().filter(|&(i, k)| row_free[i] && player_free[k] && (!same_club || !r[i].club.is_empty() && r[i].club == p[k].club)).collect();
            for &(i, k) in &open {
                if open.iter().filter(|x| x.0 == i).count() == 1 && open.iter().filter(|x| x.1 == k).count() == 1 {
                    row_free[i] = false;
                    player_free[k] = false;
                    out.push(Matched { row: i, id: players[k].id, how });
                }
            }
        }
    }
    out.sort_by_key(|m| m.row);
    out
}

// ------------------------------------------------------------------ putting it together

/// Ids of players the app has no match data for start here, clear of WhoScored's. They come from the name, so they stay
/// the same from start to start.
pub const OFFICIAL_ONLY: u64 = 3_000_000_000_000;

pub fn official_id(name: &str) -> u64 {
    let h = fold(name).join(" ").bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    OFFICIAL_ONLY + h % 1_000_000_000_000
}

fn bare(name: &str, pos: Pos, club: &str) -> PlayerSeason {
    let short = match name.split_whitespace().collect::<Vec<_>>()[..] {
        [first, .., last] => format!("{}. {last}", first.chars().next().unwrap_or(' ')),
        _ => name.to_string(),
    };
    PlayerSeason { id: official_id(name), name: name.to_string(), short, team: if club.is_empty() { NO_CLUB.into() } else { club.to_string() }, club: if club.is_empty() { String::new() } else { club_key(club) }, pos, matches: 0, minutes: 0.0, tally: [0; Src::COUNT], extras: Extras::default(), xg: 0.0, xa: 0.0, total: 0, pts_90: 0.0, floor_pts_90: 0.0, ceiling_pts_90: 0.0, recent5: 0.0, log: vec![], price_m: None, value_per_m: None, buy_score: 0, proj_next: None, official: None, evidence: Evidence::Nothing, model: None }
}

/// The person's fifteen as ids of the merged player list, in the order of the team sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Team {
    pub xi: Vec<u64>,
    pub bench: Vec<u64>,
    pub stars: Vec<u64>,
    /// squad players the snapshot has no price for
    pub unpriced: Vec<u64>,
    /// the part of the official market value the listed prices leave open, and each unpriced player's even share of it
    pub open_m: f64,
    pub share_m: f64,
}

impl Team {
    pub fn squad(&self) -> Vec<u64> {
        self.xi.iter().chain(&self.bench).copied().collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Merged {
    pub players: Vec<PlayerSeason>,
    pub report: MatchReport,
    pub team: Option<Team>,
    /// id a row had while the app knew no match data for it -> the player it belongs to now
    pub moved: BTreeMap<u64, u64>,
}

/// Lays the snapshot over the players of the app. Price, points, club, position and the rest are the official ones
/// (a difference from the match data is logged). Rows without a player join the list with their
/// official numbers only. Squad players missing from both stay in the squad without a price or a projection.
pub fn merge(mut players: Vec<PlayerSeason>, sheet: &PriceSheet, team: Option<&TeamSheet>, played: u32) -> Merged {
    let mut rep = MatchReport { rejected: sheet.rejected.clone(), ..Default::default() };
    rep.matched = match_rows(&sheet.rows, &players);
    let of_row: HashMap<usize, &Matched> = rep.matched.iter().map(|m| (m.row, m)).collect();
    let mut at: HashMap<u64, usize> = players.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
    let mut moved = BTreeMap::new();
    let mut ids = vec![];
    for (i, r) in sheet.rows.iter().enumerate() {
        let trusted = r.appearances(played);
        if trusted.is_none() {
            rep.doubtful.push(format!("{}: {} points, {} per match", r.name, r.overall, r.avg.map(|a| a.to_string()).unwrap_or_else(|| "no average".into())));
        }
        let official = Official { price_m: r.price_m, overall: r.overall, avg: r.avg, unavailable: r.unavailable, appearances: trusted, last5: r.last5.clone(), details: r.details, days: r.days.clone() };
        let k = match of_row.get(&i) {
            Some(m) => {
                let k = at[&m.id];
                let p = &mut players[k];
                if !r.club.is_empty() {
                    if p.club != club_key(&r.club) {
                        rep.conflicts.push(format!("{}: {} officially, {} in the match data", r.name, r.club, p.team));
                        p.club = club_key(&r.club);
                    }
                    p.team = r.club.clone();
                }
                if p.pos != r.pos {
                    rep.conflicts.push(format!("{}: {} officially, {} in the match data", r.name, r.pos.label(), p.pos.label()));
                    p.pos = r.pos;
                }
                if m.how != How::Name {
                    rep.loose.push(format!("{} -> {} ({})", r.name, p.name, m.how.label()));
                }
                moved.insert(official_id(&r.name), m.id);
                k
            }
            None => {
                let line = format!("{} · {} · {} · {:.2}M", r.name, r.pos.label(), if r.club.is_empty() { NO_CLUB } else { &r.club }, r.price_m);
                if r.price_m >= 9.0 {
                    rep.unmatched_dear.push(line.clone());
                }
                rep.unmatched_rows.push(line);
                let mut p = bare(&r.name, r.pos, &r.club);
                p.evidence = Evidence::OfficialOnly;
                p.matches = trusted.unwrap_or(0);
                at.insert(p.id, players.len());
                players.push(p);
                players.len() - 1
            }
        };
        players[k].official = Some(official);
        players[k].price_m = Some(r.price_m);
        ids.push(players[k].id);
    }
    // one spelling for a whole club, whether its players are in the match data, in the list or in both
    let spelled: HashMap<String, &String> = sheet.rows.iter().filter(|r| !r.club.is_empty()).map(|r| (club_key(&r.club), &r.club)).collect();
    for p in players.iter_mut().filter(|p| p.official.is_none()) {
        if let Some(n) = spelled.get(&p.club) {
            p.team = n.to_string();
        }
    }
    rep.unmatched_players = players.iter().filter(|p| p.official.is_none()).map(|p| format!("{} · {} · {} · {:.0} min", p.name, p.pos.label(), p.team, p.minutes)).collect();

    let team = team.map(|t| {
        let mut out = Team::default();
        for (k, tp) in t.players().enumerate() {
            let want = fold(&tp.name);
            let ends = |n: &str| fold(n).ends_with(&want);
            // the surname among the rows marked as owned, then among all rows, then among the app's own players
            let only = |v: Vec<u64>| if v.len() == 1 { Some(v[0]) } else { None };
            let in_rows = |owned: bool| only(sheet.rows.iter().zip(&ids).filter(|(r, _)| (!owned || r.owned) && (owned || r.pos == tp.pos) && ends(&r.name)).map(|(_, id)| *id).collect());
            let found = in_rows(true).or_else(|| {
                let id = in_rows(false)?;
                rep.squad.push(format!("{}: taken as {}, the only {} of that name in the snapshot, though not marked as owned there", tp.name, players[at[&id]].name, tp.pos.label()));
                Some(id)
            }).or_else(|| {
                let id = only(players.iter().filter(|p| p.pos == tp.pos && ends(&p.name)).map(|p| p.id).collect())?;
                rep.squad.push(format!("{}: taken as {} of {}; no official price", tp.name, players[at[&id]].name, players[at[&id]].team));
                Some(id)
            });
            let id = found.unwrap_or_else(|| {
                rep.squad.push(format!("{}: in neither the snapshot nor the match data; no price or projection{}", tp.name, if tp.club.is_empty() { String::new() } else { format!(", {} by the team tab", tp.club) }));
                let p = bare(&tp.name, tp.pos, &tp.club);
                let id = p.id;
                at.entry(id).or_insert_with(|| {
                    players.push(p);
                    players.len() - 1
                });
                id
            });
            moved.entry(official_id(&tp.name)).or_insert(id);
            let p = &mut players[at[&id]];
            // the team tab itself is the better witness for the position of an owned player
            p.pos = tp.pos;
            if !tp.club.is_empty() && p.club != club_key(&tp.club) {
                rep.squad.push(format!("{}: {} by the team tab, not {}", tp.name, tp.club, p.team));
                p.club = club_key(&tp.club);
                p.team = tp.club.clone();
            }
            if p.official.is_none() {
                out.unpriced.push(id);
            }
            if k < t.xi.len() { &mut out.xi } else { &mut out.bench }.push(id);
            if tp.star {
                out.stars.push(id);
            }
        }
        // the official app allows three players per club: a fourth means a misread club. The label of a player the snapshot
        // does not mark as owned is the weakest; without match data to correct it his club is not known.
        let squad = out.squad();
        for id in &squad {
            let p = &players[at[id]];
            let mates = squad.iter().filter(|o| !p.club.is_empty() && players[at[*o]].club == p.club).count();
            let marked = ids.iter().zip(&sheet.rows).any(|(i, r)| i == id && r.owned);
            if mates > MAX_PER_CLUB && p.evidence == Evidence::OfficialOnly && !marked {
                rep.squad.push(format!("{}: the snapshot says {}, but that would be {mates} players of one club, which the official app does not allow; club treated as not known", p.name, p.team));
                let p = &mut players[at[id]];
                p.club.clear();
                p.team = NO_CLUB.into();
            }
        }
        let listed: f64 = out.squad().iter().filter_map(|id| players[at[id]].official.as_ref()).map(|o| o.price_m as f64).sum();
        out.open_m = (t.market_value_m - listed).max(0.0);
        out.share_m = if out.unpriced.is_empty() { 0.0 } else { out.open_m / out.unpriced.len() as f64 };
        if !out.unpriced.is_empty() {
            rep.squad.push(format!("{} squad players have no listed price; the official value leaves {:.2}M for them together", out.unpriced.len(), out.open_m));
        }
        out
    });
    rep.no_club = players.iter().filter(|p| p.official.is_some() && p.club.is_empty()).map(|p| format!("{} · {} · {:.2}M", p.name, p.pos.label(), p.price_m.unwrap_or(0.0))).collect();
    rep.alarm = crowded_clubs(&players);
    moved.retain(|a, b| a != b);
    Merged { players, report: rep, team, moved }
}

/// Clubs with more official players, or more goalkeepers, than a squad can have. A snapshot whose unreadable crests fell
/// back to one club shows up here.
pub fn crowded_clubs(players: &[PlayerSeason]) -> Vec<String> {
    let mut n: BTreeMap<&str, (usize, usize, &str)> = BTreeMap::new();
    for p in players.iter().filter(|p| p.official.is_some() && !p.club.is_empty()) {
        let e = n.entry(&p.club).or_insert((0, 0, &p.team));
        e.0 += 1;
        e.1 += (p.pos == Pos::GK) as usize;
    }
    n.values().filter(|e| e.0 > CLUB_MAX || e.1 > CLUB_MAX_GK).map(|(all, gk, team)| format!("{team}: {all} players, {gk} of them goalkeepers (at most {CLUB_MAX} and {CLUB_MAX_GK} are plausible)")).collect()
}

/// Carries what the person saved over to the ids of today, and puts the official team in once per snapshot. True when
/// something changed.
pub fn settle(keep: &mut Keep, m: &Merged, team: Option<&TeamSheet>) -> bool {
    let before = keep.clone();
    let here: BTreeMap<u64, &str> = m.players.iter().map(|p| (p.id, p.name.as_str())).collect();
    let lost = std::mem::take(&mut keep.names);
    let now = |id: u64| {
        let id = m.moved.get(&id).copied().unwrap_or(id);
        if here.contains_key(&id) {
            return id;
        }
        let Some(name) = lost.get(&id).map(|n| fold(n)) else { return id };
        here.iter().find(|(_, n)| fold(n) == name).map(|(i, _)| *i).unwrap_or(id)
    };
    for v in [&mut keep.squad, &mut keep.stars, &mut keep.shortlist, &mut keep.xi].into_iter().chain(&mut keep.draft) {
        v.iter_mut().for_each(|id| *id = now(*id));
    }
    keep.start = std::mem::take(&mut keep.start).into_iter().map(|(k, v)| (now(k), v)).collect();
    if let (Some(t), Some(ids)) = (team, &m.team) {
        // the day of the team, not of the prices: a newer price list alone leaves the squad as the person set it
        let date = t.captured.to_string();
        if keep.team_of != date {
            put_team(keep, t, ids);
            keep.team_of = date;
        }
    }
    for id in keep.squad.iter().chain(&keep.shortlist).chain(keep.draft.iter().flatten()).chain(keep.start.keys()) {
        if let Some(n) = here.get(id).map(|n| n.to_string()).or_else(|| lost.get(id).cloned()) {
            keep.names.insert(*id, n);
        }
    }
    *keep != before
}

/// Sets squad, eleven, Stars and budget to the official team.
pub fn put_team(keep: &mut Keep, t: &TeamSheet, ids: &Team) {
    keep.squad = ids.squad();
    keep.xi = ids.xi.clone();
    keep.stars = ids.stars.clone();
    keep.draft = None;
    keep.budget_m = t.spend_m() as f32;
}

/// Why a player cannot be transferred in, if anything stands against it. `squad` holds the clubs of the other players.
pub fn transfer_block(p: &PlayerSeason, squad_clubs: &[&str]) -> Option<String> {
    match &p.official {
        None => Some("no official price in the snapshot".into()),
        Some(o) if o.unavailable => Some("marked unavailable in the official app".into()),
        _ if !p.club.is_empty() && squad_clubs.iter().filter(|c| **c == p.club).count() >= MAX_PER_CLUB => Some(format!("already {MAX_PER_CLUB} players of {}", p.team)),
        _ => None,
    }
}
