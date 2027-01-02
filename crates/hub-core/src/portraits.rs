//! Player portraits: `<data>/portraits/<whoscored id>.<jpg|png>` with `index.json` beside them. Three sources, asked
//! in this order and each only for the players the one before left open:
//! TheSportsDB (free documented API, cut-out team photographs), Transfermarkt's portraits, and the free photographs
//! of Wikimedia Commons, found through the Transfermarkt id Wikidata knows a player by. All are framed alike, head
//! and shoulders at 139 by 181; Commons pictures carry their author and licence in the index.
//! A player is matched by an id or date of birth of the Reep register, or by their exact name in their own club;
//! anything less certain gets no picture, because a wrong face is worse than none. The sites are asked for one
//! thing at a time, Transfermarkt's robots.txt is followed, and the first sign that a site does not want to be asked
//! ends its part of the run.

use crate::entities::{entities, key};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// SeetaFace's frontal face model (its licence beside it).
static FACE_MODEL: &[u8] = include_bytes!("../data/seeta_fd_frontal_v1.0.bin");

const SITE: &str = "https://www.transfermarkt.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    /// Transfermarkt only has its silhouette for this player
    None,
    /// no match that is certain enough
    Unsure,
    #[default]
    Failed,
}

/// What a cartoon figure takes from a portrait: colours and the rough shape of the hair, not a likeness.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Look {
    pub skin: String,
    pub hair: String,
    /// `bald`, `short` or `full`
    pub cut: String,
    /// 0 clean-shaven to 1 full beard
    pub beard: f32,
    /// hair hangs down beside the neck
    #[serde(default)]
    pub long: bool,
    /// how high the hair stands over the forehead, in faces: 0.2 cropped, 0.35 usual, 0.6 an afro
    #[serde(default)]
    pub volume: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Portrait {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tm: Option<u64>,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// `register` or `squad`
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub matched: Option<String>,
    pub confidence: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub fetched: String,
    /// who took the photograph and under which licence, for pictures that ask to be credited
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_cm: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Index {
    pub version: u32,
    /// the day Transfermarkt last refused; nothing is asked again on that day
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    pub players: BTreeMap<u64, Portrait>,
}

impl Index {
    pub fn read(dir: &Path) -> Index {
        std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn write(&self, dir: &Path) -> Result<(), String> {
        let s = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        put(&dir.join("index.json"), &s)
    }

    /// The portrait of a player, when it is certain and `name` is the player it was fetched for: ids of other
    /// feeds are other people.
    pub fn find(&self, id: u64, name: &str) -> Option<&Portrait> {
        let ok = |p: &&Portrait| p.status == Status::Ok && p.file.is_some();
        if id < crate::fantasy_official::OFFICIAL_ONLY {
            return self.known(id, name).filter(ok);
        }
        // known from the official Fantasy list only, so without a WhoScored id: the one portrait filed under this whole
        // name, or under the id of the one person the register knows by it
        let people = entities().players_named(name);
        if people.len() > 1 || !name.trim().contains(' ') {
            return None;
        }
        let of_register = people.iter().flat_map(|e| &e.whoscored).filter_map(|i| self.players.get_key_value(i)).filter(|(_, p)| agrees(&p.name, name));
        let mut hits: BTreeMap<u64, &Portrait> = self.players.iter().filter(|(_, p)| p.name == name).chain(of_register).filter(|(_, p)| ok(p)).map(|(i, p)| (*i, p)).collect();
        hits.pop_first().filter(|_| hits.is_empty()).map(|x| x.1)
    }

    /// What the index has on a player, picture or not.
    pub fn known(&self, id: u64, name: &str) -> Option<&Portrait> {
        [id, id + STATSBOMB].iter().find_map(|id| self.players.get(id).filter(|p| same_name(&p.name, name)))
    }

    pub fn count(&self) -> usize {
        self.players.values().filter(|p| p.status == Status::Ok).count()
    }
}

fn put(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path)).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

fn words(name: &str) -> HashSet<String> {
    key(name).split('-').filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Every word of the shorter name is in the longer one.
fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    let (s, l) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    !s.is_empty() && s.is_subset(l)
}

/// The two names have a real word in common: enough to confirm an id, never enough to pick one.
fn agrees(a: &str, b: &str) -> bool {
    words(a).intersection(&words(b)).any(|w| w.chars().count() >= 3) || same_name(a, b)
}

/// StatsBomb numbers its players on its own; in the index their ids start here, clear of WhoScored's.
pub const STATSBOMB: u64 = 1_000_000_000_000;

/// A player to find a portrait for.
#[derive(Debug, Clone)]
pub struct Wanted {
    pub id: u64,
    pub name: String,
    /// their club, or the country of a national team
    pub club: String,
    pub country: Option<&'static str>,
}

pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub fetched: usize,
    pub none: usize,
    pub unsure: usize,
    pub failed: usize,
    /// of the fetched: from TheSportsDB, and free photographs of Wikimedia Commons
    pub sportsdb: usize,
    pub free: usize,
    /// why Transfermarkt was left alone
    pub refused: Option<String>,
    /// a source could not be reached
    pub offline: bool,
}

impl Report {
    fn end(&mut self, stop: Stop) {
        match stop {
            Stop::Refused(why) => self.refused = Some(why),
            _ => self.offline = true,
        }
    }
}

enum Stop {
    Refused(String),
    /// no connection: the run ends, nothing is noted about anybody
    Offline,
    Failed,
}

/// One squad member as the club's page lists them.
#[derive(Debug, Default, Clone, PartialEq)]
struct Member {
    name: String,
    image: Option<String>,
}

fn re(s: &str) -> regex::Regex {
    regex::Regex::new(s).expect("fixed pattern")
}

fn unescape(s: &str) -> String {
    s.replace("&#039;", "'").replace("&#39;", "'").replace("&apos;", "'").replace("&quot;", "\"").replace("&amp;", "&").trim().to_string()
}

