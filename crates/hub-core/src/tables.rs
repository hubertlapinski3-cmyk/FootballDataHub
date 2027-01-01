//! League tables, team seasons and season profiles, aggregated from the stored team rows (`team_matches.json`).

use crate::catalog::TeamMatchRow;

/// Columns of the league table, in order.
pub const COLUMNS: [&str; 13] = ["MP", "W", "D", "L", "GF", "GA", "GD", "Pts", "xG", "xGA", "xGD", "PPDA", "Tilt%"];

/// One club's season in one competition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableRow {
    pub team: String,
    /// canonical club key (the rows of one club share it whatever the feed called it)
    pub club: String,
    pub league: String,
    pub season: String,
    pub mp: u32,
    pub w: u32,
    pub d: u32,
    pub l: u32,
    pub gf: u32,
    pub ga: u32,
    pub pts: u32,
    /// matches that carry event data: xG, PPDA and field tilt cover only these
    pub ev: u32,
    pub xg: f64,
    pub xga: f64,
    /// mean of the event matches that have one
    pub ppda: Option<f64>,
    /// mean share (0..1) of both teams' final-third passes, over the event matches
    pub tilt: f64,
    /// shots, shots on target and corners of the box scores that have them
    pub shots: u32,
    pub shots_on_target: u32,
    pub corners: u32,
    pub box_matches: u32,
}

impl TableRow {
    pub fn gd(&self) -> i32 {
        self.gf as i32 - self.ga as i32
    }
    /// False when no match of the season has event data: xG, PPDA and field tilt do not exist for it.
    pub fn has_events(&self) -> bool {
        self.ev > 0
    }
    pub fn xgd(&self) -> f64 {
        self.xg - self.xga
    }
    /// A result figure per game.
    pub fn per_game(&self, v: f64) -> f64 {
        if self.mp == 0 { 0.0 } else { v / self.mp as f64 }
    }
    /// An event figure per event match (the matches without events are not counted as zeros).
    pub fn per_event_game(&self, v: f64) -> f64 {
        if self.ev == 0 { 0.0 } else { v / self.ev as f64 }
    }
    /// The value of table column `i` (see `COLUMNS`); a missing event figure sorts last.
    pub fn value(&self, i: usize) -> f64 {
        match i {
            0 => self.mp as f64,
            1 => self.w as f64,
            2 => self.d as f64,
            3 => self.l as f64,
            4 => self.gf as f64,
            5 => self.ga as f64,
            6 => self.gd() as f64,
            7 => self.pts as f64,
            8..=12 if !self.has_events() => f64::NEG_INFINITY,
            8 => self.xg,
            9 => self.xga,
            10 => self.xgd(),
            11 => self.ppda.unwrap_or(f64::INFINITY),
            _ => self.tilt * 100.0,
        }
    }
    /// Text of table column `i`; the event-only columns read a dash when no match of the season has event data.
    pub fn text(&self, i: usize) -> String {
        match i {
            0..=5 | 7 => format!("{}", self.value(i) as i64),
            6 => if self.gd() == 0 { "0".into() } else { format!("{:+}", self.gd()) },
            8..=12 if !self.has_events() => "—".into(),
            8 | 9 => format!("{:.1}", self.value(i)),
            10 => format!("{:+.1}", self.xgd()),
            11 => self.ppda.map(|p| format!("{p:.1}")).unwrap_or_else(|| "—".into()),
            _ => format!("{:.0}", self.tilt * 100.0),
        }
    }
}

fn rkey(r: &TeamMatchRow) -> &str {
    if r.club.is_empty() { &r.team } else { &r.club }
}

/// The club key a team name has in a competition and season.
fn key_of(rows: &[TeamMatchRow], season: &str, league: &str, team: &str) -> Option<String> {
    rows.iter().find(|r| r.season == season && r.team == team && (league.is_empty() || r.league == league)).map(|r| rkey(r).to_string())
}

