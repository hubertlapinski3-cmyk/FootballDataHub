//! Club crest files: `<data>/crests/<key>.png` or `.svg`, saved by `scripts/fetch_crests.py` (Transfermarkt).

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

/// Crest file of a club, if one was fetched.
pub fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let k = key(name);
    if k.is_empty() {
        return None;
    }
    ["svg", "png"].iter().map(|e| dir.join(format!("{k}.{e}"))).find(|p| p.exists())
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
}
