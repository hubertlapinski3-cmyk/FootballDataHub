//! Palette regression: no source file may carry a literal of a previous palette (blue-grey, emerald, violet,
//! peacock, warm paper), in hex, 0x or decimal (r, g, b) form, case-insensitive. Colours come from `style.rs` tokens (app)
//! and `theme.rs` constants (boards).

use std::path::{Path, PathBuf};

/// Previous palettes: the blue-grey / material-green set, the first emerald Darkroom, the violet Darkroom.
const OLD: &[&str] = &[
    "0E1A2A", "4CAF50", // blue-grey surface and material green
    "0B1510", "0F1C15", "12211A", "1A2E24", "24382D", "A3B3AA", "6BA68B", "145A3D", "1C7C54", "C5DFD2", // emerald Darkroom
    "0B0A12", "0F0C15", "1A1422", "2A2633", "CFCDD8", "9A98A6", // violet Darkroom
];

/// The peacock palette (previous theme), including its rating and result values.
const PEACOCK: &[&str] = &[
    "04180C", "072414", "0A2E1C", "1C4A33", "1C988B", "1C9B88", "0F7B6C", "003D2E", "003302", "2A157A", "2A1E7A", "3E5FD9", "EAF5EE", "9DBFA9", "5E8570", // surfaces, accents, text
    "D64545", "E0A83C", "3DBE6B", // rating and win/draw/loss
];

/// The warm paper palette (previous theme): cream surfaces, brown ink, clay and sage accents.
const WARM_PAPER: &[&str] = &[
    "F0EAD2", "F7F1DC", "6C584C", "DDE5B6", "A98467", "ADC178", "2B211A", "3F3128",
];

/// Files that declare the forbidden lists themselves: skipped by the scan.
const DECLARES_LISTS: &[&str] = &["palette.rs"];

fn rgb_of(hex: &str) -> [u8; 3] {
    let p = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
    [p(0), p(2), p(4)]
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if !matches!(name, "target" | "fixtures" | "data" | "node_modules" | ".git") {
                walk(&p, out);
            }
        } else if matches!(p.extension().and_then(|x| x.to_str()), Some("rs" | "py" | "sh" | "yml" | "toml" | "java" | "html" | "css" | "json")) && !DECLARES_LISTS.contains(&name) {
            out.push(p);
        }
    }
}

/// Every position where `needle` (lowercase) occurs in `line` as a whole token.
fn has_triplet(line: &str, c: [u8; 3]) -> bool {
    let digits: Vec<(usize, u32)> = {
        let mut v = vec![];
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i].is_ascii_digit() {
                let s = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if s == 0 || !(b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'.') {
                    if i >= b.len() || b[i] != b'.' {
                        v.push((s, line[s..i].parse().unwrap_or(9999)));
                        continue;
                    }
                }
            } else {
                i += 1;
            }
        }
        v
    };
    for w in digits.windows(3) {
        let sep_ok = |a: usize, b: usize| line[a..b].trim_matches(|ch: char| ch.is_ascii_digit()).trim() == ",";
        let (a, b, d) = (w[0], w[1], w[2]);
        if [a.1, b.1, d.1] == [c[0] as u32, c[1] as u32, c[2] as u32] && sep_ok(a.0, b.0) && sep_ok(b.0, d.0) {
            return true;
        }
    }
    false
}

#[test]
fn no_previous_palette_literals() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let mut files = vec![];
    walk(&root.join("crates"), &mut files);
    walk(&root.join("scripts"), &mut files);
    let mut hits = vec![];
    for f in &files {
        let Ok(text) = std::fs::read_to_string(f) else { continue };
        for (n, line) in text.lines().enumerate() {
            let low = line.to_lowercase();
            for old in OLD.iter().chain(PEACOCK.iter()).chain(WARM_PAPER.iter()) {
                let lo = old.to_lowercase();
                let [r, g, b] = rgb_of(old);
                let hexform = format!("0x{r:02x}, 0x{g:02x}, 0x{b:02x}");
                if low.contains(&format!("#{lo}")) || low.contains(&format!("0x{lo}")) || low.contains(&hexform) || has_triplet(line, [r, g, b]) {
                    hits.push(format!("{}:{}: {old}: {}", f.strip_prefix(&root).unwrap_or(f).display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(files.len() > 20, "walk found only {} files", files.len());
    assert!(hits.is_empty(), "previous palette literals found:\n{}", hits.join("\n"));
}

#[test]
fn triplet_scan_catches_spaced_and_tight_forms() {
    assert!(has_triplet("Color32::from_rgb(14, 26, 42)", [14, 26, 42]));
    assert!(has_triplet("rgb(14,26,42)", [14, 26, 42]));
    assert!(has_triplet("(14 ,  26,42)", [14, 26, 42]));
    assert!(!has_triplet("(114, 26, 42)", [14, 26, 42]));
    assert!(!has_triplet("(14, 26, 421)", [14, 26, 42]));
}
