//! Fetching a season with one browser page: finds the fixtures of the leagues, opens each finished match and
//! keeps its `matchCentreData` as a raw file (`raw/<league>/<id>.json.gz`, what `ingest` reads).
//!
//! The same walk as `scripts/ingest_leagues.py`, for a device that brings its own browser engine and no Python:
//! the Android app drives a `WebView` through [`Page`]. Everything that decides anything is here, free of the
//! platform, so it is tested with a page made of saved answers (`tests/harvest.rs`).
//!
//! Polite by construction: one page at a time with a pause between two, months that are over are read once, and
//! a refusal ends the run. A site that wants to see a human gets one: the page is shown to the person.

use crate::catalog::League;
use crate::ingest::write_whole;
use crate::leagues::LeagueConfig;
use crate::scrape::ScrapeError;
use anyhow::{anyhow, bail, Result};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const SITE: &str = "https://www.whoscored.com";

/// One page of a real browser engine.
pub trait Page {
    /// Starts loading an address; does not wait for it.
    fn open(&mut self, url: &str) -> Result<()>;
    /// The value of a script expression in the page, as JSON.
    fn eval(&mut self, script: &str) -> Result<Value>;
    /// Why the last page did not load at all (no connection).
    fn failure(&mut self) -> Option<String>;
    /// The `model-last-mode` header the page's own requests carry (observed, never invented).
    fn token(&mut self) -> Option<String>;
    /// The desktop version of the site instead of the phone's.
    fn desktop(&mut self, on: bool);
    /// Shows the page to the person with a line of text, or hides it again.
    fn ask(&mut self, why: Option<&str>);
    /// The person closed the page that was shown to them.
    fn dismissed(&mut self) -> bool;
    /// Lets time pass.
    fn wait(&mut self, ms: u64);
}

