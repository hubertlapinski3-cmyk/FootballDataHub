# Data Hub

A pure-Rust football analysis app for the MacBook. One WhoScored match goes in. Out come 39 analysis boards, a player card per player, a written match report and a provenance manifest per board. Season data for the Top 5 leagues (Premier League, La Liga, Bundesliga, Serie A, Ligue 1) powers the scouting comparison, and a separate BVB tab follows Borussia Dortmund across the Bundesliga and Champions League.

Android and iOS are a side project: the same code runs on a phone (Compact layout). Windows follows from the same adaptive layout.

```
crates/
  hub-core/   pipeline: ingest -> enrich -> models -> derive -> boards -> report, catalog, scouting index (CLI `matchhub`)
  hub-app/    egui app: macOS and desktop first, Android NativeActivity as side target
scripts/      macOS bundle, ingest, Mac setup
docs/         spec, platform notes, screenshots
```

## Mac app

Build on a Mac, or download the `Data Hub` bundle and `DataHub.dmg` artifacts from the `macos-app` workflow.

```bash
scripts/build_macos.sh
```

The bundle is universal (Apple silicon and Intel) and ad-hoc signed, not notarised: right-click, Open the first time. Data lives in `~/Library/Application Support/Data Hub`.

Run from source:

```bash
cargo run --release -p hub-app --bin datahub
```

A double-clickable launcher on this Mac, without the universal build and the DMG:

```bash
scripts/install_app.sh                  # build, then install ~/Desktop/Data Hub.app
scripts/install_app.sh --to ~/Documents # somewhere else
scripts/install_app.sh --no-build       # reuse the current target/release/datahub
```

The bundle holds a copy of the binary: re-run the script after a rebuild. It is ad-hoc signed, and nothing is
loaded into launchd, so the app opens when you click it and stays quit when you quit it. Drag it to the Dock to
keep it there.

Layouts follow the window width in points: Compact below 720 (phone, bottom navigation), Regular 720 to 1119, Wide from 1120 (sidebar, two-pane screens, docked inspector). Tested sizes:

| Mac | Native pixels | Default window (points) |
|---|---|---|
| 14-inch MacBook Pro | 3024 x 1964 | 1512 x 982 |
| 16-inch MacBook Pro | 3456 x 2234 | 1728 x 1117 |
| 13-inch MacBook Pro | 2560 x 1600 | 1280 x 800 |
| 15-inch MacBook Pro | 2880 x 1800 | 1440 x 900 |

## League data