fn fold(rows: &[&TeamMatchRow], season: &str, league: &str, team: String, club: String, variant: usize) -> Option<TableRow> {
    if rows.is_empty() {
        return None;
    }
    let mut row = TableRow { team, club, league: league.to_string(), season: season.to_string(), ..Default::default() };
    let (mut n, mut sum, mut tilt) = (0u32, 0.0, 0.0);
    for r in rows {
        row.mp += 1;
        row.gf += r.gf;
        row.ga += r.ga;
        match r.gf.cmp(&r.ga) {
            std::cmp::Ordering::Greater => {
                row.w += 1;
                row.pts += 3;
            }
            std::cmp::Ordering::Equal => {
                row.d += 1;
                row.pts += 1;
            }
            std::cmp::Ordering::Less => row.l += 1,
        }
        if r.has_events() {
            row.ev += 1;
            row.xg += r.xg;
            row.xga += r.xga;
            tilt += r.tilt;
            if let Some(p) = r.ppda[variant.min(1)] {
                n += 1;
                sum += p;
            }
        }
        if let Some(b) = &r.box_score {
            if b.shots.is_some() {
                row.box_matches += 1;
                row.shots += b.shots.unwrap_or(0);
                row.shots_on_target += b.shots_on_target.unwrap_or(0);
                row.corners += b.corners.unwrap_or(0);
            }
        }
    }
    row.ppda = (n > 0).then(|| sum / n as f64);
    row.tilt = if row.ev > 0 { tilt / row.ev as f64 } else { 0.0 };
    Some(row)
}

/// The profile of one club in one season and competition (`league` empty: every competition it played).
pub fn profile(rows: &[TeamMatchRow], season: &str, league: &str, team: &str, variant: usize) -> Option<TableRow> {
    let key = key_of(rows, season, league, team)?;
    let mine: Vec<&TeamMatchRow> = rows.iter().filter(|r| r.season == season && (league.is_empty() || r.league == league) && rkey(r) == key).collect();
    let name = mine.iter().max_by(|a, b| a.date.cmp(&b.date)).map(|r| r.team.clone()).unwrap_or_else(|| team.to_string());
    fold(&mine, season, league, name, key, variant)
}

/// The league table of one competition in one season, in league order: points, goal difference, goals for, then name.
pub fn table(rows: &[TeamMatchRow], season: &str, league: &str, variant: usize) -> Vec<TableRow> {
    let mut by_club: std::collections::BTreeMap<&str, Vec<&TeamMatchRow>> = Default::default();
    for r in rows.iter().filter(|r| r.season == season && r.league == league) {
        by_club.entry(rkey(r)).or_default().push(r);
    }
    let mut out: Vec<TableRow> = by_club
        .into_iter()
        .filter_map(|(k, v)| {
            let name = v.iter().max_by(|a, b| a.date.cmp(&b.date)).map(|r| r.team.clone()).unwrap_or_default();
            fold(&v, season, league, name, k.to_string(), variant)
        })
        .collect();
    out.sort_by(|a, b| b.pts.cmp(&a.pts).then(b.gd().cmp(&a.gd())).then(b.gf.cmp(&a.gf)).then(a.team.cmp(&b.team)));
    out
}

/// Sorts by table column `col`; ties keep league order. `desc` false puts the lowest first (the best PPDA).
pub fn sort(rows: &mut [TableRow], col: usize, desc: bool) {
    rows.sort_by(|a, b| {
        let o = a.value(col).partial_cmp(&b.value(col)).unwrap_or(std::cmp::Ordering::Equal);
        if desc { o.reverse() } else { o }
    });
}

/// A club's matches in one season and competition, newest first.
pub fn match_log<'a>(rows: &'a [TeamMatchRow], season: &str, league: &str, team: &str) -> Vec<&'a TeamMatchRow> {
    let Some(key) = key_of(rows, season, league, team) else { return vec![] };
    let mut v: Vec<&TeamMatchRow> = rows.iter().filter(|r| r.season == season && (league.is_empty() || r.league == league) && rkey(r) == key).collect();
    v.sort_by(|a, b| b.date.cmp(&a.date).then(a.match_id.cmp(&b.match_id)));
    v
}