/// What `run` tells its caller; the answer `false` stops the run.
pub enum Note<'a> {
    /// what is going on, in words
    Say(&'a str),
    /// a match is about to be opened: how many are behind and how many there are
    Match { done: usize, total: usize, fixture: &'a Fixture },
    /// a raw file was written
    Saved { league: League, path: &'a Path },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fixture {
    pub league: League,
    pub id: String,
    /// day of the match when the month feed gave one
    pub date: Option<NaiveDate>,
}

pub struct Plan {
    /// `SITE`, or a stand-in for tests
    pub site: String,
    pub season: String,
    pub leagues: Vec<LeagueConfig>,
    /// the ingest folder: `raw/`, `feeds/` and `misses.json` live here
    pub dir: PathBuf,
    pub today: NaiveDate,
    /// only matches from this day on
    pub since: Option<NaiveDate>,
}

#[derive(Debug, Default)]
pub struct Report {
    pub saved: usize,
    /// opened, but not finished or without match data
    pub empty: usize,
    /// matches already on the device
    pub known: usize,
    pub failed: Vec<(String, String)>,
    /// leagues whose fixtures could not be read: their matches are missing from this run
    pub leagues_failed: Vec<String>,
    pub cancelled: bool,
    /// why the run ended before its last match
    pub stopped: Option<String>,
}

/// Pause between two pages, milliseconds.
const PAUSE: u64 = 2000;
const POLL: u64 = 400;
/// A page that shows a check this long is shown to the person.
const PATIENCE: u64 = 12_000;
const HUMAN_TIME: u64 = 180_000;
const PAGE_TIME: u64 = 60_000;
/// A finished page without what was asked for gets this long to add it.
const SETTLE: u64 = 5_000;
/// A match that came back empty this often is left alone for `REST_DAYS`.
const MISSES: u32 = 3;
const REST_DAYS: i64 = 7;
/// This many played matches without data one after the other: the site has a problem, not the matches.
const EMPTY_ROW: usize = 6;

const MARK_OLD: &str = "(function(){window.__hubOld=1;return 1;})()";
const PROBE: &str = r#"(function(){
var d=document,s=d.scripts,m=false,i;
for(i=0;i<s.length;i++){if(s[i].text.indexOf('matchCentreData')>=0){m=true;break;}}
return {old:!!window.__hubOld,state:d.readyState,title:d.title||'',text:d.body?(d.body.innerText||'').slice(0,600):'',
match:m,links:d.querySelectorAll('a[href*="atches/"]').length,
check:!!window._cf_chl_opt||!!d.querySelector('#challenge-form,#challenge-running,#challenge-stage'),
refused:!!d.querySelector('#cf-error-details,.cf-error-details')};})()"#;
const MATCH_TEXT: &str = r#"(function(){var s=document.scripts,i;
for(i=0;i<s.length;i++){if(s[i].text.indexOf('matchCentreData')>=0){return s[i].text;}}return '';})()"#;
const LINKS: &str = r#"(function(){var a=document.querySelectorAll('a[href*="atches/"]'),o=[],i;
for(i=0;i<a.length;i++){o.push(a[i].getAttribute('href'));}return o;})()"#;
const TOKEN: &str = r#"(function(){var s=document.scripts,i,m;
for(i=0;i<s.length;i++){m=/model-last-mode['"]?\s*[:,]\s*['"]([^'"]+)['"]/i.exec(s[i].text);if(m){return m[1];}}return '';})()"#;
const MONTH: &str = "(function(){var e=document.querySelector('#toggleCalendar span');return e?e.textContent.trim():'';})()";
const MONTH_BACK: &str = "(function(){var b=document.querySelector('#dayChangeBtn-prev');if(!b){return false;}b.click();return true;})()";
const STOP: &str = "(function(){window.stop();return 1;})()";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Probe {
    old: bool,
    state: String,
    title: String,
    text: String,
    #[serde(rename = "match")]
    has_match: bool,
    links: usize,
    check: bool,
    refused: bool,
}

#[derive(Debug, PartialEq)]
enum Wall {
    /// a check that a browser, or the person, can pass
    Check,
    /// a plain no
    Refused(&'static str),
    /// too many requests: the run ends
    Limited,
    /// the site itself is in trouble: says nothing about the match
    Down,
}

fn wall(p: &Probe) -> Option<Wall> {
    if p.has_match {
        return None;
    }
    let (title, text) = (p.title.to_lowercase(), p.text.to_lowercase());
    let has = |k: &str| title.contains(k) || text.contains(k);
    if p.refused || has("you have been blocked") {
        return Some(Wall::Refused("Cloudflare"));
    }
    if has("access denied") || has("request unsuccessful") || has("incapsula incident") {
        return Some(Wall::Refused("a bot filter"));
    }
    // short pages only: a page with matches on it may well carry such words in an article
    if p.links == 0 && p.text.len() < 500 {
        if has("too many requests") || has("rate limit") || has("error 1015") || title.starts_with("429") {
            return Some(Wall::Limited);
        }
        if title.starts_with("403") || title.starts_with("forbidden") || text.starts_with("forbidden") {
            return Some(Wall::Refused("the site"));
        }
        if ["bad gateway", "service unavailable", "gateway time-out", "gateway timeout", "internal server error", "server is down", "temporarily unavailable", "server error"].iter().any(|k| has(k)) {
            return Some(Wall::Down);
        }
    }
    if p.check || has("just a moment") || has("verify you are human") || has("verifying you are human") {
        return Some(Wall::Check);
    }
    None
}

fn blocked(vendor: &str) -> anyhow::Error {
    ScrapeError::Blocked { host: "www.whoscored.com".into(), vendor: vendor.into(), status: None }.into()
}

/// An error after which no further page should be opened.
fn final_error(e: &anyhow::Error) -> bool {
    matches!(e.downcast_ref::<ScrapeError>(), Some(ScrapeError::Blocked { .. } | ScrapeError::RateLimited { .. } | ScrapeError::Cancelled))
}

#[derive(Clone, Copy, PartialEq)]
enum Want {
    Match,
    Links,
}

/// Opens an address and waits until what is wanted is there. `Ok(false)`: the page is complete and does not
/// have it. `go_on` is asked all the time and ends the wait when it says no.
fn visit(page: &mut dyn Page, url: &str, want: Want, go_on: &mut dyn FnMut(&str) -> bool) -> Result<bool> {
    let _ = page.eval(MARK_OLD);
    page.open(url)?;
    let (mut t, mut checking, mut complete, mut shown) = (0u64, 0u64, 0u64, false);
    let end = loop {
        page.wait(POLL);
        t += POLL;
        if !go_on(if shown { "WhoScored wants to see a human: tick the box on the page" } else if checking > 0 { "Passing WhoScored's browser check" } else { "" }) {
            break Err(ScrapeError::Cancelled.into());
        }
        if let Some(why) = page.failure() {
            break Err(anyhow!("{why}"));
        }
        if shown && page.dismissed() {
            break Err(blocked("a check nobody answered"));
        }
        if t > if shown { HUMAN_TIME } else { PAGE_TIME } {
            break if checking > 0 { Err(blocked("a check that did not end")) } else { Err(anyhow!("the page took too long to load")) };
        }
        // no answer in time: the page is busy, ask again
        let Ok(v) = page.eval(PROBE) else { continue };
        let Ok(p) = serde_json::from_value::<Probe>(v) else { continue };
        if p.old {
            continue;
        }
        match wall(&p) {
            Some(Wall::Refused(who)) => break Err(blocked(who)),
            Some(Wall::Limited) => break Err(ScrapeError::RateLimited { host: "www.whoscored.com".into(), retry_after: None }.into()),
            Some(Wall::Down) if p.state == "complete" => break Err(anyhow!("WhoScored has a fault of its own at the moment")),
            Some(Wall::Down) => continue,
            Some(Wall::Check) => {
                checking += POLL;
                if checking >= PATIENCE && !shown {
                    shown = true;
                    page.ask(Some("WhoScored wants to see a human before it opens. Tick the box; this window then closes by itself."));
                }
                continue;
            }
            None => checking = 0,
        }
        // a script that is still arriving is only half a match
        let ready = p.state != "loading" && !p.state.is_empty();
        if ready && if want == Want::Match { p.has_match } else { p.links > 0 } {
            break Ok(true);
        }
        if p.state == "complete" {
            complete += POLL;
            if complete >= SETTLE {
                break Ok(false);
            }
        }
    };
    if shown {
        page.ask(None);
    }
    end
}

/// The address of a match page.
pub fn match_url(site: &str, id: &str) -> String {
    format!("{site}/Matches/{id}/Live")
}

/// `matchCentreData` of one match page as JSON text; `None` when the page has none. The browser engine as a
/// fallback for a single link (`sources::whoscored::load`) and every match of `run` go through here.
pub fn match_data(page: &mut dyn Page, url: &str, go_on: &mut dyn FnMut(&str) -> bool) -> Result<Option<String>> {
    if !visit(page, url, Want::Match, go_on)? {
        return Ok(None);
    }
    let text = page.eval(MATCH_TEXT)?;
    let _ = page.eval(STOP); // the rest of the page is advertising
    Ok(crate::scrape::match_centre_blob(text.as_str().unwrap_or("")).ok())
}

/// `match_data`, trying the desktop version of the site once when the phone's has nothing.
pub fn match_data_any(page: &mut dyn Page, url: &str, desktop: &mut bool, go_on: &mut dyn FnMut(&str) -> bool) -> Result<Option<String>> {
    if let Some(d) = match_data(page, url, go_on)? {
        return Ok(Some(d));
    }
    if *desktop {
        return Ok(None);
    }
    page.desktop(true);
    let d = match_data(page, url, go_on)?;
    if d.is_some() {
        *desktop = true;
    } else {
        page.desktop(false);
    }
    Ok(d)
}

// ---------------------------------------------------------------- fixtures

/// Match ids of a list of links.
pub fn ids_of_links<'a>(links: impl Iterator<Item = &'a str>) -> Vec<String> {
    let re = regex::Regex::new(r"(?i)/matches/(\d{6,9})(?:/|$)").unwrap();
    let mut out: Vec<String> = vec![];
    for l in links {
        if let Some(c) = re.captures(l) {
            if !out.iter().any(|x| x == &c[1]) {
                out.push(c[1].to_string());
            }
        }
    }
    out
}

/// Matches of a month feed: the first number of each row and, when the row has it, the day
/// (`[1985677,1,'Friday, Aug 7 2026','19:45',...`). The feed is a script literal, not JSON.
pub fn feed_rows(text: &str) -> Vec<(String, Option<NaiveDate>)> {
    let row = regex::Regex::new(r#"\[\s*(\d{6,9})\s*,(?:\s*-?\d+\s*,\s*['"][A-Za-z]+,\s*([A-Za-z]{3,9} \d{1,2} \d{4})['"])?"#).unwrap();
    let mut out: Vec<(String, Option<NaiveDate>)> = vec![];
    for c in row.captures_iter(text) {
        if !out.iter().any(|x| x.0 == c[1]) {
            out.push((c[1].to_string(), c.get(2).and_then(|d| NaiveDate::parse_from_str(d.as_str(), "%b %d %Y").ok())));
        }
    }
    out
}

/// July of the season's first year up to this month, as the feed wants them (`202607`).
pub fn months(season: &str, from: Option<NaiveDate>, today: NaiveDate) -> Vec<String> {
    let year: i32 = season.get(..4).and_then(|y| y.parse().ok()).unwrap_or(today.year());
    let (mut y, mut m) = (year, 7);
    if let Some(d) = from.filter(|d| (d.year(), d.month()) > (y, m)) {
        (y, m) = (d.year(), d.month());
    }
    let mut out = vec![];
    while (y, m) <= (today.year(), today.month()) {
        out.push(format!("{y}{m:02}"));
        (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    }
    out
}

/// The month was over, with a day to spare, when its feed was saved: it will not change any more.
fn settled(ym: &str, saved: NaiveDate) -> bool {
    let (Ok(y), Ok(m)) = (ym[..4].parse::<i32>(), ym[4..].parse::<u32>()) else { return false };
    let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y, m + 1, 1) };
    next.is_some_and(|n| saved > n + chrono::Duration::days(1))
}

fn fixtures_url(site: &str, l: &LeagueConfig, stage: &str) -> String {
    format!("{site}/regions/{}/tournaments/{}/seasons/{}/stages/{stage}/Fixtures", l.region_id, l.tournament_id, l.season_id)
}

/// The site's own month call, made by its own page: same origin, its own headers.
fn feed(page: &mut dyn Page, stage: &str, ym: &str, token: &str, go_on: &mut dyn FnMut(&str) -> bool) -> Result<String> {
    let url = serde_json::to_string(&format!("/tournamentsfeed/{stage}/Fixtures/?d={ym}&isAggregate=false"))?;
    let mut headers = serde_json::json!({ "X-Requested-With": "XMLHttpRequest", "Accept": "text/plain" });
    if !token.is_empty() {
        headers["Model-Last-Mode"] = Value::from(token);
    }
    page.eval(&format!(
        "(function(){{window.__hubFeed=null;fetch({url},{{headers:{headers},credentials:'same-origin'}}).then(function(r){{return r.text().then(function(t){{window.__hubFeed={{status:r.status,body:t}};}});}}).catch(function(e){{window.__hubFeed={{status:0,body:String(e)}};}});return 1;}})()"
    ))?;
    for _ in 0..(30_000 / POLL) {
        page.wait(POLL);
        if !go_on("") {
            return Err(ScrapeError::Cancelled.into());
        }
        let Ok(v) = page.eval("window.__hubFeed") else { continue };
        if v.is_null() {
            continue;
        }
        let (status, body) = (v["status"].as_u64().unwrap_or(0), v["body"].as_str().unwrap_or(""));
        let low = body.to_lowercase();
        if status == 429 {
            return Err(ScrapeError::RateLimited { host: "www.whoscored.com".into(), retry_after: None }.into());
        }
        if status != 200 {
            bail!("HTTP {status}");
        }
        if low.contains("<html") || low.contains("cloudflare") {
            bail!("a page instead of the fixtures");
        }
        return Ok(body.to_string());
    }
    bail!("no answer")
}

/// Ids the fixtures page itself lists, without the matches it only offers a preview of: those are to come.
fn page_ids(page: &mut dyn Page) -> Vec<String> {
    let v = page.eval(LINKS).unwrap_or(Value::Null);
    let links: Vec<&str> = v.as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
    let (soon, played): (Vec<&str>, Vec<&str>) = links.into_iter().partition(|l| l.to_lowercase().contains("/preview"));
    let soon = ids_of_links(soon.into_iter());
    ids_of_links(played.into_iter()).into_iter().filter(|id| !soon.contains(id)).collect()
}

/// "Dec 2026" or "December 2026", the calendar's own label, as its first day.
fn label_month(label: &str) -> Option<NaiveDate> {
    let mut w = label.split_whitespace();
    let (m, y) = (w.next()?, w.next()?);
    NaiveDate::parse_from_str(&format!("{} 1 {y}", m.get(..3)?), "%b %d %Y").ok()
}

/// Every match of a league the site lists for the months asked for, up to today.
fn discover(page: &mut dyn Page, plan: &Plan, l: &LeagueConfig, go_on: &mut dyn FnMut(&str) -> bool) -> Result<Vec<Fixture>> {
    let Some(league) = League::from_slug(&l.slug) else { return Ok(vec![]) };
    let feeds = plan.dir.join("feeds");
    std::fs::create_dir_all(&feeds)?;
    let mut found: BTreeMap<String, Option<NaiveDate>> = BTreeMap::new();
    for stage in l.stage_ids() {
        visit(page, &fixtures_url(&plan.site, l, &stage), Want::Links, go_on)?;
        for id in page_ids(page) {
            found.entry(id).or_default();
        }
        let mut refused = vec![];
        for ym in months(&plan.season, plan.since, plan.today) {
            let file = feeds.join(format!("{stage}_{ym}.txt"));
            let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok().map(|t| chrono::DateTime::<chrono::Local>::from(t).date_naive());
            let kept = saved.filter(|d| settled(&ym, *d)).and_then(|_| std::fs::read_to_string(&file).ok());
            let text = match kept {
                Some(t) => t,
                // the first refusal is enough; months already on the device still give their days
                None if !refused.is_empty() => continue,
                None => {
                    if !go_on(&format!("{}: fixtures of {}/{}", l.name, &ym[4..], &ym[..4])) {
                        return Err(ScrapeError::Cancelled.into());
                    }
                    // this page's own first: the observed one may still be that of the league before
                    let token = page.eval(TOKEN).ok().and_then(|v| v.as_str().map(String::from)).filter(|t| !t.is_empty()).or_else(|| page.token()).unwrap_or_default();
                    match feed(page, &stage, &ym, &token, go_on) {
                        Ok(t) => {
                            page.wait(PAUSE);
                            if !feed_rows(&t).is_empty() {
                                write_whole(&file, t.as_bytes())?;
                            }
                            t
                        }
                        Err(e) if final_error(&e) => return Err(e),
                        Err(_) => {
                            // a refused call is not repeated: the page's own calendar has the same fixtures
                            refused.push(ym);
                            continue;
                        }
                    }
                }
            };
            for (id, day) in feed_rows(&text) {
                let e = found.entry(id).or_default();
                *e = day.or(*e);
            }
        }
        if !refused.is_empty() {
            // the calendar of the fixtures page, month by month backwards
            let (mut last, mut turns) = (String::new(), 0);
            while turns < 14 {
                turns += 1;
                let label = page.eval(MONTH).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                if !go_on(&format!("{}: fixtures of {label}", l.name)) {
                    return Err(ScrapeError::Cancelled.into());
                }
                let ids = page_ids(page);
                for id in ids {
                    found.entry(id).or_default();
                }
                // the months before the one asked for stay closed
                if plan.since.zip(label_month(&label)).is_some_and(|(s, m)| (m.year(), m.month()) <= (s.year(), s.month())) {
                    break;
                }
                if (!label.is_empty() && label == last) || page.eval(MONTH_BACK).ok().and_then(|v| v.as_bool()) != Some(true) {
                    break;
                }
                last = label;
                page.wait(PAUSE);
            }
        }
    }
    Ok(found.into_iter().map(|(id, date)| Fixture { league, id, date }).collect())
}

/// How often a match came back empty, and when it did last. Older versions kept the bare number.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, Deserialize)]
#[serde(from = "MissForm")]
pub struct Miss {
    pub n: u32,
    pub last: Option<NaiveDate>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MissForm {
    Count(u32),
    Full { n: u32, last: Option<NaiveDate> },
}

impl From<MissForm> for Miss {
    fn from(f: MissForm) -> Miss {
        match f {
            MissForm::Count(n) => Miss { n, last: None },
            MissForm::Full { n, last } => Miss { n, last },
        }
    }
}

/// What is worth opening, newest first: played (or of an unknown day), wanted, not here yet and not known to be empty.
pub fn worth_opening(mut all: Vec<Fixture>, today: NaiveDate, since: Option<NaiveDate>, have: &dyn Fn(&Fixture) -> bool, misses: &BTreeMap<String, Miss>) -> Vec<Fixture> {
    all.retain(|f| {
        let day = f.date.is_none_or(|d| d <= today && since.is_none_or(|s| d >= s));
        // a match of the last days may still get its data, an older one is looked at again once a week:
        // it may have been postponed, or the site was in trouble the days it was opened
        let rests = |m: &Miss| m.n >= MISSES && m.last.is_some_and(|l| (today - l).num_days() < REST_DAYS);
        let given_up = misses.get(&f.id).is_some_and(rests) && f.date.is_none_or(|d| (today - d).num_days() > 3);
        day && !given_up && !have(f)
    });
    all.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));
    all
}