/// The players on a Transfermarkt page by their id there, with the portrait each `<img>` names.
fn members(html: &str) -> HashMap<u64, Member> {
    let mut out: HashMap<u64, Member> = HashMap::new();
    let link = re(r#"<a\b[^>]*href="[^"]*/profil/spieler/(\d+)"[^>]*>\s*([^<]+?)\s*</a>"#);
    for c in link.captures_iter(html) {
        if let Ok(id) = c[1].parse() {
            let m = out.entry(id).or_default();
            if m.name.is_empty() {
                m.name = unescape(&c[2]);
            }
        }
    }
    let (img, url, title) = (re(r"<img\b[^>]*>"), re(r#"https://[^"\s]*/portrait/[a-z]+/(\d+)-(\d+\.(?:jpg|jpeg|png))"#), re(r#"\b(?:title|alt)="([^"]+)""#));
    for tag in img.find_iter(html) {
        let Some(u) = url.captures(tag.as_str()) else { continue };
        let Ok(id) = u[1].parse::<u64>() else { continue };
        let m = out.entry(id).or_default();
        m.image = Some(format!("https://img.a.transfermarkt.technology/portrait/big/{id}-{}", &u[2]));
        if let (true, Some(t)) = (m.name.is_empty(), title.captures(tag.as_str())) {
            m.name = unescape(&t[1]);
        }
    }
    out
}

/// Whether robots.txt lets everybody read `path`: the longest rule that fits decides.
fn allowed(robots: &str, path: &str) -> bool {
    let (mut ours, mut rules_begun, mut best) = (false, false, (0usize, true));
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim().to_lowercase(), v.trim());
        if k == "user-agent" {
            if rules_begun {
                (ours, rules_begun) = (false, false);
            }
            ours |= v == "*";
            continue;
        }
        rules_begun = true;
        let allow = k == "allow";
        if !ours || v.is_empty() || !(allow || k == "disallow") {
            continue;
        }
        let pat = format!("^{}", regex::escape(v).replace(r"\*", ".*").replace(r"\$", "$"));
        if regex::Regex::new(&pat).is_ok_and(|r| r.is_match(path)) && (v.len() > best.0 || (v.len() == best.0 && allow)) {
            best = (v.len(), allow);
        }
    }
    best.1
}

fn days_since(day: &str, today: &str) -> i64 {
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    d(day).zip(d(today)).map(|(a, b)| (b - a).num_days()).unwrap_or(i64::MAX)
}

/// Whether a player still has to be looked up: pictures are kept, misses are tried again later.
fn due(p: Option<&Portrait>, dir: &Path, today: &str) -> bool {
    let Some(p) = p else { return true };
    match p.status {
        Status::Ok => !p.file.as_ref().is_some_and(|f| dir.join(f).exists()),
        Status::None | Status::Unsure => days_since(&p.fetched, today) >= 30,
        Status::Failed => days_since(&p.fetched, today) >= 1,
    }
}

struct Site<'a> {
    fetch: &'a mut dyn FnMut(&str) -> Result<Reply, String>,
    pause: Duration,
    robots: Option<String>,
}

impl Site<'_> {
    /// A page of Wikidata or Commons: any refusal is a stop, nothing is tried twice.
    fn json(&mut self, url: &str) -> Result<serde_json::Value, Stop> {
        serde_json::from_slice(&self.get(url)?).map_err(|_| Stop::Failed)
    }

    fn get(&mut self, url: &str) -> Result<Vec<u8>, Stop> {
        // the picture hosts are built for many small requests; pages and queries keep the full distance
        let pause = if [".jpg", ".jpeg", ".png"].iter().any(|e| url.contains(e)) && !url.contains("api.php") { self.pause / 6 } else { self.pause };
        let mut tries = 0;
        let r = loop {
            let r = (self.fetch)(url);
            std::thread::sleep(pause);
            tries += 1;
            match r {
                // the open interfaces count requests by the minute and say so: one minute's patience, once
                Ok(r) if r.status == 429 && tries < 2 && !url.starts_with(SITE) => std::thread::sleep(self.pause * 30),
                Ok(r) => break r,
                Err(_) if tries < 3 => {}
                Err(_) => return Err(Stop::Offline),
            }
        };
        match r.status {
            200 => Ok(r.body),
            202 | 401 | 403 | 405 | 429 | 503 => Err(Stop::Refused(format!("{} refused the request ({}). Nothing more is asked today.", crate::net::host_of(url), r.status))),
            _ => Err(Stop::Failed),
        }
    }

    fn page(&mut self, path: &str) -> Result<String, Stop> {
        if self.robots.is_none() {
            self.robots = Some(match self.get(&format!("{SITE}/robots.txt")) {
                Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                Err(Stop::Failed) => String::new(),
                Err(e) => return Err(e),
            });
        }
        if !allowed(self.robots.as_deref().unwrap_or(""), path) {
            return Err(Stop::Refused("Transfermarkt's rules for automatic readers do not allow its player pages. Nothing was fetched.".into()));
        }
        let html = String::from_utf8_lossy(&self.get(&format!("{SITE}{path}"))?).into_owned();
        // a check page answers 200 as well
        if !html.contains("/spieler/") && re(r"(?i)captcha|human verification").is_match(&html) {
            return Err(Stop::Refused("Transfermarkt asks for a human check. Nothing more is asked today.".into()));
        }
        Ok(html)
    }
}

/// The Transfermarkt id of a player: from the register when it names one person and the squad page does not
/// contradict it, else the one squad member with exactly this name.
fn resolve(w: &Wanted, squad: &HashMap<u64, Member>) -> Option<(u64, &'static str, f32)> {
    if w.id >= STATSBOMB {
        return None;
    }
    if let Some(p) = entities().player_by_whoscored(w.id) {
        if let [tm] = p.transfermarkt[..] {
            let known = agrees(&p.name, &w.name) || squad.get(&tm).is_some_and(|m| agrees(&m.name, &w.name));
            return known.then_some((tm, "register", 1.0));
        }
    }
    let k = key(&w.name);
    let mut same = squad.iter().filter(|(_, m)| key(&m.name) == k);
    match (same.next(), same.next()) {
        (Some((tm, _)), None) => Some((*tm, "squad", 0.9)),
        _ => None,
    }
}

