//! The offline entity map: clubs and players across WhoScored, Transfermarkt, Opta, FotMob, SofaScore and Understat ids,
//! and their known aliases, from the Reep register (CC0, https://reep.football). Built by `scripts/build_entity_map.py`.
//!
//! Every external feed (football-data.co.uk, ESPN, the Fantasy Premier League) goes through this resolver before its rows
//! are merged, so one club is one `Club` whatever a feed calls it. Reep has no ESPN or FPL ids: ESPN is matched by name,
//! the FPL by the Opta ids it carries (a team `code` and a player `code` are Opta numeric ids).

use std::collections::HashMap;
use std::io::Read;

static CLUBS: &[u8] = include_bytes!("../../../scripts/data/entity_clubs.tsv.gz");
static PLAYERS: &[u8] = include_bytes!("../../../scripts/data/entity_players.tsv.gz");
static ALIASES: &str = include_str!("../../../scripts/data/club_aliases.tsv");

#[derive(Debug, Clone, Default)]
pub struct Club {
    /// Reep id: the canonical key of the club
    pub reep_id: String,
    pub name: String,
    pub country: String,
    pub transfermarkt: Vec<u32>,
    pub whoscored: Vec<u64>,
    pub opta: Vec<String>,
    pub opta_num: Vec<u32>,
    pub fotmob: Vec<String>,
    pub sofascore: Vec<String>,
    pub understat: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Player {
    pub name: String,
    pub country: String,
    pub transfermarkt: Vec<u64>,
    pub whoscored: Vec<u64>,
    pub opta_num: Vec<u64>,
    pub fotmob: Vec<String>,
}

#[derive(Default)]
pub struct Entities {
    pub clubs: Vec<Club>,
    by_name: HashMap<String, Vec<usize>>,
    /// the same names with their club-type words kept: "Paris FC" is not "Paris"
    by_full: HashMap<String, Vec<usize>>,
    /// curated feed spelling -> club: decides before any name
    curated: HashMap<String, Vec<usize>>,
    by_tm: HashMap<u32, usize>,
    by_ws: HashMap<u64, usize>,
    by_opta_num: HashMap<u32, usize>,
    pub players: Vec<Player>,
    p_by_ws: HashMap<u64, usize>,
    p_by_opta: HashMap<u64, usize>,
    p_by_name: HashMap<String, Vec<usize>>,
}

/// The name of a club as the app prints it. WhoScored shortens three clubs ("Bayern", "RBL", "PSG"); other names pass.
pub fn display_name(name: &str) -> &str {
    match name.trim() {
        "Bayern" | "Bayern München" | "FC Bayern München" | "FC Bayern Munich" => "Bayern Munich",
        "RBL" | "RasenBallsport Leipzig" => "RB Leipzig",
        "PSG" | "Paris SG" | "Paris Saint Germain" => "Paris Saint-Germain",
        _ => name,
    }
}

/// The name of a club written out: "Man City" is Manchester City. `whoscored` is the club's id there, which is certain;
/// without it a name stays as it is.
pub fn full_name(name: &str, whoscored: Option<u64>) -> String {
    let known = whoscored.and_then(|i| entities().club_by_whoscored(i)).map_or("", |c| c.name.as_str());
    match known {
        "Borussia M'gladbach" => return "Borussia Mönchengladbach".into(),
        "Köln" => return "1. FC Köln".into(),
        _ => {}
    }
    let (a, b) = (display_name(name), display_name(known));
    if b.chars().count() > a.chars().count() { b } else { a }.to_string()
}

/// serde: a stored club name, read as `display_name` so files written before it need no rebuild.
pub fn de_name<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s: String = serde::Deserialize::deserialize(d)?;
    Ok(display_name(&s).to_string())
}

/// serde: a list of stored club names.
pub fn de_names<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v: Vec<String> = serde::Deserialize::deserialize(d)?;
    Ok(v.iter().map(|s| display_name(s).to_string()).collect())
}

/// Youth and reserve sides, which Reep lists under their club's own name as well.
fn is_second_side(name: &str) -> bool {
    let k = fold_words(name);
    let w: Vec<&str> = k.split_whitespace().collect();
    w.iter().any(|x| matches!(*x, "under" | "youth" | "reserves") || (x.len() == 3 && x.starts_with('u') && x[1..].chars().all(|c| c.is_ascii_digit())))
        || (w.len() > 1 && matches!(w[w.len() - 1], "ii" | "iii" | "b" | "c"))
}

/// File and match key of a name: folded to ASCII, lowercase, club-type words dropped, hyphen separated.
pub fn key(name: &str) -> String {
    let lower = fold_words(name);
    let drop = ["fc", "cf", "afc", "sc", "ac", "as", "ssc", "sv", "rc", "fk", "ks", "kv", "krc", "club", "de", "the"];
    let words: Vec<&str> = lower.split_whitespace().filter(|w| !drop.contains(w)).collect();
    let words = if words.is_empty() { lower.split_whitespace().collect() } else { words };
    words.join("-")
}

