# Data Hub UI audit — 13 Dec 2026, with the fix pass

Read-only audit of the release build, then the fixes it called for. The audit itself changed no code; the fix
pass touched layout and style only (`screens/`, `layout.rs` use, `style.rs` tokens, plus the screenshot harness).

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
SHOT_PRESET=mbp14        THEME=light ./target/release/screenshot /tmp/shotfix-root /tmp/after/wide-light
SHOT_PRESET=mbp14        THEME=dark  ./target/release/screenshot /tmp/shotfix-root /tmp/after/wide-dark
SHOT_W=1000 SHOT_H=900   THEME=light ./target/release/screenshot /tmp/shotfix-root /tmp/after/regular-light
SHOT_W=1000 SHOT_H=900   THEME=dark  ./target/release/screenshot /tmp/shotfix-root /tmp/after/regular-dark
SHOT_W=430  SHOT_H=915   THEME=light ./target/release/screenshot /tmp/shotfix-root /tmp/after/compact-light
SHOT_W=430  SHOT_H=915   THEME=dark  ./target/release/screenshot /tmp/shotfix-root /tmp/after/compact-dark
# and the real catalog with the built Inter 3–3 Torino match, at all three sizes
```

The live release build was launched from `~/Desktop/Data Hub.app` for the start-up and window-size checks
(1280 × 812, Wide class, 0.56 s from `open` to a window). Window sizes are set through System Events'
`AXSize`; clicking app content is not possible without an AX tree, so **button and card clicks are covered by
the workspace tests** (`cargo test --workspace`, including the build-on-click missing / cached / failed paths),
not by pointer automation. That gap is logged as issue 13 because it is itself a user-facing limitation.

Before screenshots live in docs/audit/before/<size>-<theme>/, the re-run in docs/audit/after/.
Each pass holds 51 screens on the fixture data (Home, Matches, every league page, hub, viewer, report, players,
compare, Scout, Tables, Upcoming, Fantasy, Settings, onboarding, scraping states) and 43 on the real catalog.

## Issues

Severity: P0 blocks use, P1 breaks a screen, P2 is a visible defect, P3 is polish. Status is as of the fix pass.

| # | Screen | Size | Issue | Severity | Status | Before | After | Likely file |
|---|---|---|---|---|---|---|---|---|
| 1 | Match hub | Compact 430 | The four metric cards printed both values on top of each other (`1.701.73`, `9.188.9`) | P1 | **Fixed** | `docs/audit/before/compact-light-shotfix-root/3_hub.jpg` | `docs/audit/after/compact-light/3_hub.jpg` | `screens/hub.rs` (`hub_metrics`) |
| 2 | Match hub | Compact 430 | Header card lost both team names and clipped the section chip at the card edge | P1 | **Fixed** | `docs/audit/before/compact-light-shotfix-root/3_hub.jpg` | `docs/audit/after/compact-light/3_hub.jpg` | `screens/hub.rs` (`hub_header`) |
| 3 | Match hub | Compact 430 | Rows overflowed the window: 4th metric card and chip past the right edge | P1 | **Fixed** | `docs/audit/before/compact-light-shotfix-root/3_hub.jpg` | `docs/audit/after/compact-light/3_hub.jpg` | `screens/hub.rs`, `layout.rs` |
| 4 | Match hub | Compact 430 | Funnel labels collided with the wedge ("20 Box entr…", "(55…") | P2 | **Fixed** | `docs/audit/before/compact-light-shotfix-root/3_hub.jpg` | `docs/audit/after/compact-light/3_hub.jpg` | `screens/hub.rs` (`funnel` gutter measured from the labels) |
| 5 | Match hub | Regular 1000 | Reported: minute axis painted below the card border | P2 | **Corrected** — a pixel crop shows the axis inside the card; the card was cut by the 900 pt viewport, not mis-drawn. The chart is now shorter under 520 pt for comfort | `docs/audit/before/regular-light-hubshot/3_hub.jpg` | `docs/audit/after/regular-light-hubshot/3_hub.jpg` | `screens/hub.rs` (`hub_chart`) |
| 6 | Match hub | Regular 1000 | Away name truncated to "Engla…" with ~90 px of room left | P2 | **Fixed** — names are only shortened when the half-column is under 108 pt, and the label truncates at its real width | `docs/audit/before/regular-light-shotfix-root/3_hub.jpg` | `docs/audit/after/regular-light/3_hub.jpg` | `screens/hub.rs` (`hub_header`) |
| 7 | Viewer | Compact 430 | Reported: caption crossed by a rule | P2 | **Out of scope** — the caption and its ellipsis are baked into the board scene by `hub-core/render/boards1.rs` (`w: 400`), not drawn by the app; no render-logic edit was in scope | `docs/audit/before/compact-light-hubshot/4_viewer.jpg` | `docs/audit/after/compact-light-hubshot/4_viewer.jpg` | `hub-core/src/render/boards1.rs` |
| 8 | Tables (history) | Wide 1512 | A 2024-25 season showed five all-`—` columns (xG, xGA, xGD, PPDA, Tilt%) | P2 | **Fixed** — event columns appear only when a club in the season has event data, and the caption says why they are hidden | `docs/audit/before/wide-light-shotfix-root/27_tables_history.jpg` | `docs/audit/after/wide-light/27_tables_history.jpg` | `screens/tables.rs` |
| 9 | Settings | Wide 1512 | Reported as disabled `Fetch`/`Save`; the faint controls are the `Paste` pills, drawn cream on cream (~1.0:1) | P2 | **Fixed** — the pill is ink on paper in both themes | `docs/audit/before/wide-light-shotfix-root/8_settings.jpg` | `docs/audit/after/wide-light/8_settings.jpg` | `screens/mod.rs` (`paste_pill`) |
| 10 | Home | Wide 1512 | "Latest built matches" card is 700 px wide and half empty; the right column holds one card with dead space beside it | P2 | Open | `docs/audit/before/wide-light-shotfix-root/28_home_upcoming.jpg` | `docs/audit/after/wide-light/28_home_upcoming.jpg` | `screens/browse.rs` (home split) |
| 11 | Matches | Wide 1512 | 5 of 24 cards truncate the fixture although a second line would fit | P2 | Open | `docs/audit/before/wide-light-hubshot/15_matches_leagues.jpg` | `docs/audit/after/wide-light-hubshot/15_matches_leagues.jpg` | `screens/scout.rs` (`remote_card`) |
| 12 | Fantasy planner | Compact 430 | Scorecard numbers nearly touch, `WU H` header clipped | P2 | Open | `docs/audit/before/compact-light-shotfix-root/29_fantasy_planner_scorecard.jpg` | `docs/audit/after/compact-light/29_fantasy_planner_scorecard.jpg` | `screens/fantasy.rs` |
| 13 | All screens | All | No accessibility tree: VoiceOver and System Events get only the window buttons | P2 | Open | — | — | `crates/hub-app/Cargo.toml` (egui `accesskit` feature) |
| 14 | Screenshot harness | Real catalog | Panicked at `team_rows.clone().unwrap()` after 16 shots, so half the preset list was missing | P2 (tooling) | **Fixed** — the pulled-feed, fantasy and scout-index presets are skipped when the catalog has no team rows or index; a real-catalog pass now writes 43 screens and exits 0 | — | `docs/audit/after/wide-light-hubshot/3_hub.jpg` | `bin/screenshot.rs` |
| 15 | Matches / Scout / Tables | Compact 430 | League and role pill strips are clipped with no fade or chevron | P3 | Open | `docs/audit/before/compact-light-shotfix-root/17_players_scout.jpg` | `docs/audit/after/compact-light/17_players_scout.jpg` | `screens/scout.rs` (`league_strip`) |
| 16 | Tables | Compact 430 | Only Club / MP / W visible; the horizontal scrollbar is 1 px | P3 | Open | `docs/audit/before/compact-light-shotfix-root/24_league_table.jpg` | `docs/audit/after/compact-light/24_league_table.jpg` | `screens/tables.rs` |
| 17 | Matches | Wide 1512 | 48 px tall search field for a one-word hint; the league strip wraps with one orphan pill | P3 | Open | `docs/audit/before/wide-light-hubshot/15_matches_leagues.jpg` | `docs/audit/after/wide-light-hubshot/15_matches_leagues.jpg` | `screens/scout.rs` |
| 18 | Tables / Settings / Matches | Wide 1512 | The top bar band stops ~30 px short of the window's right edge | P3 | Open | `docs/audit/before/wide-light-shotfix-root/27_tables_history.jpg` | `docs/audit/after/wide-light/27_tables_history.jpg` | `screens/mod.rs` (`top_bar`) |
| 19 | Dark theme | Wide, Regular | `THEME=dark` renders the identical cream palette: there is no dark mode | P3 (intent) | Open (by design) | `docs/audit/before/wide-dark-shotfix-root/2_home.jpg` | `docs/audit/after/wide-dark/2_home.jpg` | `style.rs` (one Warm Paper set) |
| 20 | Sidebar footer | All | "Last pull Tue 24 Nov" while the catalog holds 2026-12-13 matches | P3 | Open | `docs/audit/before/wide-light-hubshot/15_matches_leagues.jpg` | `docs/audit/after/wide-light-hubshot/15_matches_leagues.jpg` | `screens/mod.rs` (footer reads `prefs.last_weekly`) |
| 21 | Tables (history) | Wide 1512 | One row carries a sage tint with no visible reason | P3 | Open | `docs/audit/before/wide-light-shotfix-root/27_tables_history.jpg` | `docs/audit/after/wide-light/27_tables_history.jpg` | `screens/tables.rs` (row tint) |
| 22 | Settings | Wide 1512 | Form column is 730 of 1140 px; the top bar is narrower than the column | P3 | Open | `docs/audit/before/wide-light-shotfix-root/8_settings.jpg` | `docs/audit/after/wide-light/8_settings.jpg` | `screens/settings.rs`, `layout.rs` |

## What the fix pass changed

`crates/hub-app/src/screens/hub.rs`
- **Header:** names are only shortened to the short form when a half-column is under 108 pt (they ellipsise at
  their real width otherwise), score width follows the digits (88–132 pt), crest and dot shrink under 560 pt,
  and the section chip moves to its own right-aligned row whenever it cannot share the top row with both names.
- **Metrics:** the grid is `layout::columns(w, 150, 12)` capped at four, so 1120+ gets four across, wide
  Regular gets four, and anything under 600 pt gets two a row. Inside a card the two values are measured with
  `layout_no_wrap`; they share a line only when both fit with the leader between, otherwise home stacks over away.
- **Narrative:** the funnel sits beside the headline only from 620 pt up, and takes a full-width row under it
  below that. Its wedge is laid out from the measured label widths, so `23 / Box entries` and
  `17 shots / (55% conversion)` never collide with it.
- **Chart:** 176 pt tall under 520 pt instead of 208.
- **Top players:** one player per line with the action under them below 560 pt.
- **Two columns:** only when the window is Wide *and* the left column would still be 560 pt; the right column is
  `clamp(available * 0.32, 320, 392)` instead of a fixed 392.

`crates/hub-app/src/screens/tables.rs` — event columns are filtered out of the histogram when no club in the
season has event data; header, rows and total width all follow the visible list, and a sort on a hidden column
is ignored.

`crates/hub-app/src/screens/mod.rs` — the `Paste` pill is ink on paper in both themes.

`crates/hub-app/src/bin/screenshot.rs` — the pulled-feed, fantasy, scout-player and cross-league presets are
skipped when the catalog has no team rows or scouting index, so a real-catalog run completes.

## Measurements after the pass

- **Overflow check:** scanning the right edge of the hub frame, the last non-canvas pixel sits 9 pt from the
  window edge at Compact, 29 pt at Regular and 41 pt at Wide — nothing is clipped past the card edge.
- **Empty boards:** none. 3 built matches, 210 board scenes, 68–71 boards each, 0 scenes with fewer than two
  primitives.
- **Crashes:** none. 9 harness passes, 456 frames, no panic; a real-catalog pass now exits 0 (43 screens).
- **Loads:** catalog 196 KB / 974 matches; `summary.json` 0.5 ms; `analysis.json` 68–72 KB, 1 ms; a 51-screen
  pass takes 5.4 s (Wide), 5.4 s (Regular), 5.3 s (Compact) including software rasterisation at 2×; the live app
  opens a window 0.56 s after `open`.
- **Tests:** `cargo test --workspace` green, including the 19 palette assertions.
- **Team colours and contrast:** unchanged from the audit — home blue / away red as data, ink 5.6:1, secondary
  4.3:1, sage pill 6.3:1, clay button 4.6:1, every status colour ≥ 3.5:1.
