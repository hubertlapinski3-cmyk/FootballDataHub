# Data Hub design system: Warm Paper

One paper theme. Cream surfaces, warm brown ink, a clay primary button and a sage second accent. There is no
second, dark palette any more: the old "dark" and "light" token names both resolve to these values, so the
screens that still pass a `dark` flag read the same colours. Team colours stay data: home is always blue, away
always red, and they appear as dots, bars, chart series and match headers, never as a page tint. Corners are
soft, every card carries a 1px warm hairline and a shadow soft enough to lift it off the canvas.

Colour values live in two roots only: the `:root` block at the top of `crates/hub-app/src/style.rs` (app chrome)
and the constants at the top of `crates/hub-core/src/theme.rs` (boards). Screens and board renderers hold no hex
value. `crates/hub-app/tests/palette.rs` fails with file and line on a literal of a previous palette.

## Tokens

| Token | Value | Use |
|---|---|---|
| BG_BASE | #F0EAD2 | page canvas, zebra rows, the paper behind a card |
| BG_SURFACE | #F7F1DC | cards, popups, the top bar: paper one step lighter |
| BG_SIDEBAR | #6C584C | navigation panel, windows, menus |
| BG_HOVER | #DDE5B6 | hover fills, quiet selected fills |
| BG_SELECTED | computed | `blend(BG_SIDEBAR, BG_BASE, 14)`, about #DED6BF: a chosen row, deeper paper than hover |
| BORDER_SUBTLE | computed | `blend(BG_SIDEBAR, BG_BASE, 22)`: the 1px warm border on every card and divider |
| TEXT_PRIMARY | #6C584C | numbers, names, headings, the sidebar's own surface colour |
| TEXT_SECONDARY | computed | ink at 88% toward the canvas: labels, captions |
| TEXT_MUTED | computed | ink at 76%: icons, units, disabled copy, never body copy |
| ACCENT | #A98467 | the primary button, links, live badges |
| ACCENT_2 | #ADC178 | the active nav row, the logo, badges |
| ON_ACCENT / ON_PRIMARY / ON_ACCENT_2 | #F0EAD2 / #2B211A / #3F3128 | text on the destructive red, on the clay button, on the sage pill |
| SIDEBAR_INK / SIDEBAR_INK2 | #F0EAD2 / computed | nav labels and section headings on the brown panel |
| SERIES_A | #5B87B8 | always LEFT: home, team A, left player (blue) |
| SERIES_B | #B8504E | always RIGHT: away, team B, right player (red) |
| SERIES_C / D / E | #8C6A9E / #C08A3E / #5E8C7A | further chart series |
| WIN / DRAW / LOSS | #4F6B2C / #8A6448 / #A83E3C | result chips and deltas |
| RATING_LOW / MID / HIGH | #A83E3C / #9A6A24 / #4F6B2C | percentile and rating badges on a tint of themselves |
| CARD_SHADOW | brown 8%, 2 down, 10 wide | cards only; nothing else casts |

Every status colour is chosen to hold 3.5:1 on both creams and 3:1 on its own 15% tint; the rating scale is
darker than a dark page would need, because the page behind it is light. Zebra rows: BG_BASE and BG_SURFACE
(`style::zebra`). The theme-aware accessors (`accent()`, `series_a()`, `series_b()`, `series(i)`, `selected()`,
`is_dark()`) still exist and all resolve to the paper values.

## Visuals mapping (egui)

`style::visuals(dark)` builds the `egui::Visuals`, and `style::apply_visuals` sets both the Dark and the Light
theme every time with `set_visuals_of`, so egui never shows its defaults. Both branches now take the same paper
values; no other file assigns surfaces to egui. Radii are `CornerRadius::same(6)` (egui 0.37,
`corner_radius` fields).

| egui field | Value |
|---|---|
| panel_fill | BG_BASE |
| window_fill | BG_SIDEBAR |
| extreme_bg_color, text_edit_bg_color | BG_SURFACE |
| faint_bg_color, code_bg_color | BG_SURFACE |
| window_stroke, widgets.*.bg_stroke | BORDER_SUBTLE |
| selection.bg_fill / stroke | accent at 22% / 1px accent |
| hyperlink_color | ACCENT |
| widgets.noninteractive | bg BG_BASE, weak bg BG_SURFACE, fg TEXT_SECONDARY |
| widgets.inactive | bg BG_SURFACE, fg TEXT_PRIMARY |
| widgets.hovered | bg BG_HOVER, 1px accent stroke |
| widgets.active | bg ACCENT, fg ON_PRIMARY |
| widgets.open | BG_SELECTED |
| override_text_color | TEXT_PRIMARY |
| shadows | CARD_SHADOW on cards, none on widgets |

