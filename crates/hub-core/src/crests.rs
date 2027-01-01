//! Club crests: `<data>/crests/<transfermarkt id>.png`. A club name resolves to its Transfermarkt id offline
//! through the embedded Reep table, and `fetch_all` downloads the images natively (ureq via `net`), so the
//! app needs no Python or scripts folder on any platform. `scripts/fetch_crests.py` remains as a CLI twin.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use crate::entities::key;

/// Country (as Reep names it) of a league slug, used to settle clubs that share a name.
pub fn country_of_slug(slug: &str) -> Option<&'static str> {
    Some(match slug {
        "premier-league" => "England",
        "la-liga" => "Spain",
        "bundesliga" => "Germany",
        "serie-a" => "Italy",
        "ligue-1" => "France",
        "pro-league" => "Belgium",
        "ekstraklasa" => "Poland",
        _ => return None,
    })
}

/// Transfermarkt club id of a club name; `country` prefers a club of that country when names collide.
pub fn tm_id(name: &str, country: Option<&str>) -> Option<u32> {
    crate::entities::entities().club(name, country)?.transfermarkt.first().copied()
}

/// `<dir>/<tm id>.png`
pub fn path(dir: &Path, id: u32) -> PathBuf {
    dir.join(format!("{id}.png"))
}

/// Crest file of a club, if one was fetched.
pub fn find(dir: &Path, name: &str, country: Option<&str>) -> Option<PathBuf> {
    let p = path(dir, tm_id(name, country)?);
    p.exists().then_some(p)
}

/// Number of crest files in a folder.
pub fn count(dir: &Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.flatten().filter(|e| e.path().extension().map(|x| x == "png").unwrap_or(false)).count()).unwrap_or(0)
}

/// Transfermarkt's image host: the crest of one club id.
pub fn image_url(id: u32) -> String {
    format!("https://tmssl.akamaized.net/images/wappen/head/{id}.png")
}

/// True for bytes that start with the PNG signature.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])
}

/// (club name, country hint) for every club of a catalog.json value: league teams plus match sides.
pub fn catalog_clubs(catalog: &serde_json::Value) -> Vec<(String, Option<String>)> {
    let mut out = vec![];
    for lg in catalog["leagues"].as_array().into_iter().flatten() {
        let country = lg["slug"].as_str().and_then(country_of_slug).map(String::from);
        let mut names: Vec<String> = vec![];
        for t in lg["teams"].as_array().into_iter().flatten() {
            if let Some(n) = t.as_str().or_else(|| t["name"].as_str()) {
                names.push(n.to_string());
            }
        }
        for m in lg["matches"].as_array().into_iter().flatten() {
            for side in ["home", "away"] {
                if let Some(n) = m[side].as_str() {
                    names.push(n.to_string());
                }
            }
        }
        names.sort();
        names.dedup();
        out.extend(names.into_iter().filter(|n| !n.is_empty()).map(|n| (n, country.clone())));
    }
    out
}

#[derive(Debug, Default, PartialEq)]
pub struct FetchReport {
    pub fetched: usize,
    pub cached: usize,
    pub failed: usize,
    pub unmatched: usize,
    pub clubs: usize,
    /// clubs left without a crest, by name: no match or a failed download
    pub missing: Vec<String>,
}

/// Downloads the crest of every club into `dir`, one request per `pause`, keeping files already there.
/// `fetch` gets the image URL (tests inject a fake; the app passes `download`); `progress` is called with
/// (clubs handled, club name) as each club is settled. Writes are atomic (tmp + rename) and only PNG bytes
/// are kept. Also writes `index.json` (tm id -> club name) like the Python twin.
pub fn fetch_all(
    dir: &Path,
    clubs: &[(String, Option<String>)],
    pause: Duration,
    fetch: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
    progress: &mut dyn FnMut(usize, &str),
) -> Result<FetchReport, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let mut rep = FetchReport::default();
    let mut done: BTreeMap<u32, String> = BTreeMap::new();
    for (name, country) in clubs {
        let Some(id) = tm_id(name, country.as_deref()) else {
            rep.unmatched += 1;
            rep.missing.push(crate::entities::display_name(name).to_string());
            continue;
        };
        if done.contains_key(&id) {
            continue;
        }
        done.insert(id, name.clone());
        rep.clubs += 1;
        progress(rep.clubs, name);
        let dest = path(dir, id);
        if dest.exists() {
            rep.cached += 1;
            continue;
        }
        let had = rep.fetched;
        match fetch(&image_url(id)) {
            Ok(bytes) if is_png(&bytes) => {
                let tmp = dir.join(format!("{id}.png.tmp"));
                let written = std::fs::write(&tmp, &bytes).and_then(|()| std::fs::rename(&tmp, &dest));
                match written {
                    Ok(()) => rep.fetched += 1,
                    Err(_) => {
                        let _ = std::fs::remove_file(&tmp);
                        rep.failed += 1;
                    }
                }
            }
            _ => rep.failed += 1,
        }
        if rep.fetched == had {
            rep.missing.push(crate::entities::display_name(name).to_string());
        }
        if !pause.is_zero() {
            std::thread::sleep(pause);
        }
    }
    let index: BTreeMap<String, &String> = done.iter().map(|(id, n)| (id.to_string(), n)).collect();
    if let Ok(s) = serde_json::to_string_pretty(&index) {
        let _ = std::fs::write(dir.join("index.json"), s);
    }
    Ok(rep)
}

