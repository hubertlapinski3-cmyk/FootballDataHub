//! The phone's walk over WhoScored, with a page made of saved answers instead of a browser.

use chrono::NaiveDate;
use matchhub::harvest::{self, Note, Page, Plan};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

const BLOB: &str = include_str!("fixtures/whoscored_match.json");

/// What an address answers.
#[derive(Clone)]
enum Answer {
    Fixtures(Vec<&'static str>),
    Match(String),
    Empty,
    /// a check that ends by itself after so many looks, or never
    Check(Option<u32>, Box<Answer>),
    Refused,
    NoNetwork,
}

#[derive(Default)]
struct Fake {
    site: BTreeMap<String, Answer>,
    desktop_site: BTreeMap<String, Answer>,
    feeds: BTreeMap<String, (u64, String)>,
    opened: Vec<String>,
    asked_feeds: Vec<String>,
    now: Option<Answer>,
    looks: u32,
    desktop: bool,
    shown: bool,
    person_passes: bool,
    was_shown: u32,
    feed: Value,
    waited: u64,
}

impl Page for Fake {
    fn open(&mut self, url: &str) -> anyhow::Result<()> {
        self.opened.push(url.to_string());
        self.looks = 0;
        let desk = self.desktop.then(|| self.desktop_site.get(url)).flatten();
        self.now = Some(desk.or(self.site.get(url)).cloned().unwrap_or(Answer::Empty));
        Ok(())
    }
    fn eval(&mut self, s: &str) -> anyhow::Result<Value> {
        if let Some(i) = s.find("/tournamentsfeed/") {
            let ym = s[i..].split("d=").nth(1).unwrap()[..6].to_string();
            assert!(s.contains("\"Model-Last-Mode\":\"tok\""), "the page's own token goes along: {s}");
            self.asked_feeds.push(ym.clone());
            let (st, b) = self.feeds.get(&ym).cloned().unwrap_or((200, "[]".into()));
            self.feed = json!({ "status": st, "body": b });
            return Ok(json!(1));
        }
        if s == "window.__hubFeed" {
            return Ok(self.feed.clone());
        }
        let mut a = self.now.clone().unwrap_or(Answer::Empty);
        if s.contains("readyState") {
            self.looks += 1;
            if let Answer::Check(n, then) = &a {
                if n.is_some_and(|n| self.looks > n) || (self.shown && self.person_passes) {
                    a = (**then).clone();
                    self.now = Some(a.clone());
                }
            }
            let mut p = json!({ "old": self.looks == 1, "state": "complete", "title": "x", "text": "", "match": false, "links": 0, "check": false, "refused": false });
            match &a {
                Answer::Fixtures(l) => p["links"] = json!(l.len()),
                Answer::Match(_) => p["match"] = json!(true),
                Answer::Check(..) => p["check"] = json!(true),
                Answer::Refused => p["refused"] = json!(true),
                _ => {}
            }
            return Ok(p);
        }
        Ok(match (&a, s) {
            (Answer::Fixtures(l), s) if s.contains("getAttribute('href')") => json!(l),
            (Answer::Match(t), s) if s.contains("return s[i].text") => json!(t),
            (_, s) if s.contains("dayChangeBtn") => json!(false),
            _ => json!(""),
        })
    }
    fn failure(&mut self) -> Option<String> {
        matches!(self.now, Some(Answer::NoNetwork)).then(|| "The page did not load: net::ERR_INTERNET_DISCONNECTED".into())
    }
    fn token(&mut self) -> Option<String> {
        Some("tok".into())
    }
    fn desktop(&mut self, on: bool) {
        self.desktop = on;
    }
    fn ask(&mut self, why: Option<&str>) {
        self.shown = why.is_some();
        self.was_shown += self.shown as u32;
    }
    fn dismissed(&mut self) -> bool {
        false
    }
    fn wait(&mut self, ms: u64) {
        self.waited += ms;
    }
}

fn day(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap()
}

fn plan(name: &str) -> Plan {
    let dir: PathBuf = std::env::temp_dir().join(format!("harvest_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Plan { site: "https://ws".into(), season: "2026-27".into(), leagues: matchhub::leagues::enabled().into_iter().filter(|l| l.slug == "bundesliga").collect(), dir, today: day(9, 20), since: None }
}

const FIXTURES: &str = "https://ws/regions/81/tournaments/3/seasons/11217/stages/25666/Fixtures";

fn page_text() -> String {
    format!("require.config.params[\"args\"] = {{ matchId: 1, matchCentreData: {BLOB}, other: 1 }};")
}

fn fake() -> Fake {
    let mut f = Fake { person_passes: true, ..Default::default() };
    f.site.insert(FIXTURES.into(), Answer::Fixtures(vec!["/Matches/2000003/Live/x", "/matches/2000009/show/y"]));
    f.feeds.insert("202608".into(), (200, "[[2000001,1,'Friday, Aug 28 2026','19:30',1,'A']]".into()));
    f.feeds.insert("202609".into(), (200, "[[2000003,1,'Saturday, Sep 19 2026','15:30',1,'A'],[2000002,1,'Saturday, Sep 12 2026','15:30',1,'A'],[2000009,1,'Saturday, Sep 26 2026','15:30',1,'A']]".into()));
    for id in ["2000001", "2000002", "2000003"] {
        f.site.insert(harvest::match_url("https://ws", id), Answer::Match(page_text()));
    }
    f
}

fn matches(f: &Fake) -> Vec<&str> {
    f.opened.iter().filter_map(|u| u.split("/Matches/").nth(1)).map(|x| x.trim_end_matches("/Live")).collect()
}

#[test]
fn a_season_is_fetched_newest_first_once_and_leaves_future_matches_alone() {
    let (mut f, p) = (fake(), plan("season"));
    let mut saved = vec![];
    let rep = harvest::run(&mut f, &p, &mut |n| {
        if let Note::Saved { path, .. } = n {
            saved.push(path.to_path_buf());
        }
        true
    })
    .unwrap();
    assert_eq!((rep.saved, rep.failed.len(), rep.stopped.clone()), (3, 0, None), "{rep:?}");
    assert_eq!(matches(&f), ["2000003", "2000002", "2000001"]);
    // what is written is what the ingest reads
    let m = matchhub::sources::whoscored::load(saved[0].to_str().unwrap(), &p.dir, None, None, &mut |_| {}).unwrap();
    assert_eq!((m.id.as_str(), m.competition.as_str()), ("ws-2000003", "Bundesliga"));
    // the second run asks only for the month that is still going and opens no match again
    let mut again = fake();
    let rep = harvest::run(&mut again, &Plan { today: day(9, 20), ..p }, &mut |_| true).unwrap();
    assert_eq!((rep.saved, rep.known), (0, 3));
    assert!(matches(&again).is_empty());
}

#[test]
fn a_check_that_passes_by_itself_is_waited_for() {
    let (mut f, p) = (fake(), plan("check"));
    let u = harvest::match_url("https://ws", "2000003");
    f.site.insert(u, Answer::Check(Some(8), Box::new(Answer::Match(page_text()))));
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert_eq!((rep.saved, f.was_shown), (3, 0));
}

#[test]
fn a_check_that_stays_is_shown_to_the_person() {
    let (mut f, p) = (fake(), plan("human"));
    f.site.insert(FIXTURES.into(), Answer::Check(None, Box::new(Answer::Fixtures(vec![]))));
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert_eq!((rep.saved, f.was_shown, f.shown), (3, 1, false), "shown once, then hidden again");
}

#[test]
fn a_check_nobody_answers_ends_the_run_with_words() {
    let (mut f, p) = (fake(), plan("nobody"));
    f.person_passes = false;
    f.site.insert(harvest::match_url("https://ws", "2000002"), Answer::Check(None, Box::new(Answer::Empty)));
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert_eq!(rep.saved, 1, "what came before stays");
    assert!(rep.stopped.is_some());
    assert_eq!(matches(&f), ["2000003", "2000002"], "no further page after a refusal");
}

#[test]
fn a_refusal_and_a_dead_line_end_the_run() {
    let (mut f, p) = (fake(), plan("refused"));
    f.site.insert(FIXTURES.into(), Answer::Refused);
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert!(rep.stopped.unwrap().contains("Cloudflare"));
    assert_eq!(f.opened.len(), 1);
    let (mut f, p) = (fake(), plan("offline"));
    for id in ["2000001", "2000002", "2000003"] {
        f.site.insert(harvest::match_url("https://ws", id), Answer::NoNetwork);
    }
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert!(rep.stopped.unwrap().contains("Three pages in a row"));
}

#[test]
fn a_refused_month_falls_back_to_the_page_and_is_not_asked_twice() {
    let (mut f, p) = (fake(), plan("feed"));
    f.feeds.insert("202607".into(), (403, "blocked".into()));
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert_eq!(f.asked_feeds, ["202607"]);
    // the two matches the page itself lists: one has data, the other was not played
    assert_eq!((rep.saved, rep.empty), (1, 1));
}

#[test]
fn the_desktop_site_is_tried_when_the_phone_site_has_no_data() {
    let (mut f, p) = (fake(), plan("desktop"));
    f.desktop_site = f.site.clone();
    f.site.retain(|k, _| k.contains("Fixtures"));
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert_eq!(rep.saved, 3);
    assert_eq!(matches(&f), ["2000003", "2000003", "2000002", "2000001"], "found out once, then kept");
}

#[test]
fn stop_is_heard_and_an_unfinished_match_is_not_kept() {
    let (mut f, p) = (fake(), plan("stop"));
    let mut n = 0;
    let rep = harvest::run(&mut f, &p, &mut |x| {
        n += matches!(x, Note::Saved { .. }) as u32;
        n < 1
    })
    .unwrap();
    assert!(rep.cancelled && rep.saved == 1 && rep.stopped.is_none());
    let (mut f, p) = (fake(), plan("live"));
    f.site.insert(harvest::match_url("https://ws", "2000003"), Answer::Match(page_text().replacen("matchCentreData: {", "matchCentreData: {\"elapsed\": \"67\",", 1)));
    let rep = harvest::run(&mut f, &p, &mut |_| true).unwrap();
    assert_eq!((rep.saved, rep.empty), (2, 1));
}