The central panel frame (`App::frame`, `lib.rs`) is BG_BASE.

## Components

- Button, one style: clay fill, deep-ink label (`ON_PRIMARY`, 4.6:1 on the clay; cream on it is only 2.8:1),
  8px radius (`style::cta`; `ghost` is the outlined variant for secondary actions).
- Chip, one style: inactive BG_SURFACE fill, 1px border, TEXT_SECONDARY; active sage fill with deep ink.
- Cards: BG_SURFACE, 1px BORDER_SUBTLE, 12px radius, CARD_SHADOW, 20 of padding. Panels 16, controls 8.
- Top bar: flat BG_SURFACE, 1px bottom border, TEXT_PRIMARY 26px. The hub's bar also carries the scope pill.
- Inputs: BG_SURFACE fill, 1px warm hairline, pill radius, ink text, TEXT_MUTED hint.
- Tables: zebra rows, hover BG_HOVER, tabular digits; percentile badges use the rating scale on a tint.
- Compare rows: no dividers, no markers, no boxed definitions. A definition is TEXT_SECONDARY 11px text
  indented under its metric. Each row has one 6px track growing outward from the middle, SERIES_A left and
  SERIES_B right, a 2px canvas gap at the centre (`pill_bars`).
- Team names and dropdowns: TEXT_PRIMARY, with an 8px solid series dot to the left of the name.
- Selection: selected rows and the active sidebar item use BG_SELECTED (or ACCENT_2 in the sidebar) with a 2px
  edge; hover stays BG_HOVER, so the two never read alike.
- Crest fallback: a paper shield with a sage stroke and initials.

## Typography

- App UI: Schibsted Grotesk Regular / Medium / SemiBold, bundled in `crates/hub-app/assets/fonts/` (OFL), static instances with tabular figures frozen into the digit glyphs, because egui cannot switch OpenType features.
- Helpers: `head()` SemiBold display, `bold()` SemiBold, `semi()` Medium, `body()` Regular, all following Settings > Text size (100 to 150 %). Hero figures use -0.02em tracking.
- Boards keep Inter and Barlow Condensed (`board_font`) and do not follow the text size.

## Layout

Layouts follow the window width in points: Compact below 720 (bottom navigation), Regular 720 to 1119, Wide from 1120 (sidebar, two panes, docked inspector). Touch targets are 48dp. Spacing is on a 4dp grid. See `crates/hub-app/src/layout.rs`.

## Boards

Boards are baked with the neutrals of a dark page (near-white ink, a slate pitch line, near-black shadows).
The app draws every scene through `scene::on_paper`, which maps those neutrals onto the paper palette by
lightness and passes anything with real colour through untouched: team colours, series and goal markers keep
their hue. This is a display transform in the app's painter only, so no scene file, built match or board changes.
Legends double as layer toggles; colour is never the only channel.

## Club crests

`scripts/fetch_crests.py` saves Transfermarkt crests to `<data>/crests/<key>.png`; `matchhub::crests::key` names the files. `App::club_crest` draws the file, or the shield fallback.

## Cached boards

Boards keep the colours they were built with. `library::PALETTE_STAMP` (`steel-sky-1`) names the current palette; when it changes, `Library::open` moves `<data>/matches` to `matches.old-palette` once so matches are built again.

## Tests

`style::palette_tests` asserts: ink 5:1 on both creams and secondary copy 4.2:1; muted 3:1; sidebar cream 5:1
on the brown panel; the button label 4.5:1 on the clay, the sage pill's deep ink 4.5:1 on sage, cream on the
destructive red 4.5:1; every status colour 3.5:1 on both creams and 3:1 on its own tint; win, loss and draw at
least 40 apart in RGB distance; BG_SELECTED differs from BG_HOVER and carries ink at 4.5:1; SERIES_A is blue and
SERIES_B red at 3:1 on the card. `tests/palette.rs` rejects every previous palette (blue-grey, emerald, violet, peacock) in `#hex`, `0x` and decimal r, g, b form.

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
