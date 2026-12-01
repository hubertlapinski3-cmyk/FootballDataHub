//! League tables, team seasons and season profiles, aggregated from the stored team rows (`team_matches.json`).

use crate::catalog::TeamMatchRow;

/// Columns of the league table, in order.
pub const COLUMNS: [&str; 13] = ["MP", "W", "D", "L", "GF", "GA", "GD", "Pts", "xG", "xGA", "xGD", "PPDA", "Tilt%"];

/// One club's season in one competition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableRow {
    pub team: String,
    pub league: String,
    pub mp: u32,
    pub w: u32,
    pub d: u32,
    pub l: u32,
    pub gf: u32,
    pub ga: u32,
    pub pts: u32,
    pub xg: f64,
    pub xga: f64,
    /// mean of the match values that have one
    pub ppda: Option<f64>,
    /// mean share (0..1) of both teams' final-third passes
    pub tilt: f64,
}

impl TableRow {
    pub fn gd(&self) -> i32 {
        self.gf as i32 - self.ga as i32
    }
    pub fn xgd(&self) -> f64 {
        self.xg - self.xga
    }
    /// A figure per game.
    pub fn per_game(&self, v: f64) -> f64 {
        if self.mp == 0 { 0.0 } else { v / self.mp as f64 }
    }
    /// The value of table column `i` (see `COLUMNS`); PPDA with no value sorts last.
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
            8 => self.xg,
            9 => self.xga,
            10 => self.xgd(),
            11 => self.ppda.unwrap_or(f64::INFINITY),
            _ => self.tilt * 100.0,
        }
    }
    /// Text of table column `i`.
    pub fn text(&self, i: usize) -> String {
        match i {
            0..=5 | 7 => format!("{}", self.value(i) as i64),
            6 => format!("{:+}", self.gd()),
            8 | 9 => format!("{:.1}", self.value(i)),
            10 => format!("{:+.1}", self.xgd()),
            11 => self.ppda.map(|p| format!("{p:.1}")).unwrap_or_else(|| "–".into()),
            _ => format!("{:.0}", self.tilt * 100.0),
        }
    }
}

fn add(row: &mut TableRow, r: &TeamMatchRow, variant: usize, ppda_n: &mut u32, ppda_sum: &mut f64, tilt_sum: &mut f64) {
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
    row.xg += r.xg;
    row.xga += r.xga;
    if let Some(p) = r.ppda[variant.min(1)] {
        *ppda_n += 1;
        *ppda_sum += p;
    }
    *tilt_sum += r.tilt;
}

/// The profile of one club in one competition (`league` empty: every competition it played).
pub fn profile(rows: &[TeamMatchRow], league: &str, team: &str, variant: usize) -> Option<TableRow> {
    let mut row = TableRow { team: team.to_string(), league: league.to_string(), ..Default::default() };
    let (mut n, mut sum, mut tilt) = (0u32, 0.0, 0.0);
    for r in rows.iter().filter(|r| r.team == team && (league.is_empty() || r.league == league)) {
        add(&mut row, r, variant, &mut n, &mut sum, &mut tilt);
    }
    if row.mp == 0 {
        return None;
    }
    row.ppda = (n > 0).then(|| sum / n as f64);
    row.tilt = tilt / row.mp as f64;
    Some(row)
}

/// The league table of one competition, in league order: points, goal difference, goals for, then name.
pub fn table(rows: &[TeamMatchRow], league: &str, variant: usize) -> Vec<TableRow> {
    let mut teams: Vec<&str> = rows.iter().filter(|r| r.league == league).map(|r| r.team.as_str()).collect();
    teams.sort();
    teams.dedup();
    let mut out: Vec<TableRow> = teams.into_iter().filter_map(|t| profile(rows, league, t, variant)).collect();
    out.sort_by(|a, b| b.pts.cmp(&a.pts).then(b.gd().cmp(&a.gd())).then(b.gf.cmp(&a.gf)).then(a.team.cmp(&b.team)));
    out
}

