# Data Hub

A pure-Rust football analysis app for the MacBook. One WhoScored match goes in. Out come 39 analysis boards, a player card per player, a written match report and a provenance manifest per board. Season data for seven leagues plus the Champions League, Europa League and Conference League powers the scouting comparison.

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

Layouts follow the window width in points: Compact below 720 (phone, bottom navigation), Regular 720 to 1119, Wide from 1120 (sidebar, two-pane screens, docked inspector). Tested sizes:

| Mac | Native pixels | Default window (points) |
|---|---|---|
| 14-inch MacBook Pro | 3024 x 1964 | 1512 x 982 |
| 16-inch MacBook Pro | 3456 x 2234 | 1728 x 1117 |
| 13-inch MacBook Pro | 2560 x 1600 | 1280 x 800 |
| 15-inch MacBook Pro | 2880 x 1800 | 1440 x 900 |

## League data

Two sources, chosen in Settings > League data:
- Download: the `data-catalog` branch, filled nightly by `ingest-leagues.yml` on a self-hosted runner.
- This Mac: `scripts/mac_ingest_setup.sh` once, then the app runs the ingest with the installed Chrome.

Every Tuesday the app offers a weekly update that fetches the weekend matches. The Champions League, Europa League and Conference League are kept apart from league percentiles, each with its own scouting index. Their entries in `scripts/leagues.json` stay disabled until the season page ids are filled in.

## CLI

```bash
cargo run --release -p hub-core -- build --whoscored saved_page.html --out out/
cargo run --release -p hub-core -- build --whoscored 1650630 --out out/
```

Commands: `build`, `train`, `season`, `ingest`. See `matchhub --help`.

## Screenshots

```bash
SHOT_PRESET=mbp14 cargo run --release -p hub-app --bin screenshot -- /tmp/shots/data /tmp/shots/mbp14
```

Presets: mbp14, mbp16, mbp13, mbp15. Also THEME (dark | print), SHOT_W, SHOT_H, TEXT_SCALE, BOARDS.

## Windows

Not packaged yet. The layout is width-based, the data folder defaults to `%APPDATA%\Data Hub`, and `cargo run -p hub-app --bin datahub` builds on Windows. The Mac-ingest source needs Windows paths for Python and Chrome first.

## Android and iOS (side project)

See `docs/PLATFORMS.md`.
