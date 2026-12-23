//! Player portraits: `<data>/portraits/<whoscored id>.<jpg|png>` with `index.json` beside them. The pictures come
//! from Transfermarkt and stay on this device exactly as they were sent. A player is matched through the Reep id
//! register, or by their exact name in the squad of their own club; anything less certain gets no picture, because
//! a wrong face is worse than none. The site is asked for one thing at a time, its robots.txt is followed, and the
//! first sign that it does not want to be asked ends the run for a day.

use crate::entities::{entities, key};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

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
        self.players.get(&id).filter(|p| p.status == Status::Ok && p.file.is_some() && same_name(&p.name, name))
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

/// A player to find a portrait for.
#[derive(Debug, Clone)]
pub struct Wanted {
    pub id: u64,
    pub name: String,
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
    /// why the run ended early
    pub refused: Option<String>,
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
    fn get(&mut self, url: &str) -> Result<Vec<u8>, Stop> {
        let mut tries = 0;
        let r = loop {
            let r = (self.fetch)(url);
            std::thread::sleep(self.pause);
            tries += 1;
            match r {
                Ok(r) => break r,
                Err(_) if tries < 3 => {}
                Err(_) => return Err(Stop::Offline),
            }
        };
        match r.status {
            200 => Ok(r.body),
            202 | 401 | 403 | 405 | 429 | 503 => Err(Stop::Refused(format!("Transfermarkt refused the request ({}). Nothing more is asked today.", r.status))),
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
    if ix.refused.as_deref() == Some(today) {
        rep.refused = Some("Transfermarkt refused earlier today. The next try is tomorrow.".into());
        return Ok(rep);
    }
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
    'run: for (club, players) in clubs {
        if !go(n, open.len(), club) {
            break;
        }
        let squad = match crate::crests::tm_id(club, players[0].country).map(|id| site.page(&format!("/-/kader/verein/{id}"))) {
            Some(Ok(html)) => members(&html),
            Some(Err(stop @ (Stop::Refused(_) | Stop::Offline))) => {
                rep.end(stop);
                break;
            }
            _ => HashMap::new(),
        };
        for w in players {
            if !go(n, open.len(), &w.name) {
                break 'run;
            }
            n += 1;
            match one(dir, w, &squad, &mut site, today) {
                Ok(p) => {
                    match p.status {
                        Status::Ok => rep.fetched += 1,
                        Status::None => rep.none += 1,
                        Status::Unsure => rep.unsure += 1,
                        Status::Failed => rep.failed += 1,
                    }
                    ix.players.insert(w.id, p);
                }
                Err(stop) => {
                    rep.end(stop);
                    break 'run;
                }
            }
        }
        ix.write(dir)?;
    }
    if rep.refused.is_some() {
        ix.refused = Some(today.to_string());
    }
    ix.write(dir)?;
    Ok(rep)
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
    let (status, body) = crate::net::get(url, &[("Accept", "text/html,image/jpeg,image/png;q=0.9,*/*;q=0.5"), ("Accept-Language", "en-GB,en;q=0.9")], 30).map_err(|e| format!("{e:#}"))?;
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

/// The middle colour of a patch given in shares of the picture.
fn patch(img: &image::RgbImage, x: [f32; 2], y: [f32; 2]) -> [f32; 3] {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let mut ch: [Vec<u8>; 3] = Default::default();
    for j in (y[0] * h) as u32..((y[1] * h) as u32).max((y[0] * h) as u32 + 1).min(img.height()) {
        for i in (x[0] * w) as u32..((x[1] * w) as u32).max((x[0] * w) as u32 + 1).min(img.width()) {
            for (c, v) in ch.iter_mut().zip(img.get_pixel(i, j).0) {
                c.push(v);
            }
        }
    }
    ch.map(|mut v| {
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0) as f32
    })
}

/// Reads skin, hair and beard from a head-and-shoulders portrait. None when the middle of the picture is not
/// plainly a face, so the figure keeps its neutral look.
pub fn look(img: &image::RgbImage) -> Option<Look> {
    let shape = img.height() as f32 / img.width().max(1) as f32;
    if img.width() < 60 || !(1.1..1.6).contains(&shape) {
        return None;
    }
    let cheeks = [patch(img, [0.34, 0.42], [0.46, 0.54]), patch(img, [0.58, 0.66], [0.46, 0.54])];
    let skin: [f32; 3] = std::array::from_fn(|i| (cheeks[0][i] + cheeks[1][i]) / 2.0);
    let far = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>();
    // skin is warmer than it is green, greener than it is blue; both cheeks agree
    if !(skin[0] > skin[1] + 6.0 && skin[1] >= skin[2] - 4.0 && lum(skin) > 30.0) || far(cheeks[0], cheeks[1]) > 130.0 {
        return None;
    }
    // down the middle from the top: background, hair, forehead
    let rows: Vec<[f32; 3]> = (0..24).map(|i| patch(img, [0.44, 0.56], [i as f32 * 0.015, (i + 1) as f32 * 0.015])).collect();
    let back = rows[0];
    let hairy: Vec<[f32; 3]> = rows.iter().copied().filter(|c| far(*c, skin) > 75.0 && far(*c, back) > 60.0).collect();
    let (cut, hair) = match hairy.len() {
        0..=2 => ("bald", [skin[0] * 0.45, skin[1] * 0.42, skin[2] * 0.4]),
        n => {
            let mid = |i: usize| {
                let mut v: Vec<f32> = hairy.iter().map(|c| c[i]).collect();
                v.sort_by(f32::total_cmp);
                v[v.len() / 2]
            };
            (if n >= 9 { "full" } else { "short" }, [mid(0), mid(1), mid(2)])
        }
    };
    let chin = [patch(img, [0.36, 0.43], [0.64, 0.7]), patch(img, [0.57, 0.64], [0.64, 0.7])];
    let shade = (lum(skin) - (lum(chin[0]) + lum(chin[1])) / 2.0) / lum(skin);
    let hex = |c: [f32; 3]| format!("#{:02x}{:02x}{:02x}", c[0] as u8, c[1] as u8, c[2] as u8);
    Some(Look { skin: hex(skin), hair: hex(hair), cut: cut.into(), beard: ((shade - 0.18) / 0.35).clamp(0.0, 1.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(hair_rows: u32, beard: bool) -> image::RgbImage {
        // a drawn placeholder: grey ground, oval skin, a band of hair, maybe a dark jaw
        image::RgbImage::from_fn(139, 181, |x, y| {
            let (dx, dy) = ((x as f32 - 69.5) / 36.0, (y as f32 - 84.0) / 56.0);
            if dx * dx + dy * dy > 1.0 {
                return image::Rgb([225, 228, 230]);
            }
            if y < 28 + hair_rows || (beard && y > 112) { image::Rgb([48, 32, 24]) } else { image::Rgb([205, 160, 130]) }
        })
    }

    fn jpg() -> Vec<u8> {
        let mut b = std::io::Cursor::new(vec![]);
        face(20, false).write_to(&mut b, image::ImageFormat::Jpeg).unwrap();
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
            Ok(if u.ends_with("robots.txt") { Reply { status: 404, body: vec![] } } else if u.contains("/kader/") { Reply { status: 200, body: html.clone().into_bytes() } } else { Reply { status: 200, body: jpg() } })
        };
        let r = fetch_all(&d, &all, "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
        assert_eq!(r, Report { fetched: 2, none: 1, unsure: 2, ..Default::default() });
        assert_eq!(asked.len(), 4, "robots, one squad page, two pictures: {asked:?}");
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
        for (status, body) in [(403, ""), (429, ""), (200, "<title>Human Verification</title>")] {
            let d = dir(&format!("no{status}"));
            let mut n = 0;
            let mut fetch = |u: &str| {
                n += 1;
                Ok(if u.ends_with("robots.txt") { Reply { status: 404, body: vec![] } } else { Reply { status, body: body.into() } })
            };
            let r = fetch_all(&d, &[want(1, "A B"), want(2, "C D")], "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
            assert!(r.refused.is_some() && r.fetched == 0);
            let r = fetch_all(&d, &[want(1, "A B")], "2026-12-23", Duration::ZERO, &mut fetch, &mut |_, _, _| true).unwrap();
            assert!(r.refused.is_some());
            assert_eq!(n, 2, "nothing is asked after a refusal");
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn without_a_connection_nothing_is_noted() {
        let d = dir("offline");
        let mut n = 0;
        let r = fetch_all(&d, &[want(1, "A B"), want(2, "C D")], "2026-12-23", Duration::ZERO, &mut |_| { n += 1; Err("no route".into()) }, &mut |_, _, _| true).unwrap();
        assert!(r.offline && r.refused.is_none() && n == 3);
        let ix = Index::read(&d);
        assert!(ix.players.is_empty() && ix.refused.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_look_has_hair_beard_and_skin_or_nothing() {
        let l = look(&face(20, false)).unwrap();
        assert_eq!((l.skin.as_str(), l.hair.as_str(), l.cut.as_str(), l.beard), ("#cda082", "#302018", "short", 0.0));
        assert_eq!(look(&face(0, false)).unwrap().cut, "bald");
        let l = look(&face(32, true)).unwrap();
        assert!(l.cut == "full" && l.beard > 0.9, "{l:?}");
        assert!(look(&image::RgbImage::from_pixel(139, 181, image::Rgb([40, 90, 200]))).is_none(), "a blue wall is no face");
    }
}
