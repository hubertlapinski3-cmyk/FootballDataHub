//! The Android version's own fetch, end to end without a browser: pages in, league data and an openable match out.

use chrono::NaiveDate;
use hub_app::{data, phone_ingest};
use matchhub::catalog::{CatalogStore, LeagueFilter};
use matchhub::harvest::Page;
use serde_json::{json, Value};

/// Answers every match page with the same saved match under its own number.
struct Site {
    url: String,
    looks: u32,
    feed: Value,
    opened: usize,
}

impl Page for Site {
    fn open(&mut self, url: &str) -> anyhow::Result<()> {
        self.url = url.into();
        self.looks = 0;
        self.opened += url.contains("/Matches/") as usize;
        Ok(())
    }
    fn eval(&mut self, s: &str) -> anyhow::Result<Value> {
        let game = self.url.contains("/Matches/");
        if s.contains("/tournamentsfeed/") {
            let sep = s.contains("d=202609");
            self.feed = json!({ "status": 200, "body": if sep { "[[2000001,1,'Saturday, Sep 12 2026','15:30'],[2000002,1,'Sunday, Sep 13 2026','15:30']]" } else { "[]" } });
            return Ok(json!(1));
        }
        if s == "window.__hubFeed" {
            return Ok(self.feed.clone());
        }
        if s.contains("readyState") {
            self.looks += 1;
            return Ok(json!({ "old": self.looks == 1, "state": "complete", "match": game, "links": if game { 0 } else { 2 } }));
        }
        if game && s.contains("return s[i].text") {
            return Ok(json!(format!("args = {{ matchCentreData: {} }}", include_str!("../../hub-core/tests/fixtures/whoscored_match.json"))));
        }
        Ok(json!(""))
    }
    fn failure(&mut self) -> Option<String> {
        None
    }
    fn token(&mut self) -> Option<String> {
        None
    }
    fn desktop(&mut self, _: bool) {}
    fn ask(&mut self, _: Option<&str>) {}
    fn dismissed(&mut self) -> bool {
        false
    }
    fn wait(&mut self, _: u64) {}
}

#[test]
fn matches_go_from_the_page_to_the_catalog_and_are_not_fetched_twice() {
    let root = std::env::temp_dir().join(format!("datahub_phone_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let day = NaiveDate::from_ymd_opt(2026, 9, 20).unwrap();
    let go = |site: &mut Site| {
        let task = data::SharedTask::default();
        let o = phone_ingest::run(&root, site, "https://ws", phone_ingest::chosen(&["bundesliga".into()]), None, day, &task, &|| {}).unwrap();
        assert!(o.complete, "{:?}", o.error);
        o.summary
    };
    let new = || Site { url: String::new(), looks: 0, feed: Value::Null, opened: 0 };
    let mut site = new();
    assert!(go(&mut site).starts_with("2 new matches"));
    let store = CatalogStore::new(&data::store_dir(&root, data::MODE_MAC));
    let cat = store.load_catalog().unwrap();
    let list = cat.matches(LeagueFilter::All, "");
    assert_eq!(list.len(), 2);
    // the hub opens a match from this file, without any network
    assert!(list.iter().all(|(_, m)| store.packet_file(m).is_some()));
    assert!(store.load_scout().is_some() && store.load_team_matches_all().is_some());
    let mut again = new();
    assert!(go(&mut again).starts_with("0 new matches · 2 already here"));
    assert_eq!(again.opened, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_empty_choice_is_every_league() {
    assert_eq!(phone_ingest::chosen(&[]).len(), 5);
    assert_eq!(phone_ingest::chosen(&["serie-a".into()])[0].name, "Serie A");
    assert_eq!(phone_ingest::span(5400.0), "about 1 h 30 min left");
}