/// The real download: browser-like User-Agent (from `net`), 30 s timeout, non-2xx is an error.
pub fn download(url: &str) -> Result<Vec<u8>, String> {
    crate::net::get_ok(url, &[("Accept", "image/png,image/*")], 30).map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_fold_and_drop_club_words() {
        assert_eq!(key("Arsenal FC"), "arsenal");
        assert_eq!(key("Borussia Dortmund"), "borussia-dortmund");
        assert_eq!(key("Real Sociedad de Fútbol"), "real-sociedad-futbol");
        assert_eq!(key("Lech Poznań"), "lech-poznan");
        assert_eq!(key("FC"), "fc");
    }
    #[test]
    fn names_resolve_to_transfermarkt_ids() {
        assert_eq!(tm_id("Arsenal", Some("England")), Some(11));
        assert_eq!(tm_id("Real Madrid", None), Some(418));
        assert_eq!(tm_id("Bayern Munich", None), Some(27));
        assert_eq!(tm_id("Lech Poznań", Some("Poland")), Some(238));
        assert_eq!(tm_id("Nowhere Rovers United", None), None);
        assert_eq!(path(Path::new("/d"), 11), PathBuf::from("/d/11.png"));
        assert_eq!(image_url(16), "https://tmssl.akamaized.net/images/wappen/head/16.png");
    }
    #[test]
    fn catalog_clubs_collects_teams_and_match_sides() {
        let c = serde_json::json!({"leagues": [
            {"slug": "bundesliga", "teams": [{"name": "Borussia Dortmund"}], "matches": [{"home": "Borussia Dortmund", "away": "FC Bayern München"}]},
            {"slug": "champions-league", "teams": ["Arsenal"], "matches": []}
        ]});
        let clubs = catalog_clubs(&c);
        assert_eq!(clubs.len(), 3);
        assert!(clubs.contains(&("Borussia Dortmund".into(), Some("Germany".into()))));
        assert!(clubs.contains(&("Arsenal".into(), None)));
    }
    #[test]
    fn fetch_all_skips_existing_validates_png_and_counts_failures() {
        let dir = std::env::temp_dir().join(format!("datahub_crests_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(path(&dir, 11), b"old").unwrap(); // Arsenal already there: kept, not requested
        let png: Vec<u8> = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3].into();
        let mut asked: Vec<String> = vec![];
        let clubs: Vec<(String, Option<String>)> = vec![
            ("Arsenal".into(), Some("England".into())),
            ("Real Madrid".into(), Some("Spain".into())),
            ("Bayern Munich".into(), None),       // server answers HTML, not a PNG: failure, no file kept
            ("Nowhere Rovers United".into(), None), // no Reep match
            ("Arsenal".into(), Some("England".into())), // duplicate id: settled once
        ];
        let mut seen: Vec<(usize, String)> = vec![];
        let rep = fetch_all(&dir, &clubs, Duration::ZERO, &mut |url| {
            asked.push(url.to_string());
            if url.ends_with("/418.png") { Ok(png.clone()) } else { Ok(b"<html>blocked</html>".to_vec()) }
        }, &mut |n, name| seen.push((n, name.to_string()))).unwrap();
        assert_eq!(rep, FetchReport { fetched: 1, cached: 1, failed: 1, unmatched: 1, clubs: 3, missing: vec!["Bayern Munich".into(), "Nowhere Rovers United".into()] });
        assert_eq!(asked.len(), 2, "cached and duplicate clubs are not requested: {asked:?}");
        assert_eq!(std::fs::read(path(&dir, 11)).unwrap(), b"old");
        assert!(is_png(&std::fs::read(path(&dir, 418)).unwrap()));
        assert!(!path(&dir, 27).exists() && !dir.join("27.png.tmp").exists());
        assert_eq!(seen.len(), 3);
        assert!(dir.join("index.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
