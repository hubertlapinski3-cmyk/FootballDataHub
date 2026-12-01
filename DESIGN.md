# Data Hub design system: Steel Sky

One cool slate ramp, one sky accent. Team colours are demoted to data: they appear as 8px dots, bars and chart series, never as text or chrome. No gradient and no texture appears anywhere.

Colour values live in two roots only: the `:root` block at the top of `crates/hub-app/src/style.rs` (app chrome) and the constants at the top of `crates/hub-core/src/theme.rs` (boards). Screens and board renderers hold no hex value. `crates/hub-app/tests/palette.rs` fails with file and line on a literal of a previous palette.

## Tokens (dark)

| Token | Value | Use |
|---|---|---|
| BG_BASE | #0F172A | page canvas, even table rows, text on the accent |
| BG_SIDEBAR | #162032 | navigation panel, windows and popups, odd table rows |
| BG_SURFACE | #1E293B | cards, combo boxes, dropdowns, top bar, bar tracks |
| BG_HOVER | #334155 | hover fills |
| BG_SELECTED | computed | accent at 13% over BG_SURFACE (about #223C54), built by `blend`, no literal |
| BORDER_SUBTLE | #334155 | every 1px stroke and divider |
| TEXT_PRIMARY | #F1F5F9 | numbers, names, active text |
| TEXT_SECONDARY | #94A3B8 | labels, definitions, muted copy |
| TEXT_MUTED | #64748B | large text and labels only |
| ACCENT / ACCENT_HOVER | #38BDF8 / #7DD3FC | primary buttons (text #0F172A), links, active chips, live badges |
| SERIES_A | #38BDF8 | always LEFT: team A, left player |
| SERIES_B | #F43F5E | always RIGHT: team B, right player |
| SERIES_C / D / E | #A78BFA / #F59E0B / #2DD4BF | further chart series |
| WIN / DRAW / LOSS | #4ADE80 / #94A3B8 / #E11D48 | badges on a 15% tint; win and loss differ in L* (about 79 vs 49) |
| RATING_LOW / MID / HIGH | #E11D48 / #F59E0B / #4ADE80 | percentile and rating badges on a 15% tint |

Zebra rows: BG_BASE and BG_SIDEBAR (`style::zebra`).

## Tokens (light)

LIGHT_BASE #F8FAFC, LIGHT_SIDEBAR #F1F5F9, LIGHT_SURFACE #E2E8F0, LIGHT_HOVER and LIGHT_BORDER #CBD5E1, LIGHT_TEXT #0F172A, LIGHT_TEXT2 #475569, LIGHT_MUTED #64748B, LIGHT_ACCENT #0284C7, LIGHT_SERIES_B #E11D48, LIGHT_SELECTED computed like the dark one. The Print token set (`PRINT_*`) is unchanged and not wired to the theme switch.

Theme-aware accessors for the applied theme: `accent()`, `series_a()`, `series_b()`, `series(i)`, `selected()`, `is_dark()`.

## Series convention

One rule everywhere: index by position, never by name. Left, team A and the left player are SERIES_A; right, team B and the right player are SERIES_B. Compare bars, radar, header dots and the match header follow it. The boards drawn by hub-core still use each match's own team colours inside the chart (data colours); the board chrome around them uses the tokens.

## Visuals mapping (egui)

`style::visuals(dark)` builds the `egui::Visuals` of one theme. `style::apply_visuals` sets both the Dark and the Light theme every time with `set_visuals_of`, so egui never shows its defaults. No other file assigns surfaces to egui and nothing calls `ctx.set_visuals`. Radii are `CornerRadius::same(6)` (egui 0.37, `corner_radius` fields).

| egui field | Dark | Light |
|---|---|---|
| panel_fill | BG_BASE | LIGHT_BASE |
| window_fill | BG_SIDEBAR | LIGHT_SIDEBAR |
| extreme_bg_color, text_edit_bg_color | BG_SURFACE | LIGHT_SURFACE |
| faint_bg_color, code_bg_color | BG_SURFACE | LIGHT_SURFACE |
| window_stroke, widgets.*.bg_stroke | BORDER_SUBTLE | LIGHT_BORDER |
| selection.bg_fill / stroke | accent at 22% / 1px accent | same, light accent |
| hyperlink_color | ACCENT | LIGHT_ACCENT |
| widgets.noninteractive | bg BG_BASE, weak bg BG_SURFACE, fg TEXT_SECONDARY | light equivalents |
| widgets.inactive | bg BG_SURFACE, fg TEXT_PRIMARY | light equivalents |
| widgets.hovered | bg BG_HOVER, 1px accent stroke | LIGHT_HOVER |
| widgets.active | bg ACCENT, fg BG_BASE | LIGHT_ACCENT |
| widgets.open | BG_SELECTED | LIGHT_SELECTED |
| override_text_color | TEXT_PRIMARY | LIGHT_TEXT |
| shadows | none | none |

The central panel frame (`App::frame`, `lib.rs`) is BG_BASE in dark and LIGHT_BASE in light.

## Components

- Button, one style: accent fill, BG_BASE text, 6px radius (`style::cta`; `ghost` is the outlined variant for secondary actions).
- Chip, one style: inactive BG_SURFACE fill, 1px border, TEXT_SECONDARY; active accent fill, bold dark text, no border.
- Cards and stat chips: BG_SURFACE, 1px border, no shadow, no gradient.
- Top bar: flat BG_SURFACE, 1px bottom border, TEXT_PRIMARY. The old gradient header band is deleted.
- Tables: zebra rows, hover BG_HOVER, tabular digits; percentile badges use the rating scale on a 15% tint.
- Compare rows: no dividers, no markers, no boxed definitions. A definition is TEXT_SECONDARY 11px text indented under its metric. Each row has one 6px BG_SURFACE pill track growing outward from the middle, SERIES_A left and SERIES_B right, a 2px canvas gap at the centre (`pill_bars`).
- Team names and dropdowns: TEXT_PRIMARY, with an 8px solid series dot to the left of the name.
- Selection: selected rows and the active sidebar item use BG_SELECTED with a 2px accent edge; hover stays BG_HOVER, so the two never read alike.
- Crest fallback: a slate shield (BG_SURFACE) with an accent stroke and initials.

## Typography

- App UI: Schibsted Grotesk Regular / Medium / SemiBold, bundled in `crates/hub-app/assets/fonts/` (OFL), static instances with tabular figures frozen into the digit glyphs, because egui cannot switch OpenType features.
- Helpers: `head()` SemiBold display, `bold()` SemiBold, `semi()` Medium, `body()` Regular, all following Settings > Text size (100 to 150 %). Hero figures use -0.02em tracking.
- Boards keep Inter and Barlow Condensed (`board_font`) and do not follow the text size.

## Layout

Layouts follow the window width in points: Compact below 720 (bottom navigation), Regular 720 to 1119, Wide from 1120 (sidebar, two panes, docked inspector). Touch targets are 48dp. Spacing is on a 4dp grid. See `crates/hub-app/src/layout.rs`.

## Boards

Boards render on BG_BASE with BG_SURFACE panels and BORDER_SUBTLE pitch lines. Legends double as layer toggles; colour is never the only channel. Boards stay dark in the light theme.

## Club crests

`scripts/fetch_crests.py` saves Transfermarkt crests to `<data>/crests/<key>.png`; `matchhub::crests::key` names the files. `App::club_crest` draws the file, or the shield fallback.

## Cached boards

Boards keep the colours they were built with. `library::PALETTE_STAMP` (`steel-sky-1`) names the current palette; when it changes, `Library::open` moves `<data>/matches` to `matches.old-palette` once so matches are built again.

## Tests

`style::palette_tests` asserts: TEXT_PRIMARY 7:1 on BG_BASE; TEXT_SECONDARY 4.5:1 on BG_BASE and BG_SURFACE; active chip text 4.5:1 on the accent; light TEXT2 4.5:1 on both light surfaces; win and loss at least 25 apart in L*; BG_SELECTED differs from BG_HOVER and carries TEXT_PRIMARY at 4.5:1; ratings 3:1 on BG_SURFACE. `tests/palette.rs` rejects every previous palette (blue-grey, emerald, violet, peacock) in `#hex`, `0x` and decimal r, g, b form.

Entity map: `scripts/build_entity_map.py` builds `scripts/data/entity_clubs.tsv.gz` and `entity_players.tsv.gz` from the Reep register (release 2026-11-23.1, CC0, https://reep.football): canonical clubs and players with WhoScored, Transfermarkt, Opta, FotMob, SofaScore and Understat ids plus aliases. `hub-core/src/entities.rs` is the only resolver every feed goes through; ESPN ids and FPL ids are not in Reep, so FPL matches by Opta code and ESPN by name aliases. `fetch_crests.py` reads the same tables.

## Tables, team seasons and season compare

- League table (`screens/tables.rs`): one pill per competition, sortable columns (MP W D L GF GA GD Pts xG xGA xGD PPDA Tilt%), zebra rows (BG_BASE and BG_SIDEBAR), hover BG_HOVER, GD and xGD in the rating colours. A row opens the team season.
- Team season: crest and place, six stat cards, a match log with W/D/L badges, and the aggregate boards (xG for and against by match, average positions of the squad) in the series colour of the side.
- Season compare: the same pill bars, radar (rank among every club with rows) and boards as the match comparison; left club series A, right club series B.
- Board colours: `theme::BoardColorMode`. `MatchTeamColors` for the Match hub and Viewer (club colours raised to 3.5:1 against BG_SURFACE); `CompareSeries` for Compare boards (`Scene::recoloured`).
- PPDA: Settings > PPDA definition picks Standard (Trainor 2014, all opponent passes) or Hudl StatsBomb (completed opponent passes only). Both are stored per match, so on-screen numbers follow the setting at once; PPDA board footers name the definition a match was built with.
- Definitions: `hub-core/src/definitions.rs` holds the vendored metric definitions (PPDA, field tilt, xG, xGOT, progressive passes, line-breaking, high regains and more) used by the Compare tooltips and the lines under the rows.

## External feeds, history and guardrails

- Hard invariants: nothing dated before 2000-01-01 (`catalog::DATA_FLOOR`) and no betting or odds data in structs, caches, fixtures or UI strings. `hub-core/tests/guardrails.rs` scans sources and fixtures for both.
- History: Settings > Historical seasons imports football-data.co.uk season files from 2000-01 with a column allowlist; rows are box scores (`Capability::BoxScoreOnly`) kept in a separate gz file and merged in memory. xG, xGD, PPDA and field tilt read a dash where no event data exists. The season picker on Tables selects any imported season.
- Upcoming fixtures: ESPN scoreboard and standings, pulled only when the weekly update button is pressed, shown as a card on Home and on Team Season with crests, local kickoff time and Preview in Compare (opens Compare > Season with both clubs).
- FPL: Fixture Difficulty Rating as `style::fdr_badge` (1 and 2 green, 3 amber, 4 and 5 red, 5 on a stronger tint) and availability as `style::status_badge` (red injured, suspended or out; amber doubtful) on Premier League Scout rows and cards.

## Fantasy

- Screen `screens/fantasy.rs` (sidebar item, Cmd or Ctrl + Shift + F): position chips, club dropdown (clubs keyed through `entities`), minimum minutes slider, sort selector; three Star player cards on BG_SURFACE with crest, projected points at 1.5x and the next opponent; the Best Buys table (zebra rows, position pill, next three opponents, Pts / 90, Floor, Ceiling, editable price in millions, buy score badge on a 15% tint of the rating colour, shortlist toggle); a point-source panel and the squad drawer with the automatic eleven. Wide windows put the panel beside the table, narrower ones below it.
- Engine `hub-core/src/fantasy.rs`: the 2026/27 position-scaled matrix, the match scorer, floor and ceiling per 90, the buy score and the squad rules. Prices, shortlist, squad and Stars persist in `fantasy.json` of the data folder.
- Projections: `fantasy::project` builds one `MatchdayProjection` per player and matchday (`expected_pts = start_prob * projected_pts_90 * fixture_multiplier`); Best Buys, the Star cards, the solver, the planner and the scorecard all read that table. The start chance (100 Fit, 75 Doubtful, 25 Bench, 0 Out) is set on each row and persists in `fantasy.json`, with the budget cap and any override of the extra event points.
- Solver: `fantasy::solve_squad` is an exact mixed-integer search (microlp branch and bound) for the best 15-player squad within the budget, its eleven over every valid formation and the three 1.5x Stars; a provable dominance pruning keeps the optimum unchanged and a brute-force test checks it.
- Planner tab: MD+1 to MD+3 matrix, the Out to In transfer sandbox (Normal or Wildcard) with the 3-MD change in expected points, and the Model Accuracy card fed by `fantasy_predictions.json`, saved before each matchday's first kickoff and scored once its matches are on the device.
- No feed pulled: the Next 3 column falls back to the unplayed fixtures of the season (marked ~, order estimated) and a short feed is filled up to three matchdays.