/// Looks up every player of `wanted` who has no portrait yet, club by club in the order given, and keeps the index
/// up to date as it goes, so a run can end at any time. `go` is asked before each player and ends the run with false.
pub fn fetch_all(
    dir: &Path,
    wanted: &[Wanted],
    today: &str,
    pause: Duration,
    fetch: &mut dyn FnMut(&str) -> Result<Reply, String>,
    go: &mut dyn FnMut(usize, usize, &str) -> bool,
) -> Result<Report, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let mut ix = Index::read(dir);
    ix.version = 1;
    let mut rep = Report::default();
    // yesterday's refusal is forgotten; today's leaves only the free photographs
    if ix.refused.as_deref() == Some(today) {
        rep.refused = Some("Transfermarkt refused earlier today and is asked again tomorrow.".into());
    } else {
        ix.refused = None;
    }
    // which of the sources still answers
    let (mut tm, mut commons, mut sportsdb) = (rep.refused.is_none(), true, true);
    let open: Vec<&Wanted> = wanted.iter().filter(|w| due(ix.players.get(&w.id), dir, today)).collect();
    let mut clubs: Vec<(&str, Vec<&Wanted>)> = vec![];
    for w in &open {
        match clubs.iter_mut().find(|(c, _)| *c == w.club) {
            Some((_, v)) => v.push(w),
            None => clubs.push((&w.club, vec![w])),
        }
    }
    let mut site = Site { fetch, pause, robots: None };
    let mut n = 0;
    for (club, players) in clubs {
        if !(tm || commons || sportsdb) || !go(n, open.len(), club) {
            break;
        }
        let mut found: Vec<(&Wanted, Portrait)> = vec![];
        for (i, w) in players.iter().enumerate() {
            if !sportsdb || !go(n + i, open.len(), &w.name) {
                break;
            }
            match cutout(dir, w, &mut site, today) {
                Ok(Some(p)) => {
                    rep.sportsdb += 1;
                    found.push((*w, p));
                }
                Ok(None) | Err(Stop::Failed) => {}
                Err(stop) => {
                    sportsdb = false;
                    rep.offline |= matches!(stop, Stop::Offline);
                }
            }
        }
        let have = |found: &[(&Wanted, Portrait)], w: &Wanted| found.iter().any(|(f, p)| f.id == w.id && p.status == Status::Ok);
        let mut squad = HashMap::new();
        if tm && players.iter().any(|w| !have(&found, w)) {
            match crate::crests::tm_id(club, players[0].country).map(|id| site.page(&format!("/-/kader/verein/{id}"))) {
                Some(Ok(html)) => squad = members(&html),
                Some(Err(stop @ (Stop::Refused(_) | Stop::Offline))) => {
                    rep.end(stop);
                    tm = false;
                }
                _ => {}
            }
        }
        for w in &players {
            if have(&found, w) {
                continue;
            }
            if !tm || !go(n, open.len(), &w.name) {
                break;
            }
            match one(dir, w, &squad, &mut site, today) {
                Ok(p) => found.push((*w, p)),
                Err(stop) => {
                    rep.end(stop);
                    tm = false;
                }
            }
        }
        // whoever is still without a picture but known by id; Wikidata has everybody's height
        let mut left: Vec<(&Wanted, Portrait)> = vec![];
        for w in &players {
            if let Some((tm, how, sure)) = resolve(w, &squad) {
                let status = if have(&found, w) { Status::Ok } else { Status::Failed };
                left.push((*w, Portrait { status, name: w.name.clone(), tm: Some(tm), matched: Some(how.into()), confidence: sure, fetched: today.into(), ..Default::default() }));
            }
        }
        for part in left.chunks_mut(40) {
            if !commons || !go(n, open.len(), club) {
                break;
            }
            match free(dir, part, &mut site) {
                Ok(()) | Err(Stop::Failed) => {}
                Err(stop) => {
                    commons = false;
                    rep.offline |= matches!(stop, Stop::Offline);
                }
            }
        }
        for (w, p) in left {
            let there = found.iter_mut().find(|(f, _)| f.id == w.id);
            if p.file.is_some() {
                rep.free += 1;
                found.retain(|(f, _)| f.id != w.id);
                found.push((w, p));
            } else if let Some((_, f)) = there {
                f.height_cm = p.height_cm;
            }
        }
        for (w, p) in found {
            match p.status {
                Status::Ok => rep.fetched += 1,
                Status::None => rep.none += 1,
                Status::Unsure => rep.unsure += 1,
                Status::Failed => rep.failed += 1,
            }
            ix.players.insert(w.id, p);
        }
        n += players.len();
        if rep.refused.is_some() {
            ix.refused = Some(today.to_string());
        }
        ix.write(dir)?;
    }
    ix.write(dir)?;
    Ok(rep)
}

/// Asks TheSportsDB for a player and takes their cut-out photograph when the person is certain.
fn cutout(dir: &Path, w: &Wanted, site: &mut Site, today: &str) -> Result<Option<Portrait>, Stop> {
    const API: &str = "https://www.thesportsdb.com/api/v1/json/123";
    let v = site.json(&format!("{API}/searchplayers.php?p={}", enc(&w.name)))?;
    let st = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    let hits: Vec<&serde_json::Value> = v["player"].as_array().into_iter().flatten().filter(|p| st(p, "strSport") == "Soccer" && st(p, "strGender") != "Female" && agrees(&st(p, "strPlayer"), &w.name)).collect();
    let only = |f: &dyn Fn(&serde_json::Value) -> bool| {
        let mut it = hits.iter().copied().filter(|p| f(p));
        it.next().filter(|_| it.next().is_none())
    };
    let here = w.id < STATSBOMB;
    let dob = here.then(|| crate::reep::by_whoscored(w.id)).flatten().map(|p| p.dob.as_str()).filter(|d| d.len() == 10);
    let club = key(&w.club);
    let by_dob = dob.and_then(|d| only(&|p| st(p, "dateBorn") == d));
    let by_club = || only(&|p| same_name(&st(p, "strPlayer"), &w.name) && dob.is_none_or(|d| st(p, "dateBorn") == d) && {
        // half of Spain is called Nacho: a country only settles a full name of two words, a club also a single one
        let full = words(&w.name).len() > 1 && key(&st(p, "strPlayer")) == key(&w.name);
        key(&st(p, "strTeam")) == club || (full && key(&st(p, "strNationality")) == club)
    });
    let (hit, how, sure) = if let Some(p) = by_dob {
        (p, "register", 1.0)
    } else if let Some(p) = by_club() {
        (p, "squad", 0.9)
    } else {
        // one person of that name: their full record names the Transfermarkt id
        let known = if here { entities().player_by_whoscored(w.id).filter(|p| p.transfermarkt.len() == 1).map(|p| p.transfermarkt[0].to_string()) } else { None };
        let (Some(p), Some(tm)) = (only(&|p| same_name(&st(p, "strPlayer"), &w.name)), known) else { return Ok(None) };
        let full = site.json(&format!("{API}/lookupplayer.php?id={}", enc(&st(p, "idPlayer"))))?;
        if st(&full["players"][0], "idTransferMkt") != tm {
            return Ok(None);
        }
        (p, "register", 1.0)
    };
    for url in ["strCutout", "strThumb"].map(|k| st(hit, k)).iter().filter(|u| u.starts_with("https://")) {
        let bytes = match site.get(url) {
            Ok(b) => b,
            Err(Stop::Failed) => continue,
            Err(stop) => return Err(stop),
        };
        let Ok(img) = image::load_from_memory(&bytes) else { continue };
        let Some(cut) = head_and_shoulders(&img.to_rgba8()) else { continue };
        let mut p = Portrait { name: w.name.clone(), matched: Some(how.into()), confidence: sure, fetched: today.into(), ..Default::default() };
        p.tm = entities().player_by_whoscored(w.id).filter(|_| here).and_then(|p| p.transfermarkt.first().copied());
        if save(dir, w.id, &cut, &mut p) {
            (p.image, p.source) = (Some(url.clone()), Some(format!("https://www.thesportsdb.com/player/{}", st(hit, "idPlayer"))));
            return Ok(Some(p));
        }
    }
    Ok(None)
}

