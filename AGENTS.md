# Agent notes: Data Hub

This is a **Rust workspace**. Primary target: the MacBook app (macOS desktop). Android is a side project, iOS planned (`docs/PLATFORMS.md`). Layouts adapt by window width: Compact <720 pt (phone), Regular 720-1119, Wide >=1120 (`crates/hub-app/src/layout.rs`). A new screen needs a Wide variant using `layout::columns` and `App::in_column`; check it with `SHOT_PRESET=mbp14|mbp16|mbp13|mbp15` and in Compact (`SHOT_W=412`). There is no Gradle, Kotlin or Jetpack Compose: do not look for `Theme.kt`, `build.gradle`,
`./gradlew` or Compose Previews. The only Java is one WebView helper (`WebSession.java`) that a script
compiles to DEX.

## Architecture

| Path | What it is |
|---|---|
| `crates/hub-core` | Pipeline and CLI (`matchhub`): ingest (WhoScored, StatsBomb) → enrich (FotMob, SofaScore, Reep ages) → models (xG, PSxG, xT, VAEP) → derive → boards (SVG + vector scene JSON) → report |
| `crates/hub-core/src/net.rs` | HTTP: `ureq` + rustls (ring) + webpki roots, gzip and brotli, browser headers, redirects, one retry on 502-504, classified status text. No OpenSSL |
| `crates/hub-core/src/scrape.rs` | All page parsing and error wording, free of I/O: `classify`, `json_blobs`, `tables`, `MatchLink`, `ScrapeError` |
| `crates/hub-core/src/cancel.rs` | Process-wide cancel flag, checked between steps and by the cancellable fetch |
| `crates/hub-core/tests/scrape.rs`, `tests/fixtures/` | Parser, link and HTTP tests against saved pages and a local server |
| `crates/hub-app/android/dev/datahub/WebSession.java` | One `WebView` that stays open for a whole job: opens an address, runs a script, shows itself to the person. Decides nothing. Built to DEX by `scripts/build_webview_dex.sh` and loaded over JNI (`android_bridge::WebPage`) |
| `crates/hub-core/src/harvest.rs`, `tests/harvest.rs` | The phone's season fetch behind the `Page` trait (what a browser page can do), free of the platform: fixtures from the month feed, matches newest first, browser checks, desktop-site fallback, when to stop |
| `crates/hub-app/src/phone_ingest.rs`, `tests/phone.rs` | The Android fetch job: `harvest` plus packet, rows and catalog of each match in the pause between two pages, into `<data>/ingest/` |
| `scripts/android_e2e/`, `.github/workflows/android-e2e.yml` | The app on an emulator against a stand-in for WhoScored (`DATAHUB_SITE` at compile time); started by hand it also photographs the real site |
| `crates/hub-core/src/catalog.rs` | League catalog and scouting index: `League`, `ScoutRole`, `METRICS`, `Catalog`, `ScoutIndex`, per-match rows, index builder (per-90, role percentiles), match packets, `CatalogStore` cache and `Remote` (raw.githubusercontent.com with a token) |
| `crates/hub-core/src/ingest.rs`, `scripts/ingest_leagues.py`, `scripts/leagues.json` | Nightly ingest: raw WhoScored files -> packets, rows, `catalog.json`, `scout_index.json` (`matchhub ingest`); the Python step fetches raw files |
| `.github/workflows/ingest-leagues.yml` | Manual ingest alternative for a self-hosted runner (WhoScored blocks GitHub's runners — verified 2026-12-21); the nightly route is `scripts/daily_pipeline.py` on the Mac, which publishes to the `data-catalog` branch |
| `crates/hub-core/src/render/scout.rs` | Season player card of one scouting-index row (percentile ring by role, average position) |
| `crates/hub-core/src/player_table.rs`, `hub-app/src/screens/player_stats.rs` | Totals and per-90 figures of every player per competition (`player_seasons.json`, written by `ingest::finalize`), Tables > Players and Charts. Revision 1 row files get the new counts from their packet through `ingest::top_up`, without analysis or download |
| `crates/hub-core/src/tables.rs`, `render/team.rs`, `catalog::TeamMatchRow` | League tables, team seasons and season profiles from `team_matches.json` (written by `matchhub ingest`, one row per team per match); `render/team.rs` draws a club's aggregate boards |
| `crates/hub-core/src/definitions.rs`, `sources/opta_ids.rs`, `render/pdf.rs`, `crests.rs` | Vendored metric definitions; Opta event and qualifier IDs the WhoScored parser reads first; one-page PDF export; crest keys through the entity resolver |
| `crates/hub-core/src/portraits.rs`, `crates/hub-app/src/portrait_fetch.rs` | Player portraits: matching, polite download, `<data>/portraits/index.json` (read by the recap videos too) and the look the 3D figures take from them; the background job and its Settings card. Never commit a picture |
| `crates/hub-app/src/screens/tables.rs`, `crest_fetch.rs` | Table, Team and Compare Season screens; the crest job (native Rust download, `matchhub::crests::fetch_all`; runs by itself once per start and per new catalog when `App::auto_crests` is set, and from Settings) |
| `crates/hub-app/src/data.rs`, `screens/scout.rs` | Cached catalog and index, background refresh, league pills, catalog match cards, league scout leaderboard and season card |
| `crates/hub-core/src/recap.rs`, `crates/hub-app/src/recap_video.rs`, `video/`, `.agents/skills/matchday-recap-toons` | Matchday recap videos: `recap::write` puts `actions.json` and `recap_input.json` (key actions with how each shot was struck and where it went, player of the match, template copy) beside every built match; the hub's Recap video card runs `npx remotion render` in `video/` (Windows: `npx.cmd`, no console window, Chrome or Edge found by path) into `<data>/videos/`. Build-up on a tactics board, finishes in 3D (`video/src/stage`), sounds synthesised by `video/tools/make_sounds.py`; bodies and kits are cloth made by `video/tools/blender/body.py`, read `video/tools/blender/RULES.md` before changing a figure |
| `crates/hub-core/src/clips/`, `crates/hub-app/src/match_clips.rs`, `docs/CLIPS.md` | Match clips: picks the big moments from the events, reads the match clock on the user's own recording and cuts vertical clips. Everything must run on the cut-down ffmpeg of `@remotion/compositor-*` (test with `DATAHUB_FFMPEG` set to that folder) |
| `crates/hub-core/src/creator.rs`, `crates/hub-app/src/screens/creator.rs`, `video/src/creator` | The action creator: `creator::simulate` turns a drawn move into one 30 per second track per player and for the ball (the board preview and the 3D video play the same ones), `creator::props` writes a `RecapInput` with `created` for the `Created` and `CreatedWide` compositions. Moves are saved in `<data>/creations`, characters come from `<data>/characters.json`. After a change of `props` regenerate `video/examples/created-input.json`: `cargo test -p hub-core --test creator example_input -- --ignored` |
| `crates/hub-app/src/screens/stats_board.rs`, `stats_data.rs` | The stats board of the match hub. `stats_data` turns the match and `analysis.json` into a list of `View`s on the worker of `hub_load` (a new board of the report needs a view there); `stats_board` draws them, with the panel, the time line and the keys (space, up, down). `SHOT_ONLY_HUB=1 SHOT_STATS=1` shoots every view, `SHOT_STATS=xg,shots` some |
| `crates/hub-core/src/render/portrait.rs` | Reflows the 1600 px landscape boards into a 640 px phone column. Both are saved: `<board>.wide.scene.json` (landscape, drawn from 720 pt up) and `<board>.scene.json` (phone, Compact); `App::scene_path` picks. Player cards have only the second |
| `crates/hub-core/data/reep_players.tsv.gz` | Trimmed Reep player register (CC0), rebuilt by `scripts/trim_reep.py` |
| `crates/hub-app` | egui app: Android `NativeActivity` (`android_main` in `src/lib.rs`, built with `cargo apk`) and desktop (`src/main.rs`) from one codebase |
| `crates/hub-app/src/style.rs` | **Design tokens and shared widgets.** Screens take colours, type and components only from here |
| `crates/hub-app/src/android_bridge.rs` | JNI helpers (raw `jni-sys`) for system font scale, keyboard inset and gesture exclusion; no-ops off Android |
| `crates/hub-app/src/scene.rs` | Native painter for board scenes: tooltips, legend toggles, motion |
| `crates/hub-app/src/replay.rs`, `stage3d.rs`, `screens/goals.rs` | Goal replays: `replay::plays` bakes goals and big chances from the event chain into 30 fps tracks; `stage3d` draws them with OpenGL 3.3 (own buffer inside an egui paint callback); `goals.rs` is the page. Headless screenshots have no GL and show the view from above: check the 3D picture with `xvfb-run -a -s "-screen 0 1700x1000x24" cargo run --release --example live -- <data> <out> 0:stand:0.3 1:goal:0.9` |
| `crates/hub-app/src/screens/designer.rs`, `figure3d.rs`, `crates/hub-core/src/characters.rs`, `video/src/stage/styles.json`, `haircuts.ts`, `bake.ts` | Character designer. `styles.json` lists the 50 haircuts and 10 beards for the app and the videos; `characters.rs` reads and writes `<data>/characters.json` (`look` is the `Look` of `video/src/recap/types.ts`) and `apply` dresses real players in a recap. The live figure uses meshes and shaders taken from the video engine: after changing a haircut, beard, headband, face or the light in `video/src/stage`, run `node tools/bake_designer.mjs` in `video/` (about a minute, with the small pictures longer) and commit `crates/hub-app/assets/designer/`. Look at it with `xvfb-run -a -s "-screen 0 1700x1000x24" cargo run --example live -- <data> <out> 0:face:0 0:body:2` (`LIVE_SIZE=412x915`, `LIVE_FLAT=1`) |
| `crates/hub-app/src/screens/home.rs`, `search.rs` | Computer dashboard and match list; Ctrl/Cmd K search. Ctrl/Cmd 1 to 9, then 0, open the menu lines |
| `crates/hub-app/src/screens/` | Screens: `browse.rs` (home, matches, hub, report, players, compare, settings), `bvb.rs` (Borussia Dortmund tab), `hub.rs`, `tables.rs`, `scout.rs`, `fantasy.rs`, `upcoming.rs`, `viewer.rs` (board viewer), `mod.rs` (shared pieces) |
| `crates/hub-app/src/bin/screenshot.rs` | Headless screenshot harness: runs the real `App` without a GPU and rasterises in software |
| `DESIGN.md` | Black / Lime design system (one dark theme, tokens, Visuals mapping, contrast, type, Top 5 scope, BVB tab). Read it before any UI change |
| `.github/workflows/android-apk.yml` | CI: tests, then `cargo apk build` → `DataHub-apk` artifact |
| `.github/workflows/scrape-whoscored.yml` | WhoScored scrape relay (currently blocked by Cloudflare on GitHub runners) |

## Scraping

Supported inputs on Home (`scrape::MatchLink::parse`), all WhoScored:

| Input | Example |
|---|---|
| Match id | `2029131` |
| Any language host, any page type | `https://fr.whoscored.com/matches/2029131/live/europe-champions-league-2026-2027-arsenal-borussia-dortmund` (also `/show/`, `/matchreport/`, `/preview/`, `/Matches/2029131/Live`, an `/en/` path, no scheme) |
| Saved page or data | a `.html` page, the extracted `.json`, or a `.json.gz` placed in the app's `import` folder |

Load order in `sources::whoscored::load`: saved file, local cache, GitHub relay read, direct HTTP
(`net::get_page_cancellable`, host kept from the link), then if the answer was a bot wall
(`ScrapeError::Blocked`): the built-in browser (Android `WebView`, `Browser` in `BuildOptions`), then
the relay workflow (needs a token). The job runs on a worker thread (`library::spawn_build`), writes
`BuildState` (step, detail, fraction), and the Cancel button calls `matchhub::cancel::request()`. Errors
reach Home as a banner with Retry.

Why a browser fallback: WhoScored sits behind Cloudflare, which answers plain HTTP and GitHub's runners with
a JavaScript challenge (HTTP 403). A real engine on the phone's own connection passes it.
`android_bridge::WebPage` loads `dev.datahub.WebSession` from `assets/webview.dex` with
`InMemoryDexClassLoader` (API 26+) because a native thread cannot implement `Runnable`. The committed
`.dex` is an empty placeholder; `scripts/build_webview_dex.sh` (javac + the SDK's `d8`, run by the
Android workflows) fills it. Without it the app says the built-in browser is not part of the build.

Android fetches seasons by itself (`hub_app::phone()`; `pretend_phone(true)` or `SHOT_PHONE=1` shows its screens on
a computer): the card on Home and in Settings runs `phone_ingest`. No Python, token or data branch is involved, and
the data mode is always `mac` (= the local ingest folder). The Android version has no recap videos, match clips,
action creator or character designer (`Screen::computer_only`); the desktop app keeps them. A run opens one page at a time
with two seconds between them, reads a finished month's fixtures once (`ingest/feeds/`), stops at the first refusal, and
shows the page to the person when a check lasts longer than twelve seconds. It needs the app in the foreground.

Rules for new sources: put parsing and messages in `scrape.rs` or `sources/`, never in the app crate;
add a fixture under `crates/hub-core/tests/fixtures/` and a test in `tests/scrape.rs`; send the
request through `net`, and never retry a 403 or 429.

## External feeds (batch 2)

| Path | What it is |
|---|---|
| `scripts/build_entity_map.py`, `scripts/data/entity_*.tsv.gz`, `club_aliases.tsv`, `crates/hub-core/src/entities.rs` | Offline Reep entity map and the single resolver (`entities()`) every CSV or JSON feed goes through |
| `crates/hub-core/src/sources/football_data.rs`, `crates/hub-app/src/history_fetch.rs` | football-data.co.uk importer (allowlist columns, season code and date floor 2000) and the Settings job |
| `sources/espn.rs`, `sources/fpl.rs`, `feeds.rs`, `crates/hub-app/src/screens/upcoming.rs` | ESPN fixtures and standings notes, FPL difficulty and availability, the user-triggered pull and the Upcoming fixtures card |
| `crates/hub-core/tests/{football_data,feeds,metric_reference,guardrails}.rs` | Offline tests: importer, feeds, metric definitions (PPDA variants, field tilt, xT, progressive), no-odds and 2000 floor scans |

| `crates/hub-core/src/fantasy.rs`, `crates/hub-app/src/screens/fantasy.rs`, `tests/fantasy.rs` | Bundesliga Fantasy Manager 2026/27: point matrix, scorer, buy score, Stars, squad rules, Auto-11, and the Fantasy screen |
| `crates/hub-core/data/fantasy/`, `src/fantasy_official.rs`, `src/fantasy_model.rs`, `crates/hub-app/src/screens/{fantasy_plan,fantasy_views}.rs`, `tests/fantasy_official.rs`, `crates/hub-app/tests/fantasy_ui.rs` | The dated official price snapshot (CSV read in the official app, all 566 players, and their own pages: `fantasy-player-details-`, `fantasy-matchday-points-`), the person's team sheet (JSON) and the DFL fixtures; parser, name matching with a report (`fantasy_match_report.txt` beside `fantasy.json`), merge over the WhoScored players; the forecast per match and its calibration. A new snapshot: add `fantasy-prices-YYYY-MM-DD.csv` (and `fantasy-team-YYYY-MM-DD.json`), point `PRICES` and `TEAM` at them, or drop both into the import folder. Where match data and the official list differ on club or position the official one counts, with a line in the report. A club that is not known stays empty: outside the limit of three, tagged `CLUB ?`. `crowded_clubs` raises an alarm and blocks the plan when a club has over 40 players or 6 goalkeepers. It is never a feed and goes stale at the team sheet's deadline. Look at it with `SHOT_FANTASY=1` |

Invariants: nothing before 2000-01-01, no betting or odds data anywhere. No live network access to these hosts from the cloud sandbox: every feed is tested with fixtures.

## League data (Top 5 leagues)

Premier League, La Liga, Bundesliga, Serie A and Ligue 1 are the app-facing scope (`League::TOP5`,
`League::ALL` is the same five). Belgian Pro League and Ekstraklasa are dormant: variants, slugs and
parsers stay so cached catalogs/history still read, but they are not offered in pills/filters/tables,
not ingested (`scripts/leagues.json` disables them) and not pulled weekly. The desktop app
never scrapes these itself (scripts do, or `local_ingest`), the Android app does, and neither bundles raw matches.

1. The nightly route is `scripts/daily_pipeline.py` on the Mac (launchd, 06:00): `scripts/ingest_leagues.py`
   saves raw WhoScored match data per league, `matchhub ingest` turns it into packets
   (`matches/<league>/<id>.json.gz`, the parsed `Match` with enrichment, about 70 KB), per-player rows
   (`rows/`), `catalog.json` and `scout_index.json`, and the pipeline's publish step pushes those files to
   GitHub. WhoScored blocks GitHub's own runners (verified 2026-12-21: discovery returned zero match ids),
   so `ingest-leagues.yml` is only a manual alternative for a self-hosted runner (labels `self-hosted`,
   `whoscored`). Discovery returning zero match ids for a league fails the fetch loudly (exit 4) — that is
   the bot wall, never a quiet day; ids found but all already cached stays a success.
2. Everything is pushed to the orphan branch `data-catalog` (not a release: a release holds at most 1000 assets,
   a season has about 2700 matches). The app reads the branch over HTTPS (`Remote`); the token of
   Settings > Scrape relay is only needed while the repository is private. Publishing refuses an empty
   catalog, so a bad night can never wipe the phone's data.
3. The app caches both files under `<data>/catalog/`, refreshes them in the background when older than 6 hours,
   and downloads one packet when a match is opened (`Source::Packet`), then builds its boards offline.
   `library::set_scout` hands the index to every build: player cards rank against the season role pool.
4. `scripts/leagues.json` (embedded into hub-core as `matchhub::leagues`, so the app reads season/enabled leagues without a scripts folder) holds the tournament pages (region, tournament and, where known, season and stage ids).
   The slugs must stay those of `League::slug` (`pro-league`, not `belgian-pro-league`): they name the raw and
   packet folders. Discovery and fetching have not been run against the live site from this sandbox.
5. Test fixture: `crates/hub-core/tests/fixtures/scout/` (synthetic clubs and players, one real packet). Regenerate
   with `cargo test -p hub-core --test scout regenerate_fixture -- --ignored` after changing `METRICS`.
6. Percentiles rank `est`, not `m`: each figure is pulled towards the role average by the weight in
   `ScoutIndex::prior_minutes`, which `catalog::prior_for` measures from the season's own match-to-match spread.
   `m` stays the plain season figure and is what the app prints. Leagues are not adjusted for strength: domestic
   matches alone hold no evidence for it, so do not add a factor without a source.
7. VAEP splits into `derive::metrics::ACTION_FAMILIES`; every valued event belongs to one family and the families add
   up to the total. A row file older than `ingest::ROWS_REV` is rebuilt from its packet on the next ingest (no
   download); bump `ROWS_REV` when rows gain a figure. Player form (`ScoutPlayerRow::form`) is rebuilt from the match
   rows every time, so it covers the whole season and needs no snapshots.

## Model evaluation

- `ml/eval.rs` scores xG, PSxG and VAEP against outcomes by competition and role, and tests on held-out matches
  whether a correction per group would help. `matchhub evaluate --sb-root <dir> --write crates/hub-core/assets/models.json`
  stores the holdout inside the models file (run it after every `train`); `matchhub evaluate --out <data checkout>`
  scores the season's own WhoScored packets into `model_eval.json` and `scout_index.json`. The daily pipeline runs the
  second one. Both reach the provenance manifest.
- Holdout of models 1.0.0 (405 matches: 2015/16 of the five leagues, Euro 2024): no correction by league or role gave
  a reliable gain, so none is applied. The Bundesliga part is small (34 matches, every one with Leverkusen: all StatsBomb has published).

## macOS app, weekly update and the Champions League

- The desktop binary (`datahub`) is the Mac app. `scripts/build_macos.sh` (run on a Mac, or by `macos-app.yml` on
  a macOS runner) makes `Data Hub.app` (Apple silicon + Intel, ad-hoc signed, not notarised: right-click > Open
  the first time) and `DataHub.dmg`; the ingest scripts travel inside the bundle (`Contents/Resources/scripts`).
  On a Mac the data folder is `~/Library/Application Support/Data Hub`. The window is a phone column centred at
  560 pt (`DESKTOP_COLUMN`). This sandbox cannot build or run the Mac bundle: only CI or a Mac can.
- Two sources (Settings > League data, `prefs.data_mode`): `download` reads the `data-catalog` branch
  (`<data>/catalog/`); `mac` runs the ingest on the Mac (`local_ingest.rs`: `scripts/ingest_leagues.py` with the
  installed Chrome, then `matchhub::ingest` in-process, writing the data-branch layout under `<data>/ingest/`).
  The two never mix: each has its own store. One-time setup for the Mac source: `scripts/mac_ingest_setup.sh`.
- Weekly update (`catalog::weekly`, `data.rs`): due once per week from Tuesday (`is_due`), offered on Home. It
  refreshes the catalog, then fetches the packets of matches played since two days before the last update that
  are not on the device; league matches and Champions League matches are counted apart.
- The Champions League is `League::ChampionsLeague`: in `League::COMPETITIONS` (catalogued) but not in
  `League::ALL`/`TOP5`. It surfaces only in the BVB tab (Dortmund's matches, fixtures, xPts context and
  squad), never as a general league offering. `LeagueFilter::All` and `Top5` never include it;
  `build_index` leaves its rows out and its own scouting index is built apart (lower minute floors).
  Europa League and Conference League are dormant like Pro League/Ekstraklasa. The Champions League
  entry in `scripts/leagues.json` is `enabled: false` until the 2026-27 WhoScored page is filled in.
- The BVB tab (`screens/bvb.rs`, `Screen::Bvb`) is a first-class nav destination (Compact bottom pill
  and Wide sidebar) built only from existing data: catalog matches, team rows, scout index, ESPN
  fixtures. xPts there is Poisson expected points from per-match xG for/against, labelled in the UI.

## Rules

- No hardcoded colours in screens: add a token to `style.rs` and document it in `DESIGN.md`.
- Every font goes through `head/bold/semi/body` (app chrome, follows the text size) or `board_font`
  (boards, fixed). Digits are tabular because the bundled Inter files (`DataHubText-*`) have `tnum` frozen in; headings use `head` (Playfair Display), figures `fig`.
- Touch targets are 48dp. Rows of frames (chips, cards) must be chunked by width, not put in
  `horizontal_wrapped`: egui cannot measure a frame before placing it, and an overflowing row widens
  the whole screen.
- Long titles truncate (`top_bar`, viewer header) instead of widening the layout.
- `Library::entries` are `Arc<Entry>`: clone the `Arc`, never the summary.
- Android-only code sits behind `#[cfg(target_os = "android")]`; desktop must keep building.

## Commands

```bash
cargo test --workspace
cargo test -p hub-core --test scrape      # scraper parsers, links and the HTTP layer
cargo build -p hub-app
cargo run --release -p hub-app --bin datahub
# headless screenshots of every screen (builds the bundled sample match on first run)
cargo run --release -p hub-app --bin screenshot -- /tmp/shots/data /tmp/shots/out
# variants: theme (dark | print), compact width, text size in percent
THEME=print SHOT_W=320 TEXT_SCALE=150 cargo run --release -p hub-app --bin screenshot -- /tmp/shots/data /tmp/shots/print_320
# whole boards only, for checking board layouts
BOARDS=05_creation_corridors,21_xt_heatmap_home cargo run --release -p hub-app --bin screenshot -- /tmp/shots/data /tmp/shots/boards
```

Delete the data directory after changing `hub-core` rendering: built matches keep their old boards.

There is no Android SDK or NDK in the cloud sandbox, so the APK only builds in CI. The whole app can be type-checked:
`cargo check -p hub-app --lib --target aarch64-linux-android` with `CC_aarch64_linux_android` set to a script that runs
`clang -ffreestanding -isystem <clang's own include> -isystem <folder with stub assert.h, string.h, stdlib.h>`.

## Speed rules

- Nothing that reads files or parses runs on the drawing thread after the start: the hub reads through `HubSlot`, scenes through `SceneCache::soon`, new season data and the library through `App::load_fresh`. Lists worked out from the catalog are kept (`DataState::match_list`, tables, leaderboard), not made every frame.
- Screens name a built match by its place in `lib.entries`. Change that list only through `App::relist`, which moves the open screens, the comparison and the search along.
- `library::REPORT_REV` goes up when a report says something new about the same match: old reports are then built again when opened. `<match>/packet.json.gz` keeps the events beside the report for the hub and the replays.
- `cargo run --release --example perf -- <data>` prints the first frame and the scrolling time of every screen.
