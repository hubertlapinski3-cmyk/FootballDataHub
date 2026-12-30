//! Nightly league ingestion: raw WhoScored match data -> match packet + player rows -> catalog and scouting index.
//!
//! Working layout (the checkout of the published data branch):
//!
//! ```text
//! raw/<league>/<match_id>.json.gz     WhoScored matchCentreData as scripts/ingest_leagues.py saves it (input)
//! matches/<league>/<match_id>.json.gz match packet: the parsed Match, enrichment included (published)
//! rows/<league>/<match_id>.json       catalog entry + one row per player (published, small)
//! catalog.json, scout_index.json      built from the rows (published)
//! model_eval.json                     the models scored on these matches (`matchhub evaluate`; local, travels inside scout_index.json)
//! ```

use crate::catalog::*;
use crate::model::Match;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RowFile {
    pub entry: CatalogMatch,
    pub rows: Vec<PlayerMatchRow>,
    /// one row per team (older row files have none)
    #[serde(default)]
    pub teams: Vec<TeamMatchRow>,
    /// `ROWS_REV` at the time of writing; older files are rebuilt from their packet, without any download
    #[serde(default)]
    pub rev: u32,
}

/// Bump when the rows gain a figure the season index needs. 1: VAEP by action family.
pub const ROWS_REV: u32 = 1;

#[derive(Debug, Clone)]
pub struct IngestOptions {
    pub raw_dir: PathBuf,
    pub out_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub season: String,
    pub league: Option<League>,
    pub max_matches: Option<usize>,
    pub online: bool,
    pub force: bool,
    pub pool_minutes: f32,
}

#[derive(Debug, Default)]
pub struct IngestReport {
    pub processed: usize,
    pub skipped: usize,
    /// row files of an older layout rebuilt from their packet
    pub rebuilt: usize,
    pub failed: Vec<(String, String)>,
    /// stopped by the caller before every file was looked at
    pub cancelled: bool,
}

fn packet_rel(l: League, id: &str) -> String {
    format!("matches/{}/{id}.json.gz", l.slug())
}

fn rows_path(out: &Path, l: League, id: &str) -> PathBuf {
    out.join("rows").join(l.slug()).join(format!("{id}.json"))
}

/// The packet key of a raw file: `1985677.json.gz` -> `ws-1985677`. Packets and row files are named after
/// the match id the parser gives them, so the skip check has to use the same key or every run rebuilds
/// every packet.
fn packet_key(file_name: &str) -> Option<String> {
    let id = file_name.split('.').next().unwrap_or("");
    if id.is_empty() {
        return None;
    }
    Some(if id.starts_with("ws-") { id.to_string() } else { format!("ws-{id}") })
}

/// Packet, rows and catalog entry for one parsed match. Enrichment happens before the packet is written,
/// so the app builds it offline with the same sources the nightly job saw.
pub fn ingest_match(mut m: Match, league: League, out: &Path, cache: &Path, online: bool) -> Result<RowFile> {
    crate::sources::enrich::enrich(&mut m, cache, online);
    store_match(m, league, out)
}

/// Packet and row file of a match that is as enriched as it will get.
pub fn store_match(mut m: Match, league: League, out: &Path) -> Result<RowFile> {
    crate::reep::fill_ages(&mut m);
    let packet = encode_packet(&m)?;
    let rel = packet_rel(league, &m.id);
    let path = out.join(&rel);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, &packet)?;
    write_rows(&m, catalog_entry(&m, &rel, packet.len() as u64), league, out)
}

/// Analyses a match and writes its row file.
fn write_rows(m: &Match, entry: CatalogMatch, league: League, out: &Path) -> Result<RowFile> {
    // the analysis gets its own copy: models fill expected-goals values in place
    let mut an = m.clone();
    let models = crate::embedded_models();
    let values = models.apply(&mut an);
    let a = crate::derive::metrics::analyse(&an, values, crate::sim::simulate(&an, 2000), crate::sim::live_curve(&an, 5.0));
    let rf = RowFile { entry, rows: match_rows(&an, &a, league), teams: team_rows(&an, &a, league), rev: ROWS_REV };
    let rp = rows_path(out, league, &m.id);
    std::fs::create_dir_all(rp.parent().unwrap())?;
    std::fs::write(&rp, serde_json::to_vec(&rf)?)?;
    Ok(rf)
}

/// Rebuilds a row file written by an older version from the packet next to it, calling `start` first.
/// Ok(false) when it is current.
fn refresh_rows(l: League, key: &str, out: &Path, start: &mut dyn FnMut()) -> Result<bool> {
    #[derive(Deserialize)]
    struct Head {
        entry: CatalogMatch,
        #[serde(default)]
        rev: u32,
    }
    let h: Head = serde_json::from_slice(&std::fs::read(rows_path(out, l, key))?)?;
    if h.rev >= ROWS_REV {
        return Ok(false);
    }
    start();
    write_rows(&read_packet(&out.join(packet_rel(l, key)))?, h.entry, l, out)?;
    Ok(true)
}