/// Every (competition slug, club name) with rows in a season, competitions in the given order then clubs alphabetical.
pub fn clubs(rows: &[TeamMatchRow], season: &str, order: &[&str]) -> Vec<(String, String)> {
    let mut by_key: std::collections::BTreeMap<(String, String), String> = Default::default();
    for r in rows.iter().filter(|r| r.season == season) {
        by_key.entry((r.league.clone(), rkey(r).to_string())).or_insert_with(|| r.team.clone());
    }
    let mut v: Vec<(String, String)> = by_key.into_iter().map(|((l, _), n)| (l, n)).collect();
    v.sort_by(|a, b| order.iter().position(|o| *o == a.0).cmp(&order.iter().position(|o| *o == b.0)).then(a.1.cmp(&b.1)));
    v.dedup();
    v
}

/// Share (0..100) of the other clubs a value beats; `higher_is_better` flips the direction.
pub fn percentile(value: f64, others: &[f64], higher_is_better: bool) -> f64 {
    if others.is_empty() {
        return 50.0;
    }
    let beaten = others.iter().filter(|o| if higher_is_better { value > **o } else { value < **o }).count() as f64;
    let ties = others.iter().filter(|o| (value - **o).abs() < 1e-12).count() as f64;
    100.0 * (beaten + 0.5 * ties) / others.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Capability;

    fn row(id: &str, team: &str, opp: &str, home: bool, gf: u32, ga: u32, xg: f64, xga: f64, ppda: [Option<f64>; 2], tilt: f64) -> TeamMatchRow {
        TeamMatchRow { match_id: id.into(), league: "premier-league".into(), date: format!("2026-09-{:02}", id.parse::<u32>().unwrap()), team: team.into(), opp: opp.into(), home, gf, ga, xg, xga, ppda, tilt, season: "2026-27".into(), ..Default::default() }
    }

    fn sample() -> Vec<TeamMatchRow> {
        vec![
            row("1", "Reds", "Blues", true, 2, 1, 1.8, 0.9, [Some(8.0), Some(6.0)], 0.6),
            row("1", "Blues", "Reds", false, 1, 2, 0.9, 1.8, [Some(12.0), Some(9.0)], 0.4),
            row("2", "Reds", "Greens", false, 0, 0, 0.7, 0.6, [Some(10.0), Some(7.0)], 0.5),
            row("2", "Greens", "Reds", true, 0, 0, 0.6, 0.7, [None, None], 0.5),
            row("3", "Blues", "Greens", true, 3, 0, 2.4, 0.3, [Some(9.0), Some(7.0)], 0.55),
            row("3", "Greens", "Blues", false, 0, 3, 0.3, 2.4, [Some(14.0), Some(10.0)], 0.45),
        ]
    }

    #[test]
    fn the_table_counts_results_and_orders_by_points_then_goal_difference() {
        let t = table(&sample(), "2026-27", "premier-league", 0);
        let names: Vec<&str> = t.iter().map(|r| r.team.as_str()).collect();
        assert_eq!(names, ["Reds", "Blues", "Greens"]);
        let reds = &t[0];
        assert_eq!((reds.mp, reds.w, reds.d, reds.l, reds.gf, reds.ga, reds.pts), (2, 1, 1, 0, 2, 1, 4));
        assert_eq!(reds.gd(), 1);
        assert!((reds.xgd() - (2.5 - 1.5)).abs() < 1e-9);
        let blues = &t[1];
        assert_eq!((blues.pts, blues.gd()), (3, 2));
    }

    #[test]
    fn ppda_is_the_mean_of_the_matches_that_have_one_and_follows_the_variant() {
        let std = profile(&sample(), "2026-27", "premier-league", "Reds", 0).unwrap();
        let hudl = profile(&sample(), "2026-27", "premier-league", "Reds", 1).unwrap();
        assert!((std.ppda.unwrap() - 9.0).abs() < 1e-9);
        assert!((hudl.ppda.unwrap() - 6.5).abs() < 1e-9);
        // Greens have one match without a value and one with
        let g = profile(&sample(), "2026-27", "premier-league", "Greens", 0).unwrap();
        assert!((g.ppda.unwrap() - 14.0).abs() < 1e-9);
        assert!((std.tilt - 0.55).abs() < 1e-9);
        assert_eq!(std.text(11), "9.0");
        assert_eq!(std.text(7), "4");
        assert_eq!(std.text(6), "+1");
        assert_eq!(std.text(12), "55");
    }

    #[test]
    fn sorting_by_a_column_and_the_match_log() {
        let mut t = table(&sample(), "2026-27", "premier-league", 0);
        sort(&mut t, 8, true);
        assert_eq!(t[0].team, "Blues", "most xG first (3.3)");
        sort(&mut t, 11, false);
        assert_eq!(t[0].team, "Reds", "lowest PPDA first: lower is more pressing");
        let all = sample();
        let log = match_log(&all, "2026-27", "premier-league", "Reds");
        assert_eq!(log.iter().map(|r| r.match_id.as_str()).collect::<Vec<_>>(), ["2", "1"], "newest first");
        assert!(profile(&sample(), "2026-27", "premier-league", "Nobody", 0).is_none());
        assert!(profile(&sample(), "2026-27", "la-liga", "Reds", 0).is_none());
        assert_eq!(profile(&sample(), "2026-27", "", "Reds", 0).unwrap().mp, 2);
    }

    #[test]
    fn clubs_follow_the_given_competition_order_and_percentiles_rank() {
        let mut rows = sample();
        rows.push(TeamMatchRow { league: "la-liga".into(), team: "Zebras".into(), club: String::new(), ..rows[0].clone() });
        let c = clubs(&rows, "2026-27", &["la-liga", "premier-league"]);
        assert_eq!(c[0], ("la-liga".to_string(), "Zebras".to_string()));
        assert_eq!(c.last().unwrap().1, "Reds");
        assert!(percentile(10.0, &[1.0, 2.0, 3.0], true) > 99.0);
        assert!(percentile(10.0, &[1.0, 2.0, 3.0], false) < 1.0);
        assert_eq!(percentile(1.0, &[], true), 50.0);
    }

    #[test]
    fn box_score_only_seasons_have_dashes_where_event_figures_would_be() {
        let mut rows = sample();
        for r in &mut rows {
            r.season = "2003-04".into();
            r.capability = Capability::BoxScoreOnly;
            r.xg = 0.0;
            r.xga = 0.0;
            r.ppda = [None, None];
            r.tilt = 0.0;
        }
        let t = table(&rows, "2003-04", "premier-league", 0);
        let reds = &t[0];
        assert!(!reds.has_events());
        assert_eq!((reds.pts, reds.gd(), reds.mp), (4, 1, 2), "results still count");
        for col in 8..=12 {
            assert_eq!(reds.text(col), "—", "column {}", COLUMNS[col]);
            assert_ne!(reds.text(col), "0.0");
        }
        assert_eq!(reds.text(7), "4");
        // sorting by an event column keeps the dashes last
        let mut t = t;
        sort(&mut t, 8, true);
        assert!(t.iter().all(|r| !r.has_events()));
        // a mixed season counts event figures over the event matches only
        let mut mixed = sample();
        mixed[0].capability = Capability::BoxScoreOnly;
        mixed[0].xg = 0.0;
        mixed[0].ppda = [None, None];
        let r = profile(&mixed, "2026-27", "premier-league", "Reds", 0).unwrap();
        assert_eq!((r.mp, r.ev), (2, 1));
        assert!((r.xg - 0.7).abs() < 1e-9 && (r.ppda.unwrap() - 10.0).abs() < 1e-9 && (r.tilt - 0.5).abs() < 1e-9);
        assert_eq!(r.text(8), "0.7");
        // seasons do not mix
        assert!(table(&sample(), "2003-04", "premier-league", 0).is_empty());
    }

    #[test]
    fn one_club_is_one_row_whatever_the_feed_called_it() {
        let mut rows = sample();
        for r in &mut rows {
            r.club = match r.team.as_str() {
                "Reds" => "k:reds".into(),
                "Blues" => "k:blues".into(),
                _ => "k:greens".into(),
            };
            r.opp_club = String::new();
        }
        // the same club under another spelling in an older row of the same season
        let mut alt = rows[0].clone();
        alt.team = "Reds FC".into();
        alt.match_id = "9".into();
        alt.date = "2026-09-20".into();
        rows.push(alt);
        let t = table(&rows, "2026-27", "premier-league", 0);
        assert_eq!(t.iter().filter(|r| r.club == "k:reds").count(), 1);
        let reds = t.iter().find(|r| r.club == "k:reds").unwrap();
        assert_eq!(reds.mp, 3);
        assert_eq!(reds.team, "Reds FC", "the newest spelling names the row");
    }
}