fn finished(v: &Value) -> bool {
    let el = v["elapsed"].as_str().unwrap_or("").to_uppercase();
    el.is_empty() || ["FT", "AET", "PEN", "AP"].iter().any(|f| el.starts_with(f))
}

pub fn raw_file(dir: &Path, league: League, id: &str) -> PathBuf {
    dir.join("raw").join(league.slug()).join(format!("{id}.json.gz"))
}

/// Finds the matches of the plan and fetches those that are not on the device, newest first. What is saved
/// stays saved whatever ends the run, and the next run goes on from there.
pub fn run(page: &mut dyn Page, plan: &Plan, on: &mut dyn FnMut(Note) -> bool) -> Result<Report> {
    let mut rep = Report::default();
    let mut all = vec![];
    let mut desktop = false;
    for l in &plan.leagues {
        if !on(Note::Say(&format!("{}: opening the fixtures", l.name))) {
            rep.cancelled = true;
            return Ok(rep);
        }
        let mut say = |s: &str| on(Note::Say(if s.is_empty() { &l.name } else { s }));
        let mut got = discover(page, plan, l, &mut say);
        if !desktop && matches!(&got, Ok(v) if v.is_empty()) {
            desktop = true;
            page.desktop(true);
            got = discover(page, plan, l, &mut say);
        }
        match got {
            // zero matches is never a quiet day: the page lists played and scheduled alike
            Ok(v) if v.is_empty() => {
                rep.leagues_failed.push(l.name.clone());
                rep.failed.push((l.name.clone(), "the fixtures page came back empty".into()))
            }
            Ok(v) => all.extend(v),
            Err(e) if final_error(&e) => {
                rep.cancelled = matches!(e.downcast_ref::<ScrapeError>(), Some(ScrapeError::Cancelled));
                rep.stopped = (!rep.cancelled).then(|| format!("{e:#}"));
                return Ok(rep);
            }
            Err(e) => {
                rep.leagues_failed.push(l.name.clone());
                rep.failed.push((l.name.clone(), format!("{e:#}")))
            }
        }
        page.wait(PAUSE);
    }
    if all.is_empty() {
        rep.stopped = Some(rep.failed.first().map(|(n, why)| format!("{n}: {why}")).unwrap_or_else(|| "No league is chosen".into()));
        return Ok(rep);
    }
    let misses_file = plan.dir.join("misses.json");
    let mut misses: BTreeMap<String, Miss> = std::fs::read(&misses_file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let have = |f: &Fixture| raw_file(&plan.dir, f.league, &f.id).exists();
    rep.known = all.iter().filter(|f| have(f)).count();
    let todo = worth_opening(all, plan.today, plan.since, &have, &misses);
    let mut in_a_row = 0;
    // played matches that came back empty one after the other, with what was known about them before
    let mut empties: Vec<(String, Option<Miss>)> = vec![];
    for (done, f) in todo.iter().enumerate() {
        if !on(Note::Match { done, total: todo.len(), fixture: f }) {
            rep.cancelled = true;
            break;
        }
        let l = plan.leagues.iter().find(|l| l.slug == f.league.slug());
        let got = match_data_any(page, &match_url(&plan.site, &f.id), &mut desktop, &mut |s| on(if s.is_empty() { Note::Match { done, total: todo.len(), fixture: f } } else { Note::Say(s) }));
        let since = Instant::now();
        match got {
            Ok(text) => {
                in_a_row = 0;
                let v = text.and_then(|t| serde_json::from_str::<Value>(&t).ok());
                match v.filter(|v| finished(v) && v["events"].as_array().is_some_and(|e| !e.is_empty())) {
                    Some(mut v) => {
                        empties.clear();
                        v["matchId"] = Value::from(f.id.parse::<u64>().unwrap_or(0));
                        v["competitionName"] = Value::from(l.map(|l| l.name.clone()).unwrap_or_default());
                        v["seasonName"] = Value::from(plan.season.clone());
                        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
                        z.write_all(&serde_json::to_vec(&v)?)?;
                        let path = raw_file(&plan.dir, f.league, &f.id);
                        write_whole(&path, &z.finish()?)?;
                        rep.saved += 1;
                        if !on(Note::Saved { league: f.league, path: &path }) {
                            rep.cancelled = true;
                            break;
                        }
                    }
                    None => {
                        rep.empty += 1;
                        let before = misses.get(&f.id).copied();
                        if f.date.is_some_and(|d| d < plan.today) {
                            empties.push((f.id.clone(), before));
                        }
                        misses.insert(f.id.clone(), Miss { n: before.map_or(0, |m| m.n) + 1, last: Some(plan.today) });
                        let site_down = empties.len() >= EMPTY_ROW;
                        if site_down {
                            // not the fault of these matches: they are asked for again next time
                            for (id, m) in empties.drain(..) {
                                match m {
                                    Some(m) => misses.insert(id, m),
                                    None => misses.remove(&id),
                                };
                            }
                        }
                        write_whole(&misses_file, &serde_json::to_vec(&misses)?)?;
                        if site_down {
                            rep.stopped = Some("WhoScored shows played matches without their data at the moment. Try again later: the fetch goes on where it stopped.".into());
                            break;
                        }
                    }
                }
            }
            Err(e) if final_error(&e) => {
                rep.cancelled = matches!(e.downcast_ref::<ScrapeError>(), Some(ScrapeError::Cancelled));
                rep.stopped = (!rep.cancelled).then(|| format!("{e:#}"));
                break;
            }
            Err(e) => {
                rep.failed.push((f.id.clone(), format!("{e:#}")));
                in_a_row += 1;
                if in_a_row == 3 {
                    rep.stopped = Some(format!("Three pages in a row did not load ({e:#}). Check the connection and start again: it goes on where it stopped."));
                    break;
                }
            }
        }
        // the report is built in the pause between two pages
        page.wait(PAUSE.saturating_sub(since.elapsed().as_millis() as u64));
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn feed_rows_carry_the_day() {
        let t = "[[1985677,1,'Friday, Aug 7 2026','19:45',13,'Arsenal',0,26,'Chelsea',0,'2 : 1'],[1985678,-1,'Saturday, Dec 26 2026','15:00',1,'A'],[1985679,3]]";
        assert_eq!(feed_rows(t), [("1985677".into(), Some(day(2026, 8, 7))), ("1985678".into(), Some(day(2026, 12, 26))), ("1985679".into(), None)]);
        assert!(feed_rows("[]").is_empty());
    }

    #[test]
    fn months_run_from_july_or_the_day_asked_for() {
        assert_eq!(months("2026-27", None, day(2026, 9, 2)), ["202607", "202608", "202609"]);
        assert_eq!(months("2026-27", Some(day(2026, 12, 1)), day(2027, 1, 3)), ["202612", "202701"]);
        assert!(settled("202611", day(2026, 12, 5)));
        assert!(!settled("202612", day(2026, 12, 30)));
        assert!(settled("202612", day(2027, 1, 4)));
    }

    #[test]
    fn a_wall_is_told_from_a_page_that_only_runs_cloudflare_scripts() {
        let p = |title: &str, text: &str| Probe { title: title.into(), text: text.into(), state: "complete".into(), ..Default::default() };
        assert_eq!(wall(&p("Just a moment...", "")), Some(Wall::Check));
        assert_eq!(wall(&p("Attention Required! | Cloudflare", "Sorry, you have been blocked")), Some(Wall::Refused("Cloudflare")));
        // the title is translated on a Polish phone: the page's own variable tells
        assert_eq!(wall(&Probe { check: true, ..p("Chwileczkę…", "") }), Some(Wall::Check));
        assert_eq!(wall(&p("Bundesliga Fixtures", "Borussia Dortmund")), None);
    }

    #[test]
    fn only_played_missing_matches_are_opened_newest_first() {
        let f = |id: &str, d: Option<NaiveDate>| Fixture { league: League::Bundesliga, id: id.into(), date: d };
        let today = day(2026, 12, 30);
        let all = vec![f("1", Some(day(2026, 8, 1))), f("2", Some(day(2026, 12, 20))), f("3", Some(day(2027, 1, 9))), f("4", Some(day(2026, 12, 1))), f("5", None), f("6", Some(day(2026, 10, 1)))];
        let misses = BTreeMap::from([("6".to_string(), Miss { n: 3, last: Some(day(2026, 12, 28)) })]);
        let ids = |since| worth_opening(all.clone(), today, since, &|f| f.id == "4", &misses).into_iter().map(|f| f.id).collect::<Vec<_>>();
        assert_eq!(ids(None), ["2", "1", "5"]);
        assert_eq!(ids(Some(day(2026, 12, 1))), ["2", "5"]);
        // a week later it gets another chance, and so does one an older version had given up on
        let old: BTreeMap<String, Miss> = serde_json::from_str(r#"{"6":3,"1":{"n":4,"last":"2026-12-20"}}"#).unwrap();
        assert_eq!(old["6"], Miss { n: 3, last: None });
        assert_eq!(worth_opening(all.clone(), today, None, &|f| f.id == "4", &old).len(), 4);
    }

    #[test]
    fn a_plain_too_many_requests_page_ends_the_run() {
        let p = |title: &str, text: &str| Probe { title: title.into(), text: text.into(), state: "complete".into(), ..Default::default() };
        assert_eq!(wall(&p("429 Too Many Requests", "nginx")), Some(Wall::Limited));
        assert_eq!(wall(&p("", "Too Many Requests")), Some(Wall::Limited));
        assert_eq!(wall(&p("403 Forbidden", "nginx")), Some(Wall::Refused("the site")));
        assert_eq!(wall(&p("502 Bad Gateway", "")), Some(Wall::Down));
        assert_eq!(wall(&Probe { links: 9, ..p("Fixtures", "Player tells of too many requests") }), None);
        assert_eq!(label_month("Dec 2026"), label_month("December 2026"));
        assert_eq!(label_month("Dec 2026"), Some(day(2026, 12, 1)));
    }
}
