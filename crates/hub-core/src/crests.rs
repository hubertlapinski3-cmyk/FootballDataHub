//! Club crests: `<data>/crests/<transfermarkt id>.png`, saved by `scripts/fetch_crests.py`. A club name resolves to its
//! Transfermarkt id offline through the embedded Reep table.

use std::path::{Path, PathBuf};

/// File key of a club name: folded to ASCII, lowercase, club-type words dropped, hyphen separated.
pub fn key(name: &str) -> String {
    let fold = |c: char| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'é' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ñ' | 'ń' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
        'ś' | 'š' => 's',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ź' | 'ż' | 'ž' => 'z',
        'ł' => 'l',
        c => c,
    };
    let lower: String = name.to_lowercase().chars().map(fold).map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    let drop = ["fc", "cf", "afc", "sc", "ac", "as", "ssc", "sv", "rc", "fk", "ks", "kv", "krc", "club", "de", "the"];
    let words: Vec<&str> = lower.split_whitespace().filter(|w| !drop.contains(w)).collect();
    let words = if words.is_empty() { lower.split_whitespace().collect() } else { words };
    words.join("-")
}

static TABLE: &[u8] = include_bytes!("../../../scripts/data/tm_clubs.tsv.gz");

type ClubIndex = std::collections::HashMap<String, Vec<(u32, String)>>;

/// Name key -> Transfermarkt club ids (lowest first, the larger clubs) with the club's country.
/// Built from `scripts/data/tm_clubs.tsv.gz` (Reep register, CC0), names and aliases alike.
fn index() -> &'static ClubIndex {
    static IDX: std::sync::OnceLock<ClubIndex> = std::sync::OnceLock::new();
    IDX.get_or_init(|| {
        use std::io::Read;
        let mut text = String::new();
        let _ = flate2::read::GzDecoder::new(TABLE).read_to_string(&mut text);
        let mut idx: ClubIndex = Default::default();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 4 {
                continue;
            }
            let Ok(id) = f[0].parse::<u32>() else { continue };
            for n in std::iter::once(f[2]).chain(f.get(4).copied().unwrap_or("").split('|')) {
                let k = key(n);
                if k.is_empty() {
                    continue;
                }
                let v = idx.entry(k).or_default();
                if v.iter().all(|x| x.0 != id) {
                    v.push((id, f[3].to_string()));
                }
            }
        }
        for v in idx.values_mut() {
            v.sort_by_key(|x| x.0);
        }
        idx
    })
}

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
    let c = index().get(&key(name))?;
    country.and_then(|k| c.iter().find(|x| x.1 == k)).or_else(|| c.first()).map(|x| x.0)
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