/// Sorts by table column `col`; ties keep league order. PPDA sorts the other way round (lower is better) when `desc` is false.
pub fn sort(rows: &mut [TableRow], col: usize, desc: bool) {
    rows.sort_by(|a, b| {
        let o = a.value(col).partial_cmp(&b.value(col)).unwrap_or(std::cmp::Ordering::Equal);
        if desc { o.reverse() } else { o }
    });
}

/// A club's matches in one competition, newest first.
pub fn match_log<'a>(rows: &'a [TeamMatchRow], league: &str, team: &str) -> Vec<&'a TeamMatchRow> {
    let mut v: Vec<&TeamMatchRow> = rows.iter().filter(|r| r.team == team && (league.is_empty() || r.league == league)).collect();
    v.sort_by(|a, b| b.date.cmp(&a.date).then(a.match_id.cmp(&b.match_id)));
    v
}

/// Every (competition slug, club) that has rows, competitions in the given order then clubs alphabetical.
pub fn clubs(rows: &[TeamMatchRow], order: &[&str]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = rows.iter().map(|r| (r.league.clone(), r.team.clone())).collect();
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

    fn row(id: &str, team: &str, opp: &str, home: bool, gf: u32, ga: u32, xg: f64, xga: f64, ppda: [Option<f64>; 2], tilt: f64) -> TeamMatchRow {
        TeamMatchRow { match_id: id.into(), league: "premier-league".into(), date: format!("2026-09-{:02}", id.parse::<u32>().unwrap()), team: team.into(), opp: opp.into(), home, gf, ga, xg, xga, ppda, tilt }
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
        let t = table(&sample(), "premier-league", 0);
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
        let std = profile(&sample(), "premier-league", "Reds", 0).unwrap();
        let hudl = profile(&sample(), "premier-league", "Reds", 1).unwrap();
        assert!((std.ppda.unwrap() - 9.0).abs() < 1e-9);
        assert!((hudl.ppda.unwrap() - 6.5).abs() < 1e-9);
        // Greens have one match without a value and one with
        let g = profile(&sample(), "premier-league", "Greens", 0).unwrap();
        assert!((g.ppda.unwrap() - 14.0).abs() < 1e-9);
        assert!((std.tilt - 0.55).abs() < 1e-9);
        assert_eq!(std.text(11), "9.0");
        assert_eq!(std.text(7), "4");
        assert_eq!(std.text(6), "+1");
        assert_eq!(std.text(12), "55");
    }

    #[test]
    fn sorting_by_a_column_and_the_match_log() {
        let mut t = table(&sample(), "premier-league", 0);
        sort(&mut t, 8, true);
        assert_eq!(t[0].team, "Blues", "most xG first (3.3)");
        sort(&mut t, 11, false);
        assert_eq!(t[0].team, "Reds", "lowest PPDA first: lower is more pressing");
        let all = sample();
        let log = match_log(&all, "premier-league", "Reds");
        assert_eq!(log.iter().map(|r| r.match_id.as_str()).collect::<Vec<_>>(), ["2", "1"], "newest first");
        assert!(profile(&sample(), "premier-league", "Nobody", 0).is_none());
        assert!(profile(&sample(), "la-liga", "Reds", 0).is_none());
        assert_eq!(profile(&sample(), "", "Reds", 0).unwrap().mp, 2);
    }

    #[test]
    fn clubs_follow_the_given_competition_order_and_percentiles_rank() {
        let mut rows = sample();
        rows.push(TeamMatchRow { league: "la-liga".into(), team: "Zebras".into(), ..rows[0].clone() });
        let c = clubs(&rows, &["la-liga", "premier-league"]);
        assert_eq!(c[0], ("la-liga".to_string(), "Zebras".to_string()));
        assert_eq!(c.last().unwrap().1, "Reds");
        assert!(percentile(10.0, &[1.0, 2.0, 3.0], true) > 99.0);
        assert!(percentile(10.0, &[1.0, 2.0, 3.0], false) < 1.0);
        assert_eq!(percentile(1.0, &[], true), 50.0);
    }
}