/// `key` with every word kept.
fn full_key(name: &str) -> String {
    fold_words(name).split_whitespace().collect::<Vec<_>>().join("-")
}

/// Lowercase ASCII words of a name, space separated.
fn fold_words(name: &str) -> String {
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
        'ß' => 's',
        c => c,
    };
    name.to_lowercase().chars().map(fold).map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect()
}

fn gunzip(b: &[u8]) -> String {
    let mut s = String::new();
    let _ = flate2::read::GzDecoder::new(b).read_to_string(&mut s);
    s
}

fn nums<T: std::str::FromStr>(s: &str) -> Vec<T> {
    s.split('|').filter_map(|x| x.parse().ok()).collect()
}

fn texts(s: &str) -> Vec<String> {
    s.split('|').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect()
}

impl Entities {
    /// Parses the two tables and the curated aliases. Public so tests can build a small map.
    pub fn parse(clubs_tsv: &str, players_tsv: &str, aliases_tsv: &str) -> Entities {
        let mut e = Entities::default();
        // clubs: rows that share a name and a country are one club (Reep keeps some unmerged): their ids are pooled
        let mut slot: HashMap<(String, String), usize> = HashMap::new();
        let mut alias_names: Vec<Vec<String>> = vec![];
        for line in clubs_tsv.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 11 {
                continue;
            }
            let k = (key(f[1]), f[2].to_string());
            let i = *slot.entry(k).or_insert_with(|| {
                e.clubs.push(Club { reep_id: f[0].to_string(), name: f[1].to_string(), country: f[2].to_string(), ..Default::default() });
                alias_names.push(vec![]);
                e.clubs.len() - 1
            });
            let c = &mut e.clubs[i];
            c.transfermarkt.extend(nums::<u32>(f[3]));
            c.whoscored.extend(nums::<u64>(f[4]));
            c.opta.extend(texts(f[5]));
            c.opta_num.extend(nums::<u32>(f[6]));
            c.fotmob.extend(texts(f[7]));
            c.sofascore.extend(texts(f[8]));
            c.understat.extend(texts(f[9]));
            alias_names[i].extend(texts(f[10]));
        }
        for (i, c) in e.clubs.iter_mut().enumerate() {
            c.transfermarkt.sort_unstable();
            c.transfermarkt.dedup();
            c.whoscored.sort_unstable();
            c.whoscored.dedup();
            for n in std::iter::once(c.name.clone()).chain(alias_names[i].drain(..)) {
                for (k, map) in [(key(&n), &mut e.by_name), (full_key(&n), &mut e.by_full)] {
                    if !k.is_empty() {
                        let v = map.entry(k).or_default();
                        if !v.contains(&i) {
                            v.push(i);
                        }
                    }
                }
            }
            for id in &c.transfermarkt {
                e.by_tm.entry(*id).or_insert(i);
            }
            for id in &c.whoscored {
                e.by_ws.entry(*id).or_insert(i);
            }
            for id in &c.opta_num {
                e.by_opta_num.entry(*id).or_insert(i);
            }
        }
        // curated aliases: a feed's own spelling of a club ("Man United", "Ath Madrid")
        for line in aliases_tsv.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 3 {
                continue;
            }
            let target = e.club_index(f[1], Some(f[2])).filter(|&i| e.clubs[i].country == f[2]);
            if let Some(i) = target {
                let v = e.curated.entry(full_key(f[0])).or_default();
                if !v.contains(&i) {
                    v.push(i);
                }
            }
        }
        for line in players_tsv.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 7 {
                continue;
            }
            let p = Player { name: f[0].to_string(), country: f[1].to_string(), transfermarkt: nums(f[2]), whoscored: nums(f[3]), opta_num: nums(f[4]), fotmob: texts(f[5]) };
            let i = e.players.len();
            for id in &p.whoscored {
                e.p_by_ws.entry(*id).or_insert(i);
            }
            for id in &p.opta_num {
                e.p_by_opta.entry(*id).or_insert(i);
            }
            for n in std::iter::once(p.name.clone()).chain(texts(f[6])) {
                let k = key(&n);
                if !k.is_empty() {
                    e.p_by_name.entry(k).or_default().push(i);
                }
            }
            e.players.push(p);
        }
        e
    }

    /// A club by any of its names; `country` (as Reep names it) settles clubs that share a name. A curated spelling
    /// decides first, then the name as written, then the name without its club-type words. When several clubs still
    /// share it, a first team beats youth and reserve sides, then the one with the most ids (the best known) wins.
    pub fn club(&self, name: &str, country: Option<&str>) -> Option<&Club> {
        self.club_index(name, country).map(|i| &self.clubs[i])
    }
    fn club_index(&self, name: &str, country: Option<&str>) -> Option<usize> {
        let full = full_key(name);
        let in_country = |i: &usize| country.map(|k| self.clubs[*i].country == k).unwrap_or(true);
        if let Some(i) = self.curated.get(&full).and_then(|v| v.iter().copied().find(in_country)) {
            return Some(i);
        }
        let written = self.by_full.get(&full).and_then(|v| self.best(v, country)).filter(|i| in_country(i) && !is_second_side(&self.clubs[*i].name));
        written.or_else(|| self.best(self.by_name.get(&key(name))?, country))
    }
    fn best(&self, c: &[usize], country: Option<&str>) -> Option<usize> {
        let pick = |only_country: bool| {
            c.iter()
                .copied()
                .filter(|&i| !only_country || country.map(|k| self.clubs[i].country == k).unwrap_or(true))
                .max_by_key(|&i| {
                    let c = &self.clubs[i];
                    (!is_second_side(&c.name), !c.transfermarkt.is_empty() as u8 + !c.whoscored.is_empty() as u8, c.transfermarkt.len() + c.whoscored.len(), std::cmp::Reverse(c.transfermarkt.first().copied().unwrap_or(u32::MAX)))
                })
        };
        pick(true).or_else(|| pick(false))
    }
    pub fn club_by_transfermarkt(&self, id: u32) -> Option<&Club> {
        self.by_tm.get(&id).map(|&i| &self.clubs[i])
    }
    pub fn club_by_whoscored(&self, id: u64) -> Option<&Club> {
        self.by_ws.get(&id).map(|&i| &self.clubs[i])
    }
    /// The Opta numeric team id the Fantasy Premier League calls a team `code`.
    pub fn club_by_opta_num(&self, id: u32) -> Option<&Club> {
        self.by_opta_num.get(&id).map(|&i| &self.clubs[i])
    }
    /// The canonical key of a club: its Reep id, or the normalised name when the club is not in the map (so two feeds that
    /// both spell an unknown club the same way still merge).
    pub fn club_key(&self, name: &str, country: Option<&str>) -> String {
        self.club(name, country).map(|c| c.reep_id.clone()).unwrap_or_else(|| format!("name:{}", key(name)))
    }
    pub fn player_by_whoscored(&self, id: u64) -> Option<&Player> {
        self.p_by_ws.get(&id).map(|&i| &self.players[i])
    }
    /// The player with an Opta numeric id: the Fantasy Premier League `code` of a player.
    pub fn player_by_opta_num(&self, id: u64) -> Option<&Player> {
        self.p_by_opta.get(&id).map(|&i| &self.players[i])
    }
    pub fn players_named(&self, name: &str) -> Vec<&Player> {
        self.p_by_name.get(&key(name)).map(|v| v.iter().map(|&i| &self.players[i]).collect()).unwrap_or_default()
    }
}