/// The pale grey behind a cut-out.
const GROUND: [u8; 3] = [221, 225, 228];

/// A cut-out on the pale grey portraits usually have behind them.
fn on_grey(img: &image::RgbaImage) -> image::RgbImage {
    image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y).0;
        let a = p[3] as u32;
        image::Rgb([0, 1, 2].map(|i| (p[i], GROUND[i] as u32)).map(|(c, g)| ((c as u32 * a + g * (255 - a)) / 255) as u8))
    })
}

/// Writes a framed picture and what the figures take from it.
fn save(dir: &Path, id: u64, cut: &image::RgbImage, p: &mut Portrait) -> bool {
    let mut jpg = std::io::Cursor::new(vec![]);
    let file = format!("{id}.jpg");
    let ok = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90).encode_image(cut).is_ok() && put(&dir.join(&file), jpg.get_ref()).is_ok();
    if ok {
        (p.status, p.file, p.look) = (Status::Ok, Some(file), look(cut));
    }
    ok
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Looks for free photographs of up to forty players at once: Wikidata names the picture for a Transfermarkt id,
/// Commons its author and licence. A picture is taken when one face stands out in it.
fn free(dir: &Path, players: &mut [(&Wanted, Portrait)], site: &mut Site) -> Result<(), Stop> {
    let ids: Vec<String> = players.iter().filter_map(|(_, p)| p.tm).map(|t| format!("\"{t}\"")).collect();
    let q = format!(
        "SELECT ?tm ?pLabel ?img ?h WHERE {{ VALUES ?tm {{ {} }} ?p wdt:P2446 ?tm . OPTIONAL {{ ?p wdt:P18 ?img }} OPTIONAL {{ ?p wdt:P2048 ?h }} SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en,mul,de,es,fr,it,pt,nl,pl\" }} }}",
        ids.join(" ")
    );
    let v = site.json(&format!("https://query.wikidata.org/sparql?format=json&query={}", enc(&q)))?;
    let mut files: Vec<(usize, String)> = vec![];
    for row in v["results"]["bindings"].as_array().into_iter().flatten() {
        let s = |k: &str| row[k]["value"].as_str().unwrap_or("");
        let Some(i) = s("tm").parse().ok().and_then(|t: u64| players.iter().position(|(_, p)| p.tm == Some(t))) else { continue };
        if !agrees(s("pLabel"), &players[i].0.name) {
            continue;
        }
        // written in metres by some and in centimetres by others
        if let Ok(h) = s("h").parse::<f32>() {
            let cm = if h < 3.0 { h * 100.0 } else { h };
            if (150.0..=215.0).contains(&cm) {
                players[i].1.height_cm = Some(cm.round() as u32);
            }
        }
        if let Some((_, f)) = s("img").rsplit_once('/') {
            let f = format!("File:{}", dec(f).replace('_', " "));
            if !files.contains(&(i, f.clone())) {
                files.push((i, f));
            }
        }
    }
    if files.is_empty() {
        return Ok(());
    }
    let mut titles: Vec<&str> = files.iter().map(|(_, f)| f.as_str()).collect();
    titles.dedup();
    titles.truncate(50);
    let v = site.json(&format!(
        "https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2&prop=imageinfo&iiprop=url%7Cextmetadata&iiurlwidth=960&iiextmetadatafilter=Artist%7CLicenseShortName%7CLicenseUrl&titles={}",
        enc(&titles.join("|"))
    ))?;
    let tags = re(r"<[^>]*>");
    for page in v["query"]["pages"].as_array().into_iter().flatten() {
        let info = &page["imageinfo"][0];
        let meta = |k: &str| {
            let t = unescape(&tags.replace_all(info["extmetadata"][k]["value"].as_str().unwrap_or(""), ""));
            (!t.is_empty()).then(|| t.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        let (Some(title), Some(url), Some(licence)) = (page["title"].as_str(), info["thumburl"].as_str().and_then(|u| u.split('?').next()), meta("LicenseShortName")) else { continue };
        for (i, _) in files.iter().filter(|(_, f)| f == title) {
            let (w, p) = &mut players[*i];
            if p.status == Status::Ok {
                continue;
            }
            let bytes = match site.get(url) {
                Ok(b) => b,
                Err(Stop::Failed) => continue,
                Err(stop) => return Err(stop),
            };
            let Some(cut) = image::load_from_memory(&bytes).ok().and_then(|i| head_and_shoulders(&i.to_rgba8())) else { continue };
            if save(dir, w.id, &cut, p) {
                p.image = Some(url.to_string());
                p.source = info["descriptionurl"].as_str().map(String::from);
                (p.author, p.licence, p.licence_url) = (Some(meta("Artist").unwrap_or_else(|| "unknown author".into())), Some(licence.clone()), meta("LicenseUrl"));
            }
        }
    }
    Ok(())
}

/// The faces of a picture as x, y, width, height, the largest first.
fn faces(img: &image::RgbImage) -> Vec<[f32; 4]> {
    let Ok(model) = rustface::read_model(std::io::Cursor::new(FACE_MODEL)) else { return vec![] };
    let mut d = rustface::create_detector_with_model(model);
    d.set_min_face_size(40.max(img.width() / 16));
    d.set_score_thresh(2.0);
    d.set_pyramid_scale_factor(0.8);
    d.set_slide_window_step(4, 4);
    let g = image::DynamicImage::ImageRgb8(img.clone()).to_luma8();
    let mut v: Vec<[f32; 4]> = d.detect(&rustface::ImageData::new(&g, g.width(), g.height())).iter().map(|f| f.bbox()).map(|b| [b.x() as f32, b.y() as f32, b.width() as f32, b.height() as f32]).collect();
    v.sort_by(|a, b| b[2].total_cmp(&a[2]));
    v
}

/// Cuts a photograph to the frame of a portrait, 139 by 181, around its one clear face, with the whole head in it:
/// air above the hair and beside it, and the chin inside the square under the top edge, which is what the round marks
/// show. None when there is no such face or the photograph itself ends in the hair.
fn head_and_shoulders(img: &image::RgbaImage) -> Option<image::RgbImage> {
    let flat = on_grey(img);
    let v = faces(&flat);
    let f = v.first()?;
    if v.get(1).is_some_and(|s| s[2] > 0.7 * f[2]) {
        return None;
    }
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let cx = f[0] + f[2] / 2.0;
    let chin = f[1] + 1.1 * f[3];
    // a cut-out says where its hair ends; in a photograph a usual head has to do
    let clear = img.pixels().any(|p| p[3] < 32);
    let (top, half) = if clear { hair_edges(img, f) } else { (f[1] - 0.42 * f[3], 0.78 * f[2]) };
    if !clear && (top < 0.0 || cx - half < 0.0 || cx + half > iw) {
        return None;
    }
    let mut w = (2.15 * f[2]).max((chin - top) / 0.78).max(2.0 * half / 0.9);
    let tall = 181.0 / 139.0;
    if !clear {
        w = w.min(iw).min(ih / tall);
    }
    let h = w * tall;
    let (mut x, mut y) = (cx - w / 2.0, top - 0.09 * w);
    if !clear {
        (x, y) = (x.clamp(0.0, iw - w), y.clamp(0.0, ih - h));
    }
    // round a cut-out there is as much ground as the frame needs
    let ground = image::Rgb(GROUND);
    let cut = image::RgbImage::from_fn(w as u32, h as u32, |i, j| {
        let (u, v) = (x.round() as i64 + i as i64, y.round() as i64 + j as i64);
        if u >= 0 && v >= 0 && (u as u32) < flat.width() && (v as u32) < flat.height() { *flat.get_pixel(u as u32, v as u32) } else { ground }
    });
    Some(if cut.width() > 278 { image::imageops::resize(&cut, 278, 362, image::imageops::FilterType::Lanczos3) } else { cut })
}

/// The top of the hair in a cut-out, and how far the head reaches sideways from the middle of its face `f`.
fn hair_edges(img: &image::RgbaImage, f: &[f32; 4]) -> (f32, f32) {
    let there = |x: f32, y: f32| x >= 0.0 && y >= 0.0 && x < img.width() as f32 && y < img.height() as f32 && img.get_pixel(x as u32, y as u32)[3] > 96;
    let cx = f[0] + f[2] / 2.0;
    let (from, to) = (cx - 0.9 * f[2], cx + 0.9 * f[2]);
    // upwards while the row still has some of the head in it: a raised hand above is not joined on
    let mut top = f[1];
    while top >= 1.0 && (from as i32..to as i32).filter(|x| there(*x as f32, top - 1.0)).count() as f32 > 0.02 * f[2] {
        top -= 1.0;
    }
    // sideways from the middle to the first gap, above the shoulders
    let mut half = 0.5 * f[2];
    let mut y = top;
    while y < f[1] + 0.75 * f[3] {
        for way in [-1.0, 1.0] {
            let mut d = 0.0;
            while d < 1.6 * f[2] && there(cx + way * d, y) {
                d += 1.0;
            }
            half = half.max(d);
        }
        y += 2.0;
    }
    (top, half)
}

fn one(dir: &Path, w: &Wanted, squad: &HashMap<u64, Member>, site: &mut Site, today: &str) -> Result<Portrait, Stop> {
    let mut p = Portrait { name: w.name.clone(), fetched: today.to_string(), status: Status::Unsure, ..Default::default() };
    let Some((tm, how, sure)) = resolve(w, squad) else { return Ok(p) };
    let path = format!("/-/profil/spieler/{tm}");
    (p.tm, p.matched, p.confidence, p.source) = (Some(tm), Some(how.into()), sure, Some(format!("{SITE}{path}")));
    p.status = Status::Failed;
    let image = match squad.get(&tm) {
        Some(m) => m.image.clone(),
        // not in the squad any more: the player's own page
        None => match site.page(&path) {
            Ok(html) => members(&html).remove(&tm).and_then(|m| m.image),
            Err(Stop::Failed) => return Ok(p),
            Err(stop) => return Err(stop),
        },
    };
    let Some(url) = image else {
        p.status = Status::None;
        return Ok(p);
    };
    let bytes = match site.get(&url) {
        Ok(b) => b,
        Err(Stop::Failed) => return Ok(p),
        Err(stop) => return Err(stop),
    };
    let ext = match image::guess_format(&bytes) {
        Ok(image::ImageFormat::Jpeg) => "jpg",
        Ok(image::ImageFormat::Png) => "png",
        _ => return Ok(p),
    };
    let Ok(img) = image::load_from_memory(&bytes) else { return Ok(p) };
    let file = format!("{}.{ext}", w.id);
    if put(&dir.join(&file), &bytes).is_ok() {
        (p.status, p.file, p.image, p.look) = (Status::Ok, Some(file), Some(url), look(&img.to_rgb8()));
    }
    Ok(p)
}

/// The real request, with the app's usual headers.
pub fn download(url: &str) -> Result<Reply, String> {
    // Wikimedia asks programs to say what they are
    let own = if crate::net::host_of(url).contains("wiki") { "DataHub/1.0 (desktop football statistics app)" } else { crate::net::UA };
    let (status, body) = crate::net::get(url, &[("User-Agent", own), ("Accept", "text/html,image/jpeg,image/png;q=0.9,*/*;q=0.5"), ("Accept-Language", "en-GB,en;q=0.9")], 30).map_err(|e| format!("{e:#}"))?;
    Ok(Reply { status, body })
}

/// The picture file of a portrait.
pub fn path(dir: &Path, p: &Portrait) -> Option<PathBuf> {
    // a bare file name only: the index is data, it does not get to point elsewhere
    p.file.as_ref().filter(|f| !f.contains(['/', '\\', ':'])).map(|f| dir.join(f))
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

/// The middle colour of a patch, in shares of the face it belongs to; None when it lies outside the picture.
fn patch(img: &image::RgbImage, f: [f32; 4], u: [f32; 2], v: [f32; 2]) -> Option<[f32; 3]> {
    let span = |o: f32, d: f32, s: [f32; 2], max: u32| {
        let (a, b) = ((o + d * s[0]).max(0.0) as u32, (o + d * s[1]).max(0.0) as u32);
        a..b.min(max).max(a)
    };
    let mut ch: [Vec<u8>; 3] = Default::default();
    for j in span(f[1], f[3], v, img.height()) {
        for i in span(f[0], f[2], u, img.width()) {
            for (c, p) in ch.iter_mut().zip(img.get_pixel(i, j).0) {
                c.push(p);
            }
        }
    }
    if ch[0].len() < 6 {
        return None;
    }
    Some(ch.map(|mut v| {
        v.sort_unstable();
        v[v.len() / 2] as f32
    }))
}

/// Reads skin, hair and beard from a head-and-shoulders portrait. None when there is no face in it that plainly
/// shows skin, so the figure keeps its neutral look.
pub fn look(img: &image::RgbImage) -> Option<Look> {
    if img.width() < 60 {
        return None;
    }
    // small portraits are doubled: the detector wants forty pixels of face
    let big;
    let img = if img.width() < 200 {
        big = image::imageops::resize(img, img.width() * 2, img.height() * 2, image::imageops::FilterType::Triangle);
        &big
    } else {
        img
    };
    read_look(img, *faces(img).first()?)
}

fn read_look(img: &image::RgbImage, f: [f32; 4]) -> Option<Look> {
    let far = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>();
    // the brighter half of cheeks and nose: one side of a face is often in shadow
    let mut spots: Vec<[f32; 3]> = [([0.18, 0.32], [0.52, 0.64]), ([0.68, 0.82], [0.52, 0.64]), ([0.44, 0.56], [0.42, 0.6])].into_iter().filter_map(|(u, v)| patch(img, f, u, v)).collect();
    spots.sort_by(|a, b| lum(*b).total_cmp(&lum(*a)));
    let skin: [f32; 3] = std::array::from_fn(|i| spots.iter().take(2).map(|c| c[i]).sum::<f32>() / spots.len().clamp(1, 2) as f32);
    // skin is warmer than it is green, greener than it is blue
    if spots.len() < 2 || !(skin[0] > skin[1] + 6.0 && skin[1] >= skin[2] - 6.0 && lum(skin) > 28.0) {
        return None;
    }
    // down the middle from the top edge: background, then hair, then the forehead
    let step = 0.03;
    let edge = f[1] / f[3];
    let rows: Vec<[f32; 3]> = (0..((edge + 0.3) / step) as usize).filter_map(|i| patch(img, f, [0.36, 0.64], [i as f32 * step - edge, (i + 1) as f32 * step - edge])).collect();
    let corner = [[-0.45, -0.25], [1.25, 1.45]].into_iter().filter_map(|u| patch(img, f, u, [-edge, 0.12 - edge])).next().or(rows.first().copied())?;
    let head = rows.iter().position(|c| far(*c, corner) > 45.0).unwrap_or(0);
    // shine on a scalp is brighter skin, not hair; blond is yellower than skin
    let is_hair = |c: [f32; 3]| far(c, skin) > 24.0 + 0.1 * lum(skin) && (lum(c) < lum(skin) * 0.86 || (c[1] - c[2]) > (skin[1] - skin[2]) + 10.0);
    // a light fringe line or a parting does not end it: three rows of forehead do
    let mut end = head;
    for i in head..rows.len() {
        if is_hair(rows[i]) {
            end = i + 1;
        } else if i >= end + 3 {
            break;
        }
    }
    let mut hair: Vec<[f32; 3]> = rows[head..end].iter().copied().filter(|c| is_hair(*c)).collect();
    let volume = hair.len() as f32 * step;
    hair.sort_by(|a, b| lum(*a).total_cmp(&lum(*b)));
    let hair = (volume > 0.08).then(|| hair[hair.len() / 3]);
    let side = |u: [f32; 2]| hair.is_some_and(|h| [[0.7, 0.85], [0.85, 1.0]].iter().all(|v| patch(img, f, u, *v).is_some_and(|c| (far(c, h) < 120.0 || lum(c) < lum(skin) * 0.5) && far(c, corner) > 90.0)));
    let long = side([-0.3, -0.12]) && side([1.12, 1.3]);
    let cut = match hair {
        None => "bald",
        Some(_) if volume > 0.42 || long => "full",
        _ => "short",
    };
    // the chin and the jaw on both sides of it against the cheeks, all three together: one of them in the light on a
    // beard, or in the shadow without one, does not decide it
    let jaw: Vec<f32> = [([0.4, 0.6], [1.0, 1.08]), ([0.25, 0.35], [0.98, 1.08]), ([0.65, 0.75], [0.98, 1.08])].into_iter().filter_map(|(u, v)| patch(img, f, u, v)).map(|c| lum(c) / lum(skin)).collect();
    let beard = if jaw.len() == 3 { ((0.77 - jaw.iter().sum::<f32>() / 3.0) / 0.24).clamp(0.0, 1.0) } else { 0.0 };
    let hair = hair.unwrap_or([skin[0] * 0.4, skin[1] * 0.36, skin[2] * 0.33]);
    let hex = |c: [f32; 3]| format!("#{:02x}{:02x}{:02x}", c[0] as u8, c[1] as u8, c[2] as u8);
    Some(Look { skin: hex(skin), hair: hex(hair), cut: cut.into(), beard, long, volume })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawn placeholder: grey ground, oval skin, hair from the top down to `hair_to`, maybe a dark jaw. Its face
    /// box is `BOX`.
    fn face(hair_to: u32, beard: bool) -> image::RgbImage {
        image::RgbImage::from_fn(278, 362, |x, y| {
            let (dx, dy) = ((x as f32 - 139.0) / 72.0, (y as f32 - 168.0) / 112.0);
            if dx * dx + dy * dy > 1.0 {
                return image::Rgb([225, 228, 230]);
            }
            if y < hair_to || (beard && y > 210) { image::Rgb([48, 32, 24]) } else { image::Rgb([205, 160, 130]) }
        })
    }
    const BOX: [f32; 4] = [74.0, 120.0, 130.0, 130.0];

    #[test]
    fn a_player_of_the_official_list_finds_the_one_picture_of_his_name() {
        use crate::fantasy_official::official_id;
        let p = |name: &str| Portrait { name: name.into(), status: Status::Ok, file: Some("x.jpg".into()), ..Default::default() };
        let mut ix = Index { players: BTreeMap::from([(283323, p("Joshua Kimmich")), (7, p("Jordy Makengo")), (8, p("Max Muster")), (9, p("Max Muster")), (10, p("Otavio"))]), ..Default::default() };
        let found = |n: &str| ix.find(official_id(n), n).map(|p| p.name.clone());
        assert_eq!(found("Jordy Makengo").as_deref(), Some("Jordy Makengo"));
        assert_eq!(found("Joshua Kimmich").as_deref(), Some("Joshua Kimmich"));
        assert!(found("Max Muster").is_none(), "two people of one name");
        assert!(found("Otavio").is_none(), "one word is no proof");
        ix.players.get_mut(&7).unwrap().status = Status::None;
        assert!(ix.find(official_id("Jordy Makengo"), "Jordy Makengo").is_none());
    }

    /// NASA's portrait of Eileen Collins, in the public domain.
    static PHOTO: &[u8] = include_bytes!("../tests/fixtures/face_nasa.jpg");

    fn jpg() -> Vec<u8> {
        let mut b = std::io::Cursor::new(vec![]);
        face(90, false).write_to(&mut b, image::ImageFormat::Jpeg).unwrap();
        b.into_inner()
    }

    fn page(rows: &[(u64, &str, bool)]) -> String {
        rows.iter()
            .map(|(id, n, pic)| {
                let src = if *pic { format!("https://img.a.transfermarkt.technology/portrait/medium/{id}-1700000000.jpg?lm=1") } else { "https://img.a.transfermarkt.technology/portrait/medium/default.jpg?lm=1".into() };
                format!(r#"<td><img data-src="{src}" title="{n}" class="bilderrahmen-fixed"></td><td><a href="/x/profil/spieler/{id}"> {n} </a></td>"#)
            })
            .collect()
    }

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("datahub_portraits_{n}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn want(id: u64, name: &str) -> Wanted {
        Wanted { id, name: name.into(), club: "Borussia Dortmund".into(), country: Some("Germany") }
    }

    #[test]
    fn reads_a_squad_page_and_its_silhouettes() {
        let m = members(&page(&[(7, "Jo&#039;ao Test", true), (8, "Max Muster", false)]));
        assert_eq!(m[&7], Member { name: "Jo'ao Test".into(), image: Some("https://img.a.transfermarkt.technology/portrait/big/7-1700000000.jpg".into()) });
        assert_eq!(m[&8], Member { name: "Max Muster".into(), image: None });
    }

    #[test]
    fn robots_longest_rule_wins() {
        let r = "User-agent: Bad\nDisallow: /\n\nUser-agent: *\nDisallow: /*/profil/\nAllow: /-/profil/spieler\nDisallow: /ajax$";
        assert!(allowed(r, "/-/kader/verein/16") && allowed(r, "/-/profil/spieler/1") && allowed(r, "/ajax/x"));
        assert!(!allowed(r, "/x/profil/1") && !allowed(r, "/ajax"));
        assert!(!allowed("User-agent: *\nDisallow: /", "/-/kader/verein/16") && allowed("", "/a"));
    }

    #[test]
    fn keeps_certain_faces_and_leaves_the_rest_without_one() {
        let d = dir("run");
        // one player from the register, one found by name, one whose name fits two people, one silhouette
        let reg = entities().players.iter().find(|p| p.transfermarkt.len() == 1 && p.whoscored.len() == 1 && words(&p.name).len() == 2 && words(&p.name).iter().all(|w| w.len() > 3)).unwrap();
        let (rid, rtm) = (reg.whoscored[0], reg.transfermarkt[0]);
        let html = page(&[(rtm, &reg.name, true), (900_000_002, "Zed Placeholder", true), (900_000_003, "Ike Twin", true), (900_000_004, "Ike Twin", true), (900_000_005, "Ole Shade", false)]);
        let far = 9_000_000_000u64;
        let all = [want(rid, &reg.name), want(far + 2, "Zed Placeholder"), want(far + 3, "Ike Twin"), want(far + 5, "Ole Shade"), want(far + 6, "Placeholder")];
        let mut asked = vec![];
        let mut fetch = |u: &str| {
            asked.push(u.to_string());
            Ok(if u.ends_with("robots.txt") { Reply { status: 404, body: vec![] } } else if u.contains("wikidata") || u.contains("sportsdb") { Reply { status: 200, body: b"{}".to_vec() } } else if u.contains("/kader/") { Reply { status: 200, body: html.clone().into_bytes() } } else { Reply { status: 200, body: jpg() } })
        };
        let r = fetch_all(&d, &all, "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
        assert_eq!(r, Report { fetched: 2, none: 1, unsure: 2, ..Default::default() });
        assert_eq!(asked.iter().filter(|u| u.contains("transfermarkt")).count(), 4, "robots, one squad page, two pictures: {asked:?}");
        let ix = Index::read(&d);
        assert_eq!(std::fs::read(path(&d, ix.find(far + 2, "Zed Placeholder").unwrap()).unwrap()).unwrap(), jpg(), "the bytes are kept as sent");
        assert!(ix.find(far + 2, "Somebody Else").is_none(), "an id of another feed is another person");
        assert!(ix.find(far + 3, "Ike Twin").is_none() && ix.count() == 2);
        assert_eq!(ix.players[&rid].matched.as_deref(), Some("register"));
        // a second run asks for nothing
        let r = fetch_all(&d, &all, "2026-12-24", Duration::ZERO, &mut |u| panic!("asked for {u}"), &mut |_, _, _| true).unwrap();
        assert_eq!(r, Report::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_refusal_ends_the_run_for_the_day() {
        let reg = entities().players.iter().find(|p| p.transfermarkt.len() == 1 && p.whoscored.len() == 1 && words(&p.name).len() == 2).unwrap();
        for (status, body) in [(403, ""), (429, ""), (200, "<title>Human Verification</title>")] {
            let d = dir(&format!("no{status}"));
            let mut asked = vec![];
            let mut fetch = |u: &str| {
                asked.push(u.to_string());
                Ok(if u.ends_with("robots.txt") { Reply { status: 404, body: vec![] } } else if u.contains("wikidata") || u.contains("sportsdb") { Reply { status: 200, body: b"{}".to_vec() } } else { Reply { status, body: body.into() } })
            };
            let all = [want(reg.whoscored[0], &reg.name), want(2, "C D")];
            for _ in 0..2 {
                let r = fetch_all(&d, &all, "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
                assert!(r.refused.is_some() && r.fetched == 0);
            }
            assert_eq!(asked.iter().filter(|u| u.contains("transfermarkt")).count(), 2, "nothing is asked after a refusal: {asked:?}");
            assert!(Index::read(&d).players.is_empty(), "everybody is looked up again tomorrow");
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn a_free_photograph_fills_in_with_its_author_and_licence() {
        let d = dir("free");
        let reg = entities().players.iter().find(|p| p.transfermarkt.len() == 1 && p.whoscored.len() == 1 && words(&p.name).len() == 2 && words(&p.name).iter().all(|w| w.len() > 3)).unwrap();
        let (id, tm) = (reg.whoscored[0], reg.transfermarkt[0]);
        let mut fetch = |u: &str| {
            let body = if u.contains("query.wikidata.org") {
                assert!(u.contains(&format!("%22{tm}%22")));
                serde_json::json!({"results": {"bindings": [{"tm": {"value": tm.to_string()}, "pLabel": {"value": reg.name}, "h": {"value": "1.84"}, "img": {"value": "http://commons.wikimedia.org/wiki/Special:FilePath/A%20b%C3%A9.jpg"}}]}}).to_string().into_bytes()
            } else if u.contains("commons.wikimedia.org") {
                assert!(u.ends_with("titles=File%3AA%20b%C3%A9.jpg"));
                serde_json::json!({"query": {"pages": [{"title": "File:A bé.jpg", "imageinfo": [{"thumburl": "https://upload.wikimedia.org/x.jpg", "descriptionurl": "https://commons.wikimedia.org/wiki/File:A_bé.jpg", "extmetadata": {"Artist": {"value": "<a href=\"x\">Jo &amp; Co</a>"}, "LicenseShortName": {"value": "CC BY-SA 4.0"}}}]}]}}).to_string().into_bytes()
            } else if u.contains("upload") {
                PHOTO.to_vec()
            } else {
                return Err("blocked".into());
            };
            Ok(Reply { status: 200, body })
        };
        let r = fetch_all(&d, &[want(id, &reg.name)], "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
        assert_eq!((r.fetched, r.free), (1, 1), "Transfermarkt being out of reach does not keep the free picture away");
        let ix = Index::read(&d);
        let p = ix.find(id, &reg.name).unwrap();
        assert_eq!((p.author.as_deref(), p.licence.as_deref(), p.height_cm), (Some("Jo & Co"), Some("CC BY-SA 4.0"), Some(184)));
        let cut = image::open(path(&d, p).unwrap()).unwrap();
        assert!((cut.height() as f32 / cut.width() as f32 - 181.0 / 139.0).abs() < 0.02, "framed like the others");
        assert!(p.look.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_cutout_needs_a_certain_person() {
        let d = dir("cutout");
        let hit = |id: &str, team: &str, born: &str| serde_json::json!({"idPlayer": id, "strPlayer": "Ann Placeholder", "strTeam": team, "strSport": "Soccer", "strGender": "Male", "strNationality": "Spain", "dateBorn": born, "strCutout": "https://r2.thesportsdb.com/a.png"});
        let named = |hits: Vec<serde_json::Value>, club: &str, name: &str| {
            let mut fetch = |u: &str| {
                Ok(if u.contains("searchplayers") { Reply { status: 200, body: serde_json::json!({"player": hits}).to_string().into_bytes() } } else if u.ends_with("a.png") { Reply { status: 200, body: PHOTO.to_vec() } } else { Reply { status: 404, body: vec![] } })
            };
            let _ = std::fs::remove_dir_all(&d);
            let w = Wanted { id: STATSBOMB + 5, name: name.into(), club: club.into(), country: None };
            let r = fetch_all(&d, &[w], "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
            (r.sportsdb, Index::read(&d).find(5, name).is_some())
        };
        let run = |hits, club| named(hits, club, "Ann Placeholder");
        assert_eq!(run(vec![hit("1", "Arsenal", "2000-01-01")], "Spain"), (1, true));
        assert_eq!(run(vec![hit("1", "Arsenal", "2000-01-01")], "Arsenal"), (1, true));
        assert_eq!(run(vec![hit("1", "Arsenal", "2000-01-01")], "Chelsea"), (0, false), "another club: maybe a namesake");
        assert_eq!(run(vec![hit("1", "Arsenal", "2000-01-01"), hit("2", "Getafe", "1990-01-01")], "Spain"), (0, false), "two of them");
        assert_eq!(named(vec![hit("1", "Arsenal", "2000-01-01")], "Spain", "Ann"), (0, false), "one word and a country is not enough");
        assert_eq!(named(vec![hit("1", "Arsenal", "2000-01-01")], "Arsenal", "Ann"), (1, true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn without_a_connection_nothing_is_noted() {
        let d = dir("offline");
        let mut n = 0;
        let r = fetch_all(&d, &[want(1, "A B"), want(2, "C D")], "2026-12-23", Duration::ZERO, &mut |_| { n += 1; Err("no route".into()) }, &mut |_, _, _| true).unwrap();
        assert!(r.offline && r.refused.is_none() && n <= 9);
        let ix = Index::read(&d);
        assert!(ix.players.is_empty() && ix.refused.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_look_has_hair_beard_and_skin_or_nothing() {
        let l = read_look(&face(110, false), BOX).unwrap();
        assert_eq!((l.skin.as_str(), l.hair.as_str(), l.cut.as_str(), l.beard, l.long), ("#cda082", "#302018", "short", 0.0, false));
        assert_eq!(read_look(&face(0, false), BOX).unwrap().cut, "bald");
        assert!(read_look(&face(110, true), BOX).unwrap().beard > 0.9);
        assert!(read_look(&image::RgbImage::from_pixel(278, 362, image::Rgb([40, 90, 200])), BOX).is_none(), "a blue wall is no face");
        let photo = image::load_from_memory(PHOTO).unwrap().to_rgb8();
        assert!(head_and_shoulders(&image::DynamicImage::ImageRgb8(photo.clone()).to_rgba8()).is_some() && look(&photo).is_some());
        assert!(head_and_shoulders(&image::RgbaImage::from_pixel(400, 400, image::Rgba([90, 90, 90, 255]))).is_none());
    }

    #[test]
    fn a_portrait_holds_the_whole_head() {
        // a cut-out whose hair touches the top edge of its own file, as they come
        let photo = image::load_from_memory(PHOTO).unwrap().to_rgba8();
        let f = faces(&on_grey(&photo))[0];
        let (cx, cy, rx, ry) = (f[0] + f[2] / 2.0, f[1] + 0.35 * f[3], 0.95 * f[2], 0.85 * f[3]);
        let mut head = photo.clone();
        for (x, y, p) in head.enumerate_pixels_mut() {
            let (dx, dy) = ((x as f32 - cx) / rx, (y as f32 - cy) / ry);
            if dx * dx + dy * dy > 1.0 && (y as f32) < cy + 0.75 * f[3] {
                p[3] = 0;
            }
        }
        let top = head.rows().position(|mut r| r.any(|p| p[3] > 0)).unwrap() as u32;
        let head = image::imageops::crop_imm(&head, 0, top, head.width(), head.height() - top).to_image();
        let cut = head_and_shoulders(&head).unwrap();
        let ground = |x: u32, y: u32| cut.get_pixel(x, y).0 == GROUND;
        assert!((0..cut.width()).all(|x| ground(x, 0) && ground(x, cut.height() / 20)), "air above the hair");
        assert!((0..cut.height() / 3).all(|y| ground(0, y) && ground(cut.width() - 1, y)), "and beside it");
        let g = faces(&cut)[0];
        assert!(g[1] + 1.05 * g[3] < cut.width() as f32 * 0.95, "the chin is in the square the round marks show");
        // a photograph that ends in the hair is not used
        let low = image::imageops::crop_imm(&photo, 0, (f[1] + 0.1 * f[3]) as u32, photo.width(), photo.height() - (f[1] + 0.1 * f[3]) as u32).to_image();
        assert!(head_and_shoulders(&low).is_none());
    }
}