fn raw_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "gz" || x == "json").unwrap_or(false)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Processes the raw files of the chosen leagues (Top 5 plus the Champions League by default, the
/// latter for the BVB tab), newest data last, up to `max_matches`
/// new matches in total. Matches already ingested are skipped unless `force` is set.
pub fn ingest(opts: &IngestOptions, progress: &mut dyn FnMut(&str)) -> Result<IngestReport> {
    ingest_while(opts, &mut |s| {
        progress(s);
        true
    })
}

/// `ingest` that stops when `progress` returns false; what is written so far stays and the next run goes on
/// from there. The first run after `ROWS_REV` changes rebuilds every match, so the app needs a way out.
pub fn ingest_while(opts: &IngestOptions, progress: &mut dyn FnMut(&str) -> bool) -> Result<IngestReport> {
    let mut rep = IngestReport::default();
    let leagues: Vec<League> = match opts.league {
        Some(l) => vec![l],
        None => League::TOP5.iter().copied().chain([League::ChampionsLeague]).collect(),
    };
    'outer: for l in leagues {
        for f in raw_files(&opts.raw_dir.join(l.slug())) {
            let Some(key) = f.file_name().and_then(|n| n.to_str()).and_then(packet_key) else { continue };
            if !opts.force && rows_path(&opts.out_dir, l, &key).exists() && opts.out_dir.join(packet_rel(l, &key)).exists() {
                rep.skipped += 1;
                let n = rep.rebuilt + 1;
                let mut go_on = true;
                let res = refresh_rows(l, &key, &opts.out_dir, &mut || go_on = progress(&format!("{} {key} (new figures, match {n})", l.slug())));
                match res {
                    Ok(true) => rep.rebuilt += 1,
                    Ok(false) => {}
                    Err(e) => rep.failed.push((format!("{}/{key}", l.slug()), format!("rebuild rows: {e:#}"))),
                }
                if !go_on {
                    rep.cancelled = true;
                    break 'outer;
                }
                continue;
            }
            if opts.max_matches.map(|n| rep.processed >= n).unwrap_or(false) {
                break 'outer;
            }
            if !progress(&format!("{} {key}", l.slug())) {
                rep.cancelled = true;
                break 'outer;
            }
            let res = crate::sources::whoscored::load(f.to_str().unwrap_or(""), &opts.cache_dir, None, None, &mut |_| {}).and_then(|m| ingest_match(m, l, &opts.out_dir, &opts.cache_dir, opts.online));
            match res {
                Ok(_) => rep.processed += 1,
                Err(e) => rep.failed.push((format!("{}/{key}", l.slug()), format!("{e:#}"))),
            }
        }
    }
    Ok(rep)
}

pub const EVAL_FILE: &str = "model_eval.json";

/// Scores the models on every Top 5 packet of the season. None of these matches trained them, so this is
/// a true holdout on the feed the app shows. Returns the stored result when nothing was added since.
pub fn evaluate(out: &Path, season: &str, models: &crate::ml::Models) -> Result<crate::ml::eval::Evaluation> {
    let files: Vec<(League, PathBuf)> = League::TOP5.iter().flat_map(|l| raw_files(&out.join("matches").join(l.slug())).into_iter().map(move |f| (*l, f))).collect();
    if files.is_empty() {
        anyhow::bail!("no match packets under {}", out.join("matches").display());
    }
    let path = out.join(EVAL_FILE);
    let old: Option<crate::ml::eval::Evaluation> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let data = format!("WhoScored {season}");
    if let Some(o) = old.filter(|o| o.matches == files.len() && o.version == models.version && o.data == data) {
        return Ok(o);
    }
    let e = crate::ml::eval::run(models, &data, files.len(), |i| match read_packet(&files[i].1) {
        Ok(m) => Some((files[i].0.name().to_string(), m)),
        Err(e) => {
            eprintln!("skip {}: {e:#}", files[i].1.display());
            None
        }
    });
    std::fs::write(&path, serde_json::to_vec(&e)?)?;
    Ok(e)
}

/// Rebuilds `catalog.json` and `scout_index.json` from every row file under `out`.
pub fn finalize(out: &Path, season: &str, pool_minutes: f32) -> Result<(Catalog, ScoutIndex)> {
    let mut entries: Vec<(League, CatalogMatch)> = vec![];
    let mut rows: Vec<PlayerMatchRow> = vec![];
    let mut team_rows: Vec<TeamMatchRow> = vec![];
    for l in League::COMPETITIONS {
        let dir = out.join("rows").join(l.slug());
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).collect();
        files.sort();
        for f in files {
            let rf: RowFile = serde_json::from_slice(&std::fs::read(&f)?).with_context(|| format!("read {}", f.display()))?;
            entries.push((l, rf.entry));
            rows.extend(rf.rows);
            team_rows.extend(rf.teams);
        }
    }
    let now = chrono::Utc::now().to_rfc3339();
    let cat = build_catalog(season, &entries, &now);
    let mut idx = build_index(&rows, season, &now, pool_minutes);
    idx.evaluation = std::fs::read(out.join(EVAL_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    std::fs::write(out.join("catalog.json"), serde_json::to_vec(&cat)?)?;
    std::fs::write(out.join("scout_index.json"), serde_json::to_vec(&idx)?)?;
    let mut tm = TeamMatches { version: CATALOG_VERSION, season: season.into(), generated_at: now.clone(), rows: team_rows };
    tm.normalise();
    std::fs::write(out.join("team_matches.json"), serde_json::to_vec(&tm)?)?;
    // each UEFA competition is scouted on its own, with a lower minutes floor (fewer matches)
    for l in [League::ChampionsLeague] {
        let ix = build_competition_index(&rows, l, season, &now, (pool_minutes / 3.0).max(90.0));
        std::fs::write(out.join(format!("scout_index_{}.json", l.slug())), serde_json::to_vec(&ix)?)?;
    }
    Ok((cat, idx))
}

#[cfg(test)]
mod tests {
    use super::packet_key;

    #[test]
    fn raw_file_names_map_to_the_key_packets_use() {
        // the raw folder is named by WhoScored id, the packets by match id ("ws-" + id)
        assert_eq!(packet_key("1985677.json.gz").as_deref(), Some("ws-1985677"));
        assert_eq!(packet_key("ws-1985677.json.gz").as_deref(), Some("ws-1985677"));
        assert_eq!(packet_key(".json.gz"), None);
        assert_eq!(packet_key(""), None);
    }
}