/// The embedded map, parsed on first use.
pub fn entities() -> &'static Entities {
    static E: std::sync::OnceLock<Entities> = std::sync::OnceLock::new();
    E.get_or_init(|| Entities::parse(&gunzip(CLUBS), &gunzip(PLAYERS), ALIASES))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_fold_and_drop_club_words() {
        assert_eq!(key("Arsenal FC"), "arsenal");
        assert_eq!(key("Real Sociedad de Fútbol"), "real-sociedad-futbol");
        assert_eq!(key("Lech Poznań"), "lech-poznan");
        assert_eq!(key("FC"), "fc");
    }

    #[test]
    fn the_embedded_map_resolves_a_club_across_feeds() {
        let e = entities();
        let ars = e.club("Arsenal", Some("England")).expect("Arsenal");
        assert!(ars.transfermarkt.contains(&11));
        assert!(!ars.whoscored.is_empty(), "WhoScored id");
        // the same club under other names and ids
        assert_eq!(e.club("Arsenal FC", None).unwrap().reep_id, ars.reep_id);
        assert_eq!(e.club_by_transfermarkt(11).unwrap().reep_id, ars.reep_id);
        assert_eq!(e.club_by_whoscored(ars.whoscored[0]).unwrap().reep_id, ars.reep_id);
        assert_eq!(e.club_by_opta_num(3).map(|c| c.reep_id.clone()), Some(ars.reep_id.clone()), "FPL team code 3 is Arsenal's Opta id");
    }

    #[test]
    fn feed_spellings_resolve_to_one_club() {
        let e = entities();
        for (feed, canonical, country, tm) in [("Man United", "Manchester United", "England", 985), ("Man City", "Manchester City", "England", 281), ("Ath Madrid", "Atlético de Madrid", "Spain", 13), ("Leverkusen", "Bayer Leverkusen", "Germany", 15), ("Paris SG", "Paris Saint-Germain", "France", 583), ("QPR", "Queens Park Rangers", "England", 1039), ("Sociedad", "Real Sociedad", "Spain", 681)] {
            let a = e.club(feed, Some(country)).unwrap_or_else(|| panic!("{feed}"));
            let b = e.club(canonical, Some(country)).unwrap_or_else(|| panic!("{canonical}"));
            assert_eq!(a.reep_id, b.reep_id, "{feed} and {canonical}");
            assert!(a.transfermarkt.contains(&tm), "{feed}: {:?}", a.transfermarkt);
        }
        assert_eq!(e.club_key("Nowhere Rovers United", None), "name:nowhere-rovers-united");
    }

    #[test]
    fn clubs_are_written_out() {
        for (feed, id, full) in [("Man City", 167, "Manchester City"), ("Wolves", 161, "Wolverhampton Wanderers"), ("Borussia M.Gladbach", 134, "Borussia Mönchengladbach"), ("RBL", 7614, "RB Leipzig"), ("Bayern", 37, "Bayern Munich"), ("Borussia Dortmund", 44, "Borussia Dortmund")] {
            assert_eq!(full_name(feed, Some(id)), full);
        }
        assert_eq!(full_name("Some Club", None), "Some Club");
    }

    #[test]
    fn whoscored_short_names_reach_the_first_team() {
        let e = entities();
        for (name, country, tm) in [("Bayern", "Germany", 27), ("Bayern Munich", "Germany", 27), ("RBL", "Germany", 23826), ("RB Leipzig", "Germany", 23826), ("Dortmund", "Germany", 16), ("Borussia Dortmund", "Germany", 16), ("PSG", "France", 583), ("Paris Saint-Germain", "France", 583), ("Paris FC", "France", 10004), ("Atletico", "Spain", 13)] {
            for c in [Some(country), None] {
                assert_eq!(e.club(name, c).unwrap_or_else(|| panic!("{name}")).transfermarkt, vec![tm], "{name} {c:?}");
            }
        }
        assert_ne!(e.club_key("Paris FC", Some("France")), e.club_key("PSG", Some("France")), "two clubs of one league table");
    }

    #[test]
    fn display_names_are_the_full_ones() {
        assert_eq!(["Bayern", "RBL", "PSG", "Mainz"].map(display_name), ["Bayern Munich", "RB Leipzig", "Paris Saint-Germain", "Mainz"]);
    }

    #[test]
    fn a_womens_side_never_answers_to_a_mens_club_name() {
        let e = entities();
        let c = e.club("Atlético Madrid", Some("Spain")).unwrap();
        assert!(!c.name.to_lowercase().contains("feminino") && !c.name.contains("(W)"), "{}", c.name);
    }

    #[test]
    fn fantasy_premier_league_codes_reach_whoscored_players() {
        // an FPL player `code` is an Opta numeric id; the map takes it to the WhoScored id the scouting index uses
        let e = entities();
        let with_both = e.players.iter().find(|p| !p.opta_num.is_empty() && !p.whoscored.is_empty()).expect("a player with both ids");
        let via = e.player_by_opta_num(with_both.opta_num[0]).unwrap();
        assert_eq!(via.name, with_both.name);
        assert_eq!(e.player_by_whoscored(with_both.whoscored[0]).unwrap().name, with_both.name);
        assert!(!e.players_named(&with_both.name).is_empty());
    }

    #[test]
    fn small_maps_pool_duplicate_rows_and_apply_curated_aliases() {
        let clubs = "reep_id\tname\tcountry\ttransfermarkt\twhoscored\topta\topta_num\tfotmob\tsofascore\tunderat\taliases\n\
                     rt1\tFoo United\tEngland\t5\t\t\t\t\t\t\tFoo\n\
                     rt2\tFoo United\tEngland\t\t77\t\t9\t\t\t\t\n\
                     rt3\tFoo United\tSpain\t8\t\t\t\t\t\t\t\n";
        let e = Entities::parse(clubs, "name\tcountry\ttransfermarkt\twhoscored\topta_num\tfotmob\taliases\n", "alias\tclub\tcountry\nFU\tFoo United\tEngland\n");
        assert_eq!(e.clubs.len(), 2, "two rows of one name and country are one club");
        let c = e.club("FU", Some("England")).unwrap();
        assert_eq!((c.transfermarkt.clone(), c.whoscored.clone(), c.opta_num.clone()), (vec![5], vec![77], vec![9]));
        assert_eq!(e.club("Foo United", Some("Spain")).unwrap().transfermarkt, vec![8]);
        assert_eq!(e.club_by_opta_num(9).unwrap().reep_id, "rt1");
    }
}