Two sources, chosen in Settings > League data:
- Download: the `data-catalog` branch, published nightly by `scripts/daily_pipeline.py` on this Mac (WhoScored blocks GitHub's own runners, so the scrape cannot run there; `ingest-leagues.yml` remains as a manual alternative for a self-hosted runner).
- This Mac: `scripts/mac_ingest_setup.sh` once, then the app runs the ingest with the installed Chrome.

Every Tuesday the app offers a weekly update that fetches the weekend matches (the pull lives on Home). The Champions League is kept apart from league percentiles with its own scouting index and surfaces only in the BVB tab; its entry in `scripts/leagues.json` stays disabled until the season page ids are filled in. Belgian Pro League, Ekstraklasa, Europa League and Conference League are dormant: not offered or ingested, but old cached data still reads.

## Nightly pipeline on this Mac (launchd)

`scripts/daily_pipeline.py` runs the whole ingest on a schedule, in the same data folder the app reads
(`~/Library/Application Support/Data Hub`):

1. `scripts/ingest_leagues.py` per league with the installed Chrome. A league with no raw file yet gets the
   whole-season backfill walk (`--backfill`); the rest only fetch the matches they are missing.
2. `scripts/sofascore_prefetch.py` warms the SofaScore shot maps (x, y, xG, xGOT) for every match whose
   WhoScored page ships no events. One warmed page does every same-origin call, the fixture is resolved from
   the cached team feeds before the search endpoint is asked, and a 403 backs off (30 s, 2 m, 10 m) before
   the match is queued in `state.json` — retried by the next run, counted as *pending* rather than failed
   until the match is three days old.
3. `matchhub ingest` turns the raw files into packets, the catalog and the scouting indexes — incrementally:
   matches that already have a packet are skipped.
4. Publish: `catalog.json`, the scouting indexes, `team_matches.json`, `player_seasons.json`, `matches/` and `rows/` are pushed to
   the orphan `data-catalog` branch (commit only when something changed), which is what the phone downloads.
   Git uses this Mac's existing credentials. `--no-publish` skips it; an empty catalog is never published,
   and a publish failure exits non-zero while leaving the local catalog valid. A league whose fixtures
   discovery returns no match ids at all (WhoScored's bot wall) also fails the run loudly instead of
   passing as a quiet night.

Install the agent (06:00 every day):

```bash
scripts/install_daily_agent.sh                # this checkout, the default data folder
DATAHUB_ROOT="/path/to/Data Hub" scripts/install_daily_agent.sh
launchctl kickstart -k gui/$(id -u)/dev.datahub.pipeline   # run it now
scripts/uninstall_daily_agent.sh              # remove it again
```

Logs live in `~/Library/Logs/DataHub/`: `daily-YYYY-MM-DD.log` (every step, full output),
`summary-YYYY-MM-DD.json` (the per-league table), `history.jsonl` (one line per run), `state.json` (the
shell each league served last) and `launchd.out|err.log`. The run prints, per league, matches fetched,
scheduled (not played yet), failed, the shell the pages served (old `matchCentreData` or the new
`incidents` page), the shots merged from SofaScore and the shot maps still pending. It exits non-zero and raises a macOS notification
when a league fails or starts serving a different shell — the one change that empties boards silently.

The app does not need a restart after a run: it stats `catalog.json` every couple of seconds and reloads
the catalog, the scouting indexes and the match library when it changes.

Run the steps by hand the same way:

```bash
scripts/daily_pipeline.sh --dry-run                 # say what it would do
scripts/daily_pipeline.sh --league pro-league       # one league, all three steps
python3 scripts/daily_pipeline.py --selftest        # the summary parsing
```

## CLI

```bash
cargo run --release -p hub-core -- build --whoscored saved_page.html --out out/
cargo run --release -p hub-core -- build --whoscored 1650630 --out out/
```

Commands: `build`, `train`, `season`, `ingest`, `clips` (big moments out of a full recording, `docs/CLIPS.md`). See `matchhub --help`.

## Screenshots

```bash
SHOT_PRESET=mbp14 cargo run --release -p hub-app --bin screenshot -- /tmp/shots/data /tmp/shots/mbp14
```

Presets: mbp14, mbp16, mbp13, mbp15, win1440 (a maximised window on a 2560 x 1440 monitor). Also THEME (dark | print), SHOT_W, SHOT_H, TEXT_SCALE, BOARDS.

## Windows

`scripts/build_windows.ps1` builds the app and puts it with everything it runs in `dist\DataHub`; with `-Install` it is copied to `%LOCALAPPDATA%\Programs\Data Hub` and added to the Start menu. The `windows-app` workflow does the same on GitHub, opens the real window there and runs the tests. The window opens maximised and the interface size follows it (`layout::auto_scale`: a 2560 x 1440 monitor is enlarged 1.5x; Settings > Interface size overrides it). Data lives in `%APPDATA%\Data Hub`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build_windows.ps1 -Install
```

Or without installing:

```powershell
cargo build --release -p hub-app --bin datahub -p hub-core --bin matchhub
.\target\release\datahub.exe
```

Settings > League data > Fetch on this PC > Set up runs `scripts/windows_ingest_setup.ps1` once (needs Git, Python 3 and Google Chrome); after that the app fetches new matches itself. `scripts/daily_pipeline.py` also runs on Windows with `--root`, `--python`, `--matchhub`, `--log-dir` and `--no-publish` given.

## Android and iOS (side project)

See `docs/PLATFORMS.md`.
