//! Club crests: `<data>/crests/<transfermarkt id>.png`, saved by `scripts/fetch_crests.py`. A club name resolves to its
//! Transfermarkt id offline through the embedded Reep table.

use std::path::{Path, PathBuf};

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
    }
}
