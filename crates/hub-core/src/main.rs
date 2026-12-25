use anyhow::Result;
use clap::{Parser, Subcommand};
use matchhub::*;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "matchhub", version, about = "Data Hub match analysis pipeline")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Train xG / PSxG / xT / VAEP on StatsBomb Open Data
    Train {
        #[arg(long)]
        sb_root: PathBuf,
        #[arg(long, default_value = "assets/models.json")]
        out: PathBuf,
        /// competition/season pairs, e.g. 43/106 55/43
        #[arg(long, num_args = 1.., default_values = ["43/106", "55/43", "43/3"])]
        seasons: Vec<String>,
    },
    /// Build every board, the report and manifests for one match
    Build {
        /// WhoScored match id, URL, saved .html or .json
        #[arg(long)]
        whoscored: Option<String>,
        /// StatsBomb match id (requires --sb-root)
        #[arg(long)]
        statsbomb: Option<u64>,
        #[arg(long)]
        sb_root: Option<PathBuf>,
        #[arg(long, default_value = "out")]
        out: PathBuf,
        #[arg(long)]
        theme_override: Option<PathBuf>,
        #[arg(long, default_value = ".hub_cache")]
        cache: PathBuf,
        #[arg(long, default_value = ".hub_cache/team_match.jsonl")]
        store: PathBuf,
        #[arg(long)]
        offline: bool,
        #[arg(long)]
        no_png: bool,
        #[arg(long, default_value = "Data Hub")]
        creator: String,
        #[arg(long)]
        models: Option<PathBuf>,
        /// GitHub repo running the scrape-whoscored workflow, e.g. owner/FootballDataHub
        #[arg(long)]
        relay: Option<String>,
        /// Token for triggering the relay (read from env DATAHUB_RELAY_TOKEN; never pass on the command line)
        #[arg(long, default_value = "main")]
        relay_branch: String,
    },
    /// Nightly league ingestion: raw WhoScored files -> match packets, player rows, catalog and scouting index
    Ingest {
        /// folder of raw/<league>/<match_id>.json.gz (written by scripts/ingest_leagues.py)
        #[arg(long, default_value = "work/raw")]
        raw: PathBuf,
        /// the data branch checkout the packets, rows, catalog.json and scout_index.json go to
        #[arg(long, default_value = "work/data")]
        out: PathBuf,
        #[arg(long, default_value = ".hub_cache")]
        cache: PathBuf,
        #[arg(long, default_value = "2026-27")]
        season: String,
        /// one league slug (premier-league, la-liga, bundesliga, serie-a, ligue-1, champions-league); default Top 5 plus Champions League
        #[arg(long)]
        league: Option<String>,
        /// stop after this many newly ingested matches
        #[arg(long)]
        max_matches: Option<usize>,
        #[arg(long)]
        offline: bool,
        /// re-ingest matches that already have a packet
        #[arg(long)]
        force: bool,
        /// minutes a player needs to enter the role percentile pools
        #[arg(long, default_value_t = 270.0)]
        pool_minutes: f32,
    },
    /// Rebuild catalog.json and scout_index.json from the row files of a data checkout
    Catalog {
        #[arg(long, default_value = "work/data")]
        out: PathBuf,
        #[arg(long, default_value = "2026-27")]
        season: String,
        #[arg(long, default_value_t = 270.0)]
        pool_minutes: f32,
    },
    /// Score the models on matches they were not trained on: the season's own packets, or StatsBomb seasons
    Evaluate {
        /// the data checkout; scores its Top 5 packets and puts the result in scout_index.json
        #[arg(long, default_value = "work/data")]
        out: PathBuf,
        #[arg(long, default_value = "2026-27")]
        season: String,
        #[arg(long, default_value_t = 270.0)]
        pool_minutes: f32,
        #[arg(long)]
        models: Option<PathBuf>,
        /// score StatsBomb Open Data instead of --out
        #[arg(long)]
        sb_root: Option<PathBuf>,
        /// competition/season pairs outside the training set
        #[arg(long, num_args = 1.., default_values = ["2/27", "11/27", "9/27", "12/27", "7/27", "55/282"])]
        seasons: Vec<String>,
        /// matches per season, evenly spread over it
        #[arg(long, default_value_t = 80)]
        sample: usize,
        /// store the StatsBomb result as the holdout of this models file
        #[arg(long)]
        write: Option<PathBuf>,
    },
    /// Cut the important moments of a match out of a recording of the whole game
    Clips {
        /// the match packet (packet.json.gz) with the events
        #[arg(long)]
        packet: PathBuf,
        /// the recording: mp4, mkv, mov or ts
        #[arg(long)]
        video: PathBuf,
        #[arg(long, default_value = "clips")]
        out: PathBuf,
        /// vertical, close or wide
        #[arg(long, default_value = "vertical")]
        frame: String,
        /// when each half kicks off in the file, e.g. "12:30, 1:14:05"; read from the clock on the picture when left out
        #[arg(long)]
        kick_offs: Option<String>,
        /// print the list and stop
        #[arg(long)]
        list: bool,
        /// numbers of the list to cut, e.g. 1,3,4; the ticked ones when left out
        #[arg(long, value_delimiter = ',')]
        only: Vec<usize>,
        /// the video/ folder, for the ffmpeg of the recap videos
        #[arg(long)]
        video_dir: Option<PathBuf>,
    },
    /// Fill the competition store from every StatsBomb match of a season
    Season {
        #[arg(long)]
        sb_root: PathBuf,
        #[arg(long)]
        competition: u64,
        #[arg(long)]
        season: u64,
        #[arg(long, default_value = ".hub_cache/team_match.jsonl")]
        store: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Train { sb_root, out, seasons } => {
            let mut ms = vec![];
            let pairs = seasons.clone();
            for cs in seasons {
                let (c, s) = cs.split_once('/').expect("competition/season");
                let metas = sources::statsbomb::ensure_season(&sb_root, c.parse()?, s.parse()?)?;
                for m in metas {
                    let id = m["match_id"].as_u64().unwrap();
                    if sources::statsbomb::ensure_match_files(&sb_root, id).is_err() {
                        continue;
                    }
                    match sources::statsbomb::load(&sb_root, id) {
                        Ok(x) => ms.push(x),
                        Err(e) => eprintln!("skip {id}: {e}"),
                    }
                }
            }
            eprintln!("training on {} matches", ms.len());
            let mut models = ml::Models::train(&ms);
            models.train_seasons = pairs;
            std::fs::write(&out, serde_json::to_string(&models)?)?;
            eprintln!("wrote {}", out.display());
        }
        Cmd::Build { whoscored, statsbomb, sb_root, out, theme_override, cache, store, offline, no_png, creator, models, relay, relay_branch } => {
            let input = match (whoscored, statsbomb) {
                (Some(w), _) => Input::WhoScored(w),
                (None, Some(id)) => Input::StatsBomb(sb_root.expect("--sb-root required"), id),
                _ => anyhow::bail!("pass --whoscored or --statsbomb"),
            };
            let models = match models {
                Some(p) => serde_json::from_str(&std::fs::read_to_string(p)?)?,
                None => embedded_models(),
            };
            let relay = relay.map(|repo| sources::whoscored::Relay { repo, branch: relay_branch, token: std::env::var("DATAHUB_RELAY_TOKEN").ok(), wait_secs: 480 });
            let opts = BuildOptions { cache_dir: cache, online: !offline, overrides: theme_override, creator, store_path: Some(store), logo: None, relay, browser: None, scout: None, board_colors: Default::default(), ppda_variant: Default::default() };
            let t0 = std::time::Instant::now();
            let o = build(&input, &opts, &models, &mut |s, f| eprintln!("[{:>3.0}%] {s}", f * 100.0))?;
            write_output(&o, &out, !no_png)?;
            // the recap video's inputs: every action with its values, and the selection the video reads
            recap::write(&o.m, &o.a, &o.theme, None, &out)?;
            eprintln!("{} v {}: {} boards in {:.1}s -> {}", o.m.teams[0].name, o.m.teams[1].name, o.boards.len(), t0.elapsed().as_secs_f32(), out.display());
            for c in &o.manifest.checks {
                eprintln!("  [{}] {}: {}", if c.ok { "ok" } else { "FAIL" }, c.name, c.detail);
            }
            for f in &o.manifest.fallbacks {
                eprintln!("  fallback: {f}");
            }
            for d in &o.theme.decisions {
                eprintln!("  theme: {d}");
            }
        }
        Cmd::Ingest { raw, out, cache, season, league, max_matches, offline, force, pool_minutes } => {
            let league = match league {
                Some(s) => Some(catalog::League::from_slug(&s).ok_or_else(|| anyhow::anyhow!("unknown league {s}"))?),
                None => None,
            };
            let opts = ingest::IngestOptions { raw_dir: raw, out_dir: out.clone(), cache_dir: cache, season: season.clone(), league, max_matches, online: !offline, force, pool_minutes };
            let rep = ingest::ingest(&opts, &mut |s| eprintln!("ingest {s}"))?;
            eprintln!("ingested {} new, {} already done, {} failed", rep.processed, rep.skipped, rep.failed.len());
            if rep.rebuilt > 0 {
                eprintln!("rebuilt {} row files with new figures", rep.rebuilt);
            }
            for (id, e) in &rep.failed {
                eprintln!("  failed {id}: {e}");
            }
            let (c, i) = ingest::finalize(&out, &season, pool_minutes)?;
            eprintln!("catalog: {} matches in {} leagues; scout index: {} players", c.total_matches(), c.leagues.iter().filter(|l| !l.matches.is_empty()).count(), i.players.len());
            // a run that processed nothing and failed everything is a failure the workflow should show
            if rep.processed == 0 && !rep.failed.is_empty() {
                anyhow::bail!("every new match failed");
            }
        }
        Cmd::Catalog { out, season, pool_minutes } => {
            let (c, i) = ingest::finalize(&out, &season, pool_minutes)?;
            eprintln!("catalog: {} matches; scout index: {} players", c.total_matches(), i.players.len());
        }
        Cmd::Evaluate { out, season, pool_minutes, models, sb_root, seasons, sample, write } => {
            let load_models = |p: &PathBuf| -> Result<ml::Models> { Ok(serde_json::from_str(&std::fs::read_to_string(p)?)?) };
            let mut m = match models.as_ref().or(write.as_ref()) {
                Some(p) => load_models(p)?,
                None => embedded_models(),
            };
            let Some(root) = sb_root else {
                println!("{}", ml::eval::table(&ingest::evaluate(&out, &season, &m)?));
                ingest::finalize(&out, &season, pool_minutes)?;
                return Ok(());
            };
            let mut list: Vec<(String, u64)> = vec![];
            for cs in &seasons {
                anyhow::ensure!(!m.train_seasons.contains(cs), "{cs} is in the training set, so it is no holdout");
                let (c, s) = cs.split_once('/').ok_or_else(|| anyhow::anyhow!("expected competition/season, got {cs}"))?;
                let mut metas = sources::statsbomb::ensure_season(&root, c.parse()?, s.parse()?)?;
                metas.sort_by_key(|x| (x["match_date"].as_str().unwrap_or("").to_string(), x["match_id"].as_u64()));
                let take = sample.min(metas.len());
                for i in 0..take {
                    let x = &metas[i * metas.len() / take];
                    let name = format!("{} {}", x["competition"]["competition_name"].as_str().unwrap_or(cs), x["season"]["season_name"].as_str().unwrap_or(""));
                    list.push((name, x["match_id"].as_u64().unwrap_or_default()));
                }
            }
            let e = ml::eval::run(&m, "StatsBomb Open Data, seasons outside the training set", list.len(), |i| {
                let (name, id) = &list[i];
                match sources::statsbomb::ensure_match_files(&root, *id).and_then(|_| sources::statsbomb::load(&root, *id)) {
                    Ok(x) => Some((name.clone(), x)),
                    Err(e) => {
                        eprintln!("skip {id}: {e:#}");
                        None
                    }
                }
            });
            println!("{}", ml::eval::table(&e));
            if let Some(p) = write {
                m.holdout = Some(e);
                std::fs::write(&p, serde_json::to_string(&m)?)?;
                eprintln!("wrote {}", p.display());
            }
        }
        Cmd::Clips { packet, video, out, frame, kick_offs, list, only, video_dir } => {
            use clips::cut;
            let frame = match frame.as_str() {
                "vertical" => cut::Frame::Vertical,
                "close" => cut::Frame::Close,
                "wide" => cut::Frame::Wide,
                x => anyhow::bail!("unknown frame {x}: vertical, close or wide"),
            };
            let (m, found) = clips::from_packet(&packet)?;
            let t = cut::Tools::find(video_dir.as_deref()).ok_or_else(|| anyhow::anyhow!("ffmpeg and ffprobe are not on PATH"))?;
            let p = t.probe(&video)?;
            let say = |s: &str, f: f32| {
                eprint!("\r[{:>3.0}%] {s:<70}", f * 100.0);
                true
            };
            let sync = match kick_offs {
                Some(k) => clips::clock::MatchClock::from_kick_offs(&cut::parse_times(&k)?),
                None => cut::sync(&t, &video, &p, &say)?.ok_or_else(|| anyhow::anyhow!("no match clock could be read on the picture: pass --kick-offs"))?,
            };
            eprintln!();
            let spots = cut::place(&found, &sync, &p);
            for (i, s) in spots.iter().enumerate() {
                let at = s.at.map_or("not in the file".to_string(), |t| format!("{}:{:02}:{:04.1}", t as u32 / 3600, t as u32 / 60 % 60, t % 60.0));
                println!("{} {:>2}. {:>4.1}/10 {:>6} {at:>15}  {} ({})", if s.m.pick { "*" } else { " " }, i + 1, s.m.mark, s.m.minute, s.m.title[0], s.m.why);
            }
            for l in &found.left_out {
                println!("left out: {l}");
            }
            if list {
                return Ok(());
            }
            let chosen: Vec<cut::Spot> = spots.into_iter().enumerate().filter(|(i, s)| if only.is_empty() { s.m.pick } else { only.contains(&(i + 1)) }).map(|x| x.1).collect();
            let r = cut::cut(&t, &video, &p, &m, &chosen, frame, &out, &say)?;
            eprintln!();
            for c in &r.clips {
                println!("{} {:.1}s {}", c.file.display(), c.secs, if c.problems.is_empty() { "ok".into() } else { c.problems.join("; ") });
            }
        }
        Cmd::Season { sb_root, competition, season, store } => {
            let models = embedded_models();
            let metas = sources::statsbomb::ensure_season(&sb_root, competition, season)?;
            for meta in metas {
                let id = meta["match_id"].as_u64().unwrap();
                sources::statsbomb::ensure_match_files(&sb_root, id)?;
                let mut m = sources::statsbomb::load(&sb_root, id)?;
                let v = models.apply(&mut m);
                let a = derive::metrics::analyse(&m, v, sim::simulate(&m, 2000), sim::live_curve(&m, 5.0));
                store::upsert(&store, &store::rows_for(&m, &a))?;
                eprintln!("stored {} v {}", m.teams[0].name, m.teams[1].name);
            }
        }
    }
    Ok(())
}
