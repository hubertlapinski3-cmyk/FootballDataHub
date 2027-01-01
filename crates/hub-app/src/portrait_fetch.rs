//! Player portraits in the background: `matchhub::portraits::fetch_all` for the players of the scouting index,
//! Dortmund first. One request every two seconds (TheSportsDB allows thirty a minute), on a worker thread; the screens read the index it leaves behind.

use matchhub::catalog::ScoutIndex;
use matchhub::portraits::{self, Index, Wanted};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct PortraitState {
    pub running: bool,
    /// players looked at, of how many
    pub done: usize,
    pub total: usize,
    pub line: String,
    pub summary: Option<String>,
    /// set from the interface to end the run after the current player
    pub stop: bool,
    /// an index read since the last look: the app takes it
    pub fresh: Option<Index>,
}

pub type Shared = Arc<Mutex<PortraitState>>;

pub fn dir(root: &Path) -> PathBuf {
    root.join("portraits")
}

/// The players of the built matches first, then everybody in the scouting index: Dortmund, then by minutes, so the
/// faces seen most come first.
pub fn wanted(ix: Option<&ScoutIndex>, built: &[Arc<crate::library::Entry>]) -> Vec<Wanted> {
    let mut out: Vec<Wanted> = vec![];
    for e in built {
        for p in &e.s.players {
            let id = if e.s.source == "statsbomb" { p.id + portraits::STATSBOMB } else { p.id };
            let club = if p.side == 0 { &e.s.home } else { &e.s.away };
            if !out.iter().any(|w| w.id == id) {
                out.push(Wanted { id, name: p.name.clone(), club: club.clone(), country: None });
            }
        }
    }
    let mut seen: std::collections::HashSet<u64> = out.iter().map(|w| w.id).collect();
    out.extend(ix.map(season).unwrap_or_default().into_iter().filter(|w| seen.insert(w.id)));
    out
}

fn season(ix: &ScoutIndex) -> Vec<Wanted> {
    let mut v: Vec<_> = ix.players.iter().filter(|p| p.minutes > 0.0).collect();
    let bvb = |t: &str| matchhub::entities::key(t) == "borussia-dortmund";
    v.sort_by(|a, b| bvb(&b.team).cmp(&bvb(&a.team)).then(b.minutes.total_cmp(&a.minutes)));
    v.into_iter().map(|p| Wanted { id: p.id, name: p.name.clone(), club: p.team.clone(), country: matchhub::crests::country_of_slug(&p.league) }).collect()
}

/// Starts the job unless one is running.
pub fn spawn(root: &Path, wanted: Vec<Wanted>, state: &Shared, ctx: &egui::Context) {
    {
        let mut g = state.lock().unwrap();
        if g.running {
            return;
        }
        *g = PortraitState { running: true, total: wanted.len(), ..Default::default() };
    }
    let (state, ctx, dir) = (state.clone(), ctx.clone(), dir(root));
    std::thread::spawn(move || {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let mut read_at = 0;
        let r = portraits::fetch_all(&dir, &wanted, &today, Duration::from_millis(2100), &mut portraits::download, &mut |n, total, line| {
            // the index on disk grows club by club; the screens get it in steps
            let fresh = (n >= read_at + 20).then(|| Index::read(&dir));
            let mut g = state.lock().unwrap();
            if fresh.is_some() {
                read_at = n;
                g.fresh = fresh;
                ctx.request_repaint();
            }
            (g.done, g.total, g.line) = (n, total, line.to_string());
            !g.stop
        });
        let ix = Index::read(&dir);
        let have = ix.count();
        let mut g = state.lock().unwrap();
        g.running = false;
        g.summary = Some(match r {
            Ok(r) => summarise(&r, have),
            Err(e) => e,
        });
        g.fresh = Some(ix);
        ctx.request_repaint();
    });
}

/// A run as a sentence for Settings.
pub fn summarise(r: &portraits::Report, have: usize) -> String {
    let mut s = format!("{} new portraits, {have} on this device", r.fetched);
    for (n, what) in [(r.none, "without a picture anywhere"), (r.unsure, "left out because the match was not certain"), (r.failed, "failed, tried again tomorrow")] {
        if n > 0 {
            s += &format!(" · {n} {what}");
        }
    }
    if r.offline {
        s += " · Not every source could be reached, the rest is tried at the next start";
    }
    if let Some(why) = &r.refused {
        s += &format!(" · {why}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use matchhub::catalog::ScoutPlayerRow;

    #[test]
    fn dortmund_comes_first_and_the_summary_says_what_is_missing() {
        let p = |id, team: &str, minutes| ScoutPlayerRow { id, name: format!("P{id}"), team: team.into(), minutes, league: "bundesliga".into(), ..Default::default() };
        let ix = ScoutIndex { players: vec![p(1, "Arsenal", 900.0), p(2, "Borussia Dortmund", 90.0), p(3, "Mainz", 0.0), p(4, "Mainz", 950.0)], ..Default::default() };
        assert_eq!(wanted(Some(&ix), &[]).iter().map(|w| w.id).collect::<Vec<_>>(), [2, 4, 1]);
        let s = summarise(&portraits::Report { fetched: 3, unsure: 2, refused: Some("Stop.".into()), ..Default::default() }, 9);
        assert_eq!(s, "3 new portraits, 9 on this device · 2 left out because the match was not certain · Stop.");
    }
}
