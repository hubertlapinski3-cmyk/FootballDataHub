# Data Hub UI audit — 13 Dec 2026

Read-only audit of the release build. Nothing in `crates/` was edited for this pass.

## How it was run, and what could not be run

The `peekaboo` MCP asked for is not in this session. The only UI-automation connector available is
`mcp_fm27`, a Football Manager 27 Unity inspector (`fm_status` answers `inspector pipe unavailable`), which
cannot drive this app. On the Mac side the live window has **no accessibility tree** — System Events sees three
window buttons and a static text and nothing else — and `screencapture` is refused ("could not create image
from display"), so pointer-driving and photographing the live window are both impossible here.

The audit therefore used the app's own UI harness, `crates/hub-app/src/bin/screenshot.rs`, which runs the real
`App` UI through egui with the real `screens/` code and real data, at exact window sizes, in light and dark,
and rasterises every frame in software:

```bash
SHOT_PRESET=mbp14   THEME=light ./target/release/screenshot /tmp/shotfix-root /tmp/audit/wide-light-shotfix-root
SHOT_PRESET=mbp14   THEME=dark  ./target/release/screenshot /tmp/shotfix-root /tmp/audit/wide-dark-shotfix-root
SHOT_W=1000 SHOT_H=900  THEME=light ./target/release/screenshot /tmp/shotfix-root /tmp/audit/regular-light-shotfix-root
SHOT_W=1000 SHOT_H=900  THEME=dark  ./target/release/screenshot /tmp/shotfix-root /tmp/audit/regular-dark-shotfix-root
SHOT_W=430  SHOT_H=915  THEME=light ./target/release/screenshot /tmp/shotfix-root /tmp/audit/compact-light-shotfix-root
# same three sizes against the real catalog and the built Inter 3–3 Torino match
SHOT_PRESET=mbp14 / SHOT_W=1000 SHOT_H=900 / SHOT_W=430 SHOT_H=915  ./target/release/screenshot /tmp/hubshot …
```

The live release build was launched from `~/Desktop/Data Hub.app` for the start-up and window-size checks
(1280 × 812, Wide class, 0.56 s from `open` to a window). Window sizes are set through System Events'
`AXSize`; clicking app content is not possible without an AX tree, so **button and card clicks are covered by
the workspace tests** (`cargo test --workspace`, including the build-on-click missing / cached / failed paths),
not by pointer automation. That gap is logged as issue 18 because it is itself a user-facing limitation.

Coverage: 8 passes, 122 curated screens in `docs/audit/`, 282 raw frames in `/tmp/audit/`, 51 screens per
fixture pass (Home, Matches, every league page, hub, viewer, report, players, compare, Scout, Tables, Upcoming,
Fantasy, Settings, onboarding, scraping states) and 16 per real-data pass. Dark passes are pixel-identical to
light (issue 19).

## Issues

| # | Screen | Size | Issue | Severity | Screenshot | Likely file |
|---|---|---|---|---|---|---|
| 1 | Match hub | Compact 430 | The four metric cards print the two values on top of each other: `1.701.73`, `9.188.9` — the numbers are unreadable | P1 | `docs/audit/compact-light-shotfix-root/3_hub.jpg` | `screens/hub.rs` (`hub_metrics`, 22 px value in a ~80 px card) |
| 2 | Match hub | Compact 430 | Header card loses both team names (`side_w` collapses once the 140 px score and up to 230 px chip are reserved); the section chip is then clipped at the card edge | P1 | `docs/audit/compact-light-shotfix-root/3_hub.jpg` | `screens/hub.rs` (`hub_header` width budget) |
| 3 | Match hub | Compact 430 | Rows overflow the window: the 4th metric card and the header chip are painted past the right edge | P1 | `docs/audit/compact-light-shotfix-root/3_hub.jpg` | `screens/hub.rs`, `layout.rs` |
| 4 | Match hub | Compact 430 | Funnel labels collide with the wedge and are cut: "20 Box entr…", "(55…" | P2 | `docs/audit/compact-light-shotfix-root/3_hub.jpg` | `screens/hub.rs` (`funnel`, fixed 46 px label gutter) |
| 5 | Match hub | Regular 1000 | The minute axis (0 · 15 · 30 · HT · 60 · 75 · 90) is painted below the chart card's border | P2 | `docs/audit/regular-light-hubshot/3_hub.jpg` | `screens/hub.rs` (`hub_chart` axis offset vs card padding) |
| 6 | Match hub | Regular 1000 | Away name truncates to "Engla…" although ~90 px of empty space remains before the chip | P2 | `docs/audit/regular-light-shotfix-root/3_hub.jpg` | `screens/hub.rs` (`chip_w` reserve, `fit()`) |
| 7 | Viewer | Compact 430 | The board caption is crossed by a divider rule — text overlaps a line | P2 | `docs/audit/compact-light-hubshot/4_viewer.jpg` | `screens/viewer.rs` (caption drawn before the rule) |
| 8 | Tables (history) | Wide 1512 | A 2024-25 season shows five all-`—` columns (xG, xGA, xGD, PPDA, Tilt%) instead of hiding them | P2 | `docs/audit/wide-light-shotfix-root/27_tables_history.jpg` | `screens/tables.rs` (`history` column set) |
| 9 | Settings | Wide 1512 | Disabled `Fetch` / `Save` buttons are ~1.5:1 on paper — effectively invisible | P2 | `docs/audit/wide-light-shotfix-root/8_settings.jpg` | `style.rs` (`visuals`, disabled widget colours) |
| 10 | Home | Wide 1512 | "Latest built matches" card is 700 px wide and half empty while the left column is 420 px; Upcoming sits alone under it with 250 px of dead space to its right | P2 | `docs/audit/wide-light-shotfix-root/28_home_upcoming.jpg` | `screens/browse.rs` (home two-column split) |
| 11 | Matches | Wide 1512 | 5 of 24 cards truncate the fixture ("Parma Calcio 1913 0-0 F…", "Sunderland 2-2 Nothing…") although a second line would fit | P2 | `docs/audit/wide-light-hubshot/15_matches_leagues.jpg` | `screens/scout.rs` (`remote_card` single-line title) |
| 12 | Fantasy planner | Compact 430 | Scorecard numbers nearly touch (`233 233 160 626`), the `WU H` header is clipped | P2 | `docs/audit/compact-light-shotfix-root/29_fantasy_planner_scorecard.jpg` | `screens/fantasy.rs` (compact scorecard grid) |
| 13 | All screens | All | No accessibility tree: VoiceOver and System Events get only the window buttons, so the app cannot be read or driven by assistive tools | P2 | — | `crates/hub-app/Cargo.toml` (egui `accesskit` feature not enabled) |
| 14 | Screenshot harness | Real catalog | Panics at `team_rows.clone().unwrap()` after 16 shots, so half the preset list is missing against a real catalog | P2 (tooling) | — | `bin/screenshot.rs:321` |
| 15 | Matches / Scout / Tables | Compact 430 | League and role pill strips are clipped at the right edge with no fade or chevron to show they scroll | P3 | `docs/audit/compact-light-shotfix-root/17_players_scout.jpg` | `screens/scout.rs` (`league_strip`) |
| 16 | Tables | Compact 430 | Only Club / MP / W are visible; the horizontal scrollbar is 1 px tall and easy to miss | P3 | `docs/audit/compact-light-shotfix-root/24_league_table.jpg` | `screens/tables.rs` |
| 17 | Matches | Wide 1512 | The search field is 48 px tall and 1080 px wide for a one-word hint, and the league strip wraps with a single orphan pill ("Conference League") | P3 | `docs/audit/wide-light-hubshot/15_matches_leagues.jpg` | `screens/scout.rs` (`search_box`, `league_strip`) |
| 18 | Tables / Settings / Matches | Wide 1512 | The top bar band stops ~30 px short of the window's right edge, unlike the hub's full-width bar | P3 | `docs/audit/wide-light-shotfix-root/27_tables_history.jpg` | `screens/mod.rs` (`top_bar` + padded frame), `layout.rs` |
| 19 | Dark theme | Wide, Regular | `THEME=dark` renders the identical cream palette: the two token sets now resolve to one theme, so there is no dark mode | P3 (intent to confirm) | `docs/audit/wide-dark-shotfix-root/2_home.jpg` | `style.rs` (one Warm Paper set) |
| 20 | Sidebar footer | All | "Last pull Tue 24 Nov" while the catalog already holds 2026-12-13 matches | P3 | `docs/audit/wide-light-hubshot/15_matches_leagues.jpg` | `screens/mod.rs` (footer reads `prefs.last_weekly`) |
| 21 | Tables (history) | Wide 1512 | A single row (Westbrook Athletic) carries a sage tint with no visible reason | P3 | `docs/audit/wide-light-shotfix-root/27_tables_history.jpg` | `screens/tables.rs` (row tint) |
| 22 | Settings | Wide 1512 | The form column is 730 of 1140 px and the top bar is narrower than the column | P3 | `docs/audit/wide-light-shotfix-root/8_settings.jpg` | `screens/settings.rs`, `layout.rs` |

## What passed

- **Empty or zero boards:** none. 3 built matches, 210 board scenes, 68–71 boards each, 0 scenes with fewer
  than two primitives. Every board opened in the viewer draws marks.
- **Crashes and console errors:** none in 282 frames across 8 passes. The only panic is the harness itself
  (issue 14), not the app.
- **Loads:** catalog 196 KB / 974 matches; `summary.json` 0.5 ms; `analysis.json` 68–72 KB, 1 ms; a full
  51-screen pass takes 16.4 s (Wide), 10.0 s (Regular), 5.3 s (Compact) including software rasterisation at 2×;
  the live app opens a window 0.56 s after `open`.
- **Team colours:** the hub shows home blue (#5B87B8) and away red (#B8504E) as the brief asks; no club colour
  is used as text anywhere. Crest fallbacks show a single letter in fixture data only.
- **Contrast:** ink 5.6:1, secondary 4.3:1, muted 3.0:1 on both creams; the sage active pill 6.3:1; the clay
  button 4.6:1; every status colour ≥ 3.5:1 and ≥ 3:1 on its own tint. The one failure is the disabled state
  (issue 9). `cargo test --workspace` still passes, including the 19 palette assertions.
- **Clicks:** unreachable by automation (see above); the paths are green in the test suite, including
  build-on-click for a missing, cached and failing report.
