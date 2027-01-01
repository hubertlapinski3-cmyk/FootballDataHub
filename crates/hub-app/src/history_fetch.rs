//! "Import history": the season files of football-data.co.uk from 2000-01 on, as box scores (only the sporting columns are read), merged
//! into the team rows. One request per file, on a worker thread, started by a button only.

use matchhub::catalog::CatalogStore;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct HistoryState {
    pub running: bool,
    pub done: usize,
    pub total: usize,
    pub label: String,
    pub summary: Option<String>,
    pub error: Option<String>,
    /// set when a job ended: the app reloads the team rows once and clears it
    pub finished: bool,
    pub cancel: bool,
}

pub type Shared = Arc<Mutex<HistoryState>>;

/// The season (start year) a date falls in: seasons start in July.
pub fn season_start_year(today: chrono::NaiveDate) -> i32 {
    use chrono::Datelike;
    if today.month() >= 7 { today.year() } else { today.year() - 1 }
}

pub fn spawn(store_dir: std::path::PathBuf, last_year: i32, state: &Shared, ctx: &egui::Context) {
    {
        let mut g = state.lock().unwrap();
        if g.running {
            return;
        }
        *g = HistoryState { running: true, label: "Starting".into(), ..Default::default() };
    }
    let (state, ctx) = (state.clone(), ctx.clone());
    std::thread::spawn(move || {
        let store = CatalogStore::new(&store_dir);
        let mut fetch = |url: &str| -> anyhow::Result<(u16, Vec<u8>)> {
            // be polite to a small site: one file a second
            std::thread::sleep(std::time::Duration::from_millis(1000));
            let (status, body) = matchhub::net::get(url, &[], 30)?;
            Ok((status as u16, body))
        };
        let st = state.clone();
        let c2 = ctx.clone();
        let mut progress = |done: usize, total: usize, what: &str| -> bool {
            let mut g = st.lock().unwrap();
            g.done = done;
            g.total = total;
            g.label = what.to_string();
            c2.request_repaint();
            !g.cancel
        };
        let rep = matchhub::sources::football_data::import_history(&store, last_year, &mut fetch, &mut progress);
        let mut g = state.lock().unwrap();
        g.running = false;
        g.finished = true;
        g.summary = Some(summarise(&rep));
        if !rep.failed.is_empty() {
            g.error = Some(format!("{} files failed, press again to retry: {}", rep.failed.len(), rep.failed.first().cloned().unwrap_or_default()));
        }
        ctx.request_repaint();
    });
}

/// One sentence for Settings.
pub fn summarise(r: &matchhub::sources::football_data::HistoryReport) -> String {
    let mut s = format!("{} season files read, {} matches", r.files, r.matches);
    if r.cancelled {
        s += " · stopped";
    }
    if r.rejected_before_floor > 0 {
        s += &format!(" · {} rows before 2000-01-01 rejected", r.rejected_before_floor);
    }
    if !r.unknown_clubs.is_empty() {
        s += &format!(" · {} clubs not in the entity map keep their own spelling", r.unknown_clubs.len());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seasons_start_in_july() {
        let d = |y, m, day| chrono::NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert_eq!(season_start_year(d(2026, 12, 1)), 2026);
        assert_eq!(season_start_year(d(2027, 3, 1)), 2026);
        assert_eq!(season_start_year(d(2026, 6, 30)), 2025);
    }
    #[test]
    fn the_summary_reports_the_floor() {
        let r = matchhub::sources::football_data::HistoryReport { files: 3, matches: 1140, rejected_before_floor: 2, ..Default::default() };
        let s = summarise(&r);
        assert!(s.contains("3 season files") && s.contains("1140 matches") && s.contains("2 rows before 2000-01-01 rejected"));
    }
}
