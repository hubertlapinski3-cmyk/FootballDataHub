//! Guardrails of the external feeds: no bookmaker or odds data anywhere in Rust sources (structs, strings, comments),
//! saved JSON (plain or gzipped), scripts or docs shown to people, and nothing dated before 2000-01-01.

use std::io::Read;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !matches!(name.as_str(), "target" | ".git" | "tests" | "node_modules") || (name == "tests" && false) {
                files(&p, exts, out);
            }
        } else if exts.iter().any(|x| name.ends_with(x)) {
            out.push(p);
        }
    }
}

/// Whether a token is a bookmaker or odds column name or a word about betting.
fn forbidden(token: &str) -> Option<&'static str> {
    const BOOKS: [&str; 12] = ["B365", "BW", "IW", "PS", "WH", "VC", "SJ", "GB", "SB", "LB", "BS", "BF"];
    const SIDES: [&str; 7] = ["", "H", "D", "A", "CH", "CD", "CA"];
    for b in BOOKS {
        if let Some(rest) = token.strip_prefix(b) {
            let bare_ok = ["B365", "BW", "PS", "WH", "VC"].contains(&b);
            if (SIDES.contains(&rest) && (bare_ok || !rest.is_empty())) || rest.starts_with('>') || rest.starts_with('<') || rest.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && b != "B365" {
                return Some("bookmaker column");
            }
        }
    }
    if token.starts_with("B365") && token.len() > 4 && token[4..].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '>' || c == '<' || c == '.') {
        return Some("bookmaker column");
    }
    for b in ["Max", "Avg"] {
        if let Some(rest) = token.strip_prefix(b) {
            if SIDES[1..].contains(&rest) || rest.starts_with('>') || rest.starts_with('<') {
                return Some("market maximum or average column");
            }
        }
    }
    if matches!(token, "AH" | "AHh" | "AHCh" | "OU") || token.starts_with("AHC") && token.len() <= 6 {
        return Some("handicap or over-under column");
    }
    let low = token.to_ascii_lowercase();
    for w in low.split('_') {
        if matches!(w, "odds" | "bet" | "bets" | "betting" | "bookmaker" | "bookmakers" | "wager" | "gambling") {
            return Some("betting word");
        }
    }
    None
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    // a `>` or `<` directly after a letter or digit belongs to the token (the over-under columns), so a column reads whole
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '>' || c == '<' || c == '.')).filter(|t| !t.is_empty())
}

fn scan(text: &str, what: &str, bad: &mut Vec<String>) {
    for (n, line) in text.lines().enumerate() {
        for t in tokens(line) {
            let t = t.trim_matches(|c| c == '.' || c == '>' || c == '<').trim_end_matches(|c| c == '>' || c == '<');
            let t = if t.is_empty() { continue } else { t };
            if let Some(why) = forbidden(t) {
                bad.push(format!("{what}:{}: {t} ({why})", n + 1));
            }
        }
    }
}

fn read_any(p: &Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    if p.extension().map(|e| e == "gz").unwrap_or(false) {
        let mut s = String::new();
        flate2::read::GzDecoder::new(&bytes[..]).read_to_string(&mut s).ok()?;
        Some(s)
    } else {
        String::from_utf8(bytes).ok()
    }
}

#[test]
fn no_odds_or_bookmaker_names_in_structs_strings_or_comments() {
    let mut fs = vec![];
    for c in ["hub-core", "hub-app"] {
        files(&root().join("crates").join(c).join("src"), &[".rs"], &mut fs);
    }
    assert!(fs.len() > 30, "the scan found the sources");
    let mut bad = vec![];
    for f in &fs {
        scan(&std::fs::read_to_string(f).unwrap(), &f.strip_prefix(root()).unwrap().display().to_string(), &mut bad);
    }
    assert!(bad.is_empty(), "odds or bookmaker names:\n{}", bad.join("\n"));
}

#[test]
fn no_odds_or_bookmaker_keys_in_cached_json_and_fixtures() {
    let mut fs = vec![];
    for d in ["crates/hub-core/tests/fixtures", "crates/hub-app/assets", "scripts"] {
        files_with_tests(&root().join(d), &mut fs);
    }
    assert!(fs.len() >= 5, "the scan found the fixtures");
    let mut bad = vec![];
    for f in &fs {
        if let Some(t) = read_any(f) {
            scan(&t, &f.strip_prefix(root()).unwrap().display().to_string(), &mut bad);
        }
    }
    assert!(bad.is_empty(), "odds or bookmaker names:\n{}", bad.join("\n"));
}

fn files_with_tests(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            files_with_tests(&p, out);
        } else {
            let n = e.file_name().to_string_lossy().to_string();
            if [".json", ".json.gz", ".csv", ".csv.gz", ".py", ".tsv", ".sh"].iter().any(|x| n.ends_with(x)) {
                out.push(p);
            }
        }
    }
}

#[test]
fn the_scanner_catches_what_it_is_meant_to() {
    let book = |b: &str, s: &str| format!("{b}{s}");
    for t in [book("B365", "H"), book("BW", "A"), book("PS", "CD"), book("WH", "D"), book("VC", "H"), book("Max", "H"), book("Avg", "A"), "AHh".into(), "OU".into(), "B365>2.5".into(), "Max>2.5".into(), "odds".into(), "home_odds".into(), "bet".into(), "betting".into()] {
        assert!(forbidden(&t).is_some(), "{t} must be caught");
    }
    for t in ["PSxG", "psxg", "xG", "Maximum", "between", "better", "Avgust", "BWF", "Home", "Date", "FTHG", "HS", "HST", "HY", "AY", "HTAG", "AwayTeam", "Referee"] {
        assert!(forbidden(t).is_none(), "{t} is not a betting name");
    }
}

#[test]
fn the_date_floor_is_one_constant_and_no_fixture_is_older() {
    assert_eq!(matchhub::catalog::DATA_FLOOR, "2000-01-01");
    assert!(!matchhub::catalog::on_or_after_floor("1999-12-31"));
    assert!(matchhub::catalog::on_or_after_floor("2000-01-01"));
    // every `Date` of a saved team row file is on or after the floor
    let mut fs = vec![];
    files_with_tests(&root().join("crates/hub-core/tests/fixtures"), &mut fs);
    let mut checked = 0;
    for f in fs.iter().filter(|f| f.to_string_lossy().contains("team_matches")) {
        let t = read_any(f).unwrap();
        let v: serde_json::Value = serde_json::from_str(&t).unwrap();
        let rows = v.get("rows").and_then(|r| r.as_array()).cloned().unwrap_or_default();
        for r in rows {
            let d = r.get("date").and_then(|d| d.as_str()).unwrap_or("");
            assert!(matchhub::catalog::on_or_after_floor(d), "{} has a row dated {d}", f.display());
            checked += 1;
        }
    }
    assert!(checked > 0);
}
