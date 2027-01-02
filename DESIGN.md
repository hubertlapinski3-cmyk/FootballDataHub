# Data Hub design system: Black / Lime

One dark theme. Near-black canvas, charcoal cards and controls, neon lime as a fill for whatever is
selected or primary (active nav, chips, tabs, primary button, featured match card) with black text on
the lime, silver/white as the secondary surface, muted grey for quiet copy. There is no light app
theme any more: the old "dark" and "light" token names and stored theme preferences all resolve to
these values, so screens that still pass a `dark` flag read the same colours. Print and PDF export
stay light on paper. Team colours stay data: home is always blue, away always red, and they appear as
dots, bars, chart series and match headers, never as a page tint. Borussia Dortmund yellow appears
only inside the BVB tab, as the club accent; lime stays the app accent. Corners are large and round
(pills for controls, 24px cards, 28px panels), cards are flat with a 1px hairline and no shadow.

Headlines are large serif lines in sentence case (Playfair Display through `head()`), usually with a small light
eyebrow line above (`style::eyebrow`, `style::headline`). Body copy, controls and figures are Inter. The mark
(`style::brand_mark`, a pitch in a circle, in lines that run from green to yellow) stands with the name Data-Hub in the
sidebar and, on a near-black tile, is the app icon. `assets/brand` holds it as vectors: the logo itself and heavier cuts
for small sizes (`brand.rs` picks one); `cargo run -p hub-app --example brand` writes the icon files from them.

Colour values live in two roots only: the `:root` block at the top of `crates/hub-app/src/style.rs` (app chrome)
and the constants at the top of `crates/hub-core/src/theme.rs` (boards). Screens and board renderers hold no hex
value. `crates/hub-app/tests/palette.rs` fails with file and line on a literal of a previous palette.

## League scope

The app-facing scope is the Top 5 domestic leagues (Premier League, La Liga, Bundesliga, Serie A,
Ligue 1): league pills, filters, matches, scout and tables offer those five only ("All 5"). The
Champions League surfaces only in the BVB tab (Dortmund's matches, fixtures and its scouting index).
Belgian Pro League, Ekstraklasa, Europa League and Conference League are dormant: their enum variants,
slugs and parsers stay so cached catalogs, packets and history files still read without crashing, but
they are not offered, not ingested (`scripts/leagues.json` disables them) and not pulled by the weekly
update or the ESPN feed. `League::TOP5` is the offered set, `League::ALL` is the same five,
`League::COMPETITIONS` is everything the code can parse, `League::EUROPEAN` names the three UEFA
competitions of which only the Champions League is used.

## Tokens

| Token | Value | Use |
|---|---|---|
| BG_BASE | #0A0B09 | page canvas, zebra base, ticket notches |
| BG_SURFACE | #151713 | cards, popups: charcoal one step up |
| BG_SIDEBAR | #0E100D | navigation panel, windows, menus |
| BG_CONTROL | #232620 | inactive chips, tabs, controls, bottom nav bar |
| BG_HOVER | #2A2E27 | hover fills, quiet selected fills |
| BG_SELECTED | computed | `blend(ACCENT, BG_BASE, 18)`: a chosen row, lime sunk into the canvas |
| BORDER_SUBTLE | #2E332B | the 1px hairline on every card and divider |
| SILVER / ON_SILVER | #D9DDD3 / #141613 | crest backing plate and its initials |
| TEXT_PRIMARY | #F4F6EF | numbers, names, headings |
| TEXT_SECONDARY | computed | near-white at 74% toward the canvas: labels, captions |
| TEXT_MUTED | computed | near-white at 54%: icons, units, disabled copy, never body copy |
| ACCENT / ACCENT_2 | #B8F400 | lime fill: primary button, active nav/chips/tabs, featured card, links |
| ON_PRIMARY / ON_ACCENT_2 | #0A0B09 | black text on the lime |
| ON_ACCENT | #FFFFFF | white on dark fills (destructive red) |
| SIDEBAR_INK / SIDEBAR_INK2 | #F4F6EF / computed | nav labels on the near-black panel |
| BVB_YELLOW / ON_BVB | #FDE100 / #0A0B09 | Dortmund accent inside the BVB tab only |
| SERIES_A | #5EA9FF | always LEFT: home, team A, left player (blue) |
| SERIES_B | #FF6B5E | always RIGHT: away, team B, right player (red) |
| SERIES_C / D / E | #B48CE0 / #E8B34B / #4FD1A5 | further chart series |
| WIN / DRAW / LOSS | #B8F400 / #A8AEA3 / #FF6B5E | result chips and deltas |
| RATING_LOW / MID / HIGH | #FF6B5E / #F2B84B / #7ED957 | percentile and rating badges on a tint of themselves |
| PRINT_* | light values | PDF/print only, not wired to the app theme |
| CARD_SHADOW | none | cards are flat; the hairline separates them |

Radii: `PILL_RADIUS` 28 (buttons, chips, tabs, nav, inputs — fully round at their height),
`CARD_RADIUS` 24, `PANEL_RADIUS` 28, `CONTROL_RADIUS` 16, `TAG_RADIUS` 12.

Zebra rows: BG_BASE and BG_SURFACE (`style::zebra`). The theme-aware accessors (`accent()`,
`series_a()`, `series_b()`, `series(i)`, `selected()`, `is_dark()`) still exist and all resolve to the
Black / Lime values.

## Visuals mapping (egui)

`style::visuals(dark)` builds the `egui::Visuals`, and `style::apply_visuals` sets both the Dark and the Light
theme every time with `set_visuals_of`, so egui never shows its defaults. Both branches take the same Black / Lime
values; no other file assigns surfaces to egui. Widget radii are pill-shaped.

| egui field | Value |
|---|---|
| panel_fill | BG_BASE |
| window_fill | BG_SIDEBAR |
| extreme_bg_color, text_edit_bg_color | BG_SURFACE |
| faint_bg_color, code_bg_color | BG_SURFACE |
| window_stroke, widgets.*.bg_stroke | BORDER_SUBTLE |
| selection.bg_fill / stroke | lime at 28% / 1px lime |
| hyperlink_color | ACCENT |
| widgets.noninteractive | bg BG_BASE, weak bg BG_SURFACE, fg TEXT_SECONDARY |
| widgets.inactive | charcoal BG_CONTROL, fg TEXT_PRIMARY |
| widgets.hovered | bg BG_HOVER, lime stroke |
| widgets.active | bg ACCENT, fg black (ON_PRIMARY) |
| widgets.open | BG_SELECTED |
| override_text_color | TEXT_PRIMARY |
| shadows | none |

The central panel frame (`App::frame`, `lib.rs`) is BG_BASE with the flat near-black backdrop.

## Components

- Primary button (`style::cta`): lime pill, black label. Secondary (`style::ghost`): charcoal pill,
  hairline, white label, lime hover stroke.
- Chip (`style::chip`): inactive charcoal pill with hairline and secondary text; active lime fill with
  black text. Tabs (`style::tab_row`) are a dark track with one charcoal pill per tab, the active one lime.
- Cards: BG_SURFACE, 1px BORDER_SUBTLE, 24px radius, flat, 20 of padding. Panels 28.
- Top bar: circular charcoal back button, a light eyebrow word ("Explore") and under it the large serif
  title (52px, 32px on a phone) in flat white. Text never carries a gradient, and scroll edges do not fade it.
  Section titles: lime tick plus serif 24px.
- A line that does not fit gives up size first, down to 85 % of the plain size, and is cut only then (`style::one_line`).
- Anything that scrolls sideways is made with `style::sideways`: a finger that sets off up or down moves the page instead.
- Navigation: Compact gets a floating charcoal pill bottom bar (Home, Matches, BVB, Fantasy, Tables,
  Compare) with the active destination an elongated lime pill with black icon and label;
  Regular/Wide get the sidebar with the active row a lime pill. Scout stays a sidebar destination.
- Icons: Phosphor only (`hub_app::icon`, MIT, two cut-down fonts in `assets/fonts`): bold outline at rest, fill when
  chosen or for a solid control such as play. No icon is drawn by hand; a new one is added to both fonts and the list.
- Match cards are tickets (`screens::ticket`, body in `style::ticket_body`): a plate with both crests, the club
  names on two lines (last word quieter) and a black VS disc, over a strip with the score between two facts.
  The two pieces have their own round corners, so the seam notches itself; the upper edge dips and the lower
  edge bulges in the middle, so stacked tickets nest. In a newest-first grid the first ticket is lime, the
  rest of the first row silver, all others charcoal (`Tone::at`). The beaten side's score is the quieter one.
- Won, drawn and lost are one bar whose parts are as wide as their share (`style::outcome_tiles`).
- A setting that is on or off is a switch (`style::switch`), never a bare checkbox.
- The fantasy eleven stands on a dark pitch as portraits, or shirts for whom there is none, with projected points; a lime ring or shirt marks the Stars.
- Inputs: charcoal pill, hairline, white text, TEXT_MUTED hint.
- Tables: aligned columns with headers over tabular numbers, zebra rows, hover BG_HOVER, points in
  lime. On narrow screens the club/player column stays frozen while the stat columns scroll left–right
  (league table, scout leaderboard) instead of cramping or clipping; a swipe hint says so.
- Compare rows (`browse::compare_row`): the metric in the middle, an 8px bar growing outward on each side,
  SERIES_A left and SERIES_B right (the two sides of one match keep the colours of its page, `style::set_pair`), the values at the ends with the better one bright. No dividers or boxed
  definitions: a definition is the tooltip of its row. Two columns of rows where the pane has 860 pt.
- Team names and dropdowns: TEXT_PRIMARY, with an 8px solid series dot to the left of the name. Dark
  team colours are lifted toward white so they read on black.
- Selection: selected rows use BG_SELECTED (lime sunk into the canvas) and the active nav item is the
  lime pill; hover stays BG_HOVER, so the two never read alike.
- Crests: full colour on a consistent silver backing plate (`crest_plate`), so dark crests read on
  black; the fallback is a silver disc with a charcoal shield and initials.
- Refresh/pull actions live on Home only (the weekly pull card). The sidebar footer reports status
  and that a pull is due, without its own pull button; Settings keeps its fetch/download jobs.
- No betting or odds elements anywhere (repo invariant).

## Typography

- Headings, club names and match scores: Playfair Display Bold through `head()`, sentence case, never forced
  to capitals. The file (`DataHubDisplay-Bold.ttf`, hub-core assets) is a static instance with lining figures.
- Everything else is Inter: `bold()` / `semi()` / `body()` for text and controls, `fig()` for figures in tables,
  bars and tiles. `DataHubText-*.ttf` are static instances with tabular figures frozen into the digits, because
  egui cannot switch OpenType features. All follow Settings > Text size (100 to 150 %).
- Both are OFL; the changed files carry their own names because the licence reserves "Playfair Display".
- `head()` and `fig()` sizes are named on the scale of the earlier condensed face and scaled inside.
- Boards use the same two faces (`board_font`, `svg::HEAD_SCALE`) and do not follow the text size. Barlow Condensed is
  bundled only for exports of matches built before the change.

## Layout

Layouts follow the window width in points: Compact below 720 (floating pill bottom navigation), Regular 720 to 1119, Wide from 1120 (sidebar, two panes, docked inspector). Touch targets are 48dp. Spacing is on a 4dp grid. See `crates/hub-app/src/layout.rs`.

On a computer the whole interface is enlarged for large windows (`layout::auto_scale`, back to about 1600 x 900 points; Settings > Interface size overrides it), so a big monitor at 100 % display scaling is filled instead of showing a narrow column. Panes set beside each other start with `style::pane_spacing`, so the gap between them never leaks into their content.

## Boards

Boards are baked with the neutrals of a dark page (near-white ink, a slate pitch line, near-black shadows),
which now matches the app canvas. The app draws every scene through `scene::on_dark`, which maps those
neutrals onto the Black / Lime surfaces by lightness and passes anything with real colour through
untouched: team colours, series and goal markers keep their hue. The board accent/series A stays blue
(board semantics: home blue, away red); app chrome is lime. This is a display transform in the app's
painter only, so no scene file, built match or board changes, and print/PDF export does not go through
it and stays light. Legends double as layer toggles; colour is never the only channel.

## Player portraits

`<data>/portraits/<whoscored id>.<jpg|png>` with `index.json` (`matchhub::portraits`), fetched in the background, one request every two seconds, built matches and Dortmund first. Sources in order, each only for whom the one before left open: TheSportsDB (free API key `123`, 30 requests a minute, cut-outs on pale grey), Transfermarkt (robots.txt followed, a refusal ends it for the day), Wikimedia Commons through Wikidata (author, licence and licence link go into the index and under the picture on the player page). A player is matched by date of birth or Transfermarkt id of the Reep register, or by their exact name in their own club or national team, otherwise there is no picture: a wrong face is worse than none. StatsBomb players are filed under their id plus `STATSBOMB` (10^12). Every picture is framed 139 by 181 around the face the detector finds, always with the whole head: air above and beside the hair (read from the transparency of a cut-out), the chin inside the square under the top edge, which is all a round mark shows; a photograph that itself ends in the hair is not used (`rustface`, SeetaFace model in `hub-core/data`, BSD).

Screens draw them through `App::avatar` / `avatar_disc`: the photograph, cut to a circle at the head, initials on a dark disc as the fallback. The 3D figures never wear a photograph; they take skin tone, hair colour, height and length of the hair, beard and body height (`Head::of`), carry their shirt number, and stay cartoons. The pictures are never committed. The recap videos read the same folder, so the field names of `index.json` are a contract.

## Club crests

The app downloads Transfermarkt crests natively (`matchhub::crests::fetch_all`, one request per second) to `<data>/crests/<tm id>.png`; `scripts/fetch_crests.py` is only a CLI twin. `App::club_crest` draws the file on the silver plate, or the shield fallback on the same plate.

## Cached boards

Boards keep the colours they were built with. `library::PALETTE_STAMP` (`black-lime-1`) names the current palette; when it changes, `Library::open` moves `<data>/matches` to `matches.old-palette` once so matches are built again.

## Tests

`style::palette_tests` asserts the dark contrast contract: near-white ink on black/charcoal/control,
secondary and muted copy, sidebar ink, black on lime at 10:1 or better, white on the destructive red,
silver-plate initials, every status/series colour at 4.5:1 on black and charcoal, win/loss distance,
hover vs selected distinct with selected green-dominant, rating colours on their own tints, home blue
and away red, near-black canvas with lime accent and light silver. `tests/palette.rs` rejects every
previous palette (blue-grey, emerald, violet, peacock, warm paper) in `#hex`, `0x` and decimal r, g, b form.

Entity map: `scripts/build_entity_map.py` builds `scripts/data/entity_clubs.tsv.gz` and `entity_players.tsv.gz` from the Reep register (release 2026-11-23.1, CC0, https://reep.football): canonical clubs and players with WhoScored, Transfermarkt, Opta, FotMob, SofaScore and Understat ids plus aliases. `hub-core/src/entities.rs` is the only resolver every feed goes through; ESPN ids and FPL ids are not in Reep, so FPL matches by Opta code and ESPN by name aliases. The crest download reads the same tables.

## Tables, team seasons, BVB and season compare

- League table (`screens/tables.rs`): one pill per Top 5 league, sortable columns (MP W D L GF GA GD Pts xG xGA xGD PPDA Tilt%), frozen club column with the stat columns scrolling sideways on narrow screens, zebra rows, hover BG_HOVER, GD and xGD in the rating colours, points in lime. A row opens the team season.
- Tables has three pages: Clubs (the league table), Players and Charts (`screens/player_stats.rs`, figures from
  `hub-core/src/player_table.rs`, file `player_seasons.json`). Players: one line per player and competition, season
  totals or per 90, stat groups Attack, Passing, Defending, Goalkeeping and Cards, every heading sorts, the name column
  and the heading stay in view, only the lines in view are drawn. Per 90 starts at 270 minutes, totals at any.
  A count the stored matches do not have yet reads a dash or hides its column, never a zero.
- Charts: a scatter of any two stats (one plot per league, each on its own scale, under All five), the fifteen best as bars,
  and the middle half, median and best per league (always per 90). One series colour (SERIES_A); lime marks the searched
  or tapped players only; solid diagonal where goals meet xG or assists meet xA; dashed lines are medians.
  Axes (`player_table::Axis`) are cut to the players shown, so the best stand near the top right corner: reversed and
  labelled so where fewer is better, a root scale where most crowd at the low end, 270 minutes as floor for shares.
- Team season: crest on its silver plate and place, serif club name, stat cards, a match log with W/D/L badges, and the aggregate boards (xG for and against by match, average positions of the squad) in the series colour of the side.
- BVB tab (`screens/bvb.rs`): first-class nav destination in both layouts, built only from data the app
  already has. Dortmund hero (crest plate, form, league position/points, xG/xGA/xGD and xPts chips),
  next fixture from the ESPN feed, Dortmund match list across Bundesliga and Champions League opening
  the existing match hub (latest match featured in lime), Bundesliga table context with Dortmund
  highlighted in yellow and an xPts column, team-season entry, and the squad from the scouting index.
  xPts is expected points per match from xG for/against via independent Poisson scorelines, summed over
  event matches and labelled as such in the UI. Empty states point at the Home weekly pull / Settings
  league data. Wide windows put matches beside table and squad.
- Season compare: the same rows, radar (rank among every club with rows) and boards as the match comparison; left club series A, right club series B.
- Board colours: `theme::BoardColorMode`. `MatchTeamColors` for the Match hub and Viewer (club colours raised against BG_SURFACE); `CompareSeries` for Compare boards (`Scene::recoloured`).
- PPDA: Settings > PPDA definition picks Standard (Trainor 2014, all opponent passes) or Hudl StatsBomb (completed opponent passes only). Both are stored per match, so on-screen numbers follow the setting at once; PPDA board footers name the definition a match was built with.
- Definitions: `hub-core/src/definitions.rs` holds the vendored metric definitions (PPDA, field tilt, xG, xGOT, progressive passes, line-breaking, high regains and more) used by the tooltips of the Compare rows.

## Home, match hub and goal replays (computer layout)

- Home is a dashboard (`screens/home.rs`): search field, the latest report as the lime hero, latest results one
  line each (`match_row`), table, season leaders. Matches lists every match by day, only the lines in view drawn.
- Search (`screens/search.rs`): Ctrl or Cmd K anywhere. Matches of the five leagues and Dortmund's Champions
  League nights only.
- Match hub (`screens/hub.rs`): pages Overview, Goals in 3D, Stats board in the top line from 1080 pt. The
  overview shows one pitch at a time behind a switch, so it stands on one screen of a computer.
- Stats board (`screens/stats_board.rs`, its views in `screens/stats_data.rs`): every board of the report on the
  one felt board of the creator, never a gallery. The panel on the right picks the stat, the row above the team,
  the half and the page, the time line below plays the match. Colour is the team; the shape and the line say what
  happened (star: goal); BOARD_CHALK marks what led to something, a faint line what did not. Dark and green
  shirts are lifted (`on_felt`) so they do not sink into the grass. Charts stand on the same felt, darkened.
  Discs that would cover each other are moved apart just enough to read (`spread`), names look for a free place
  (`names`). Export opens the board of the report behind the view.
- One colour per side on every match screen: `style::set_sides` takes the shirts of `App::kits` (club colours,
  the away side changes when they clash), `style::side_col(side)` is the only way charts of a match get a colour.
- Action creator (`screens/creator.rs`): BOARD_* tokens for felt (#2B7340, #246338), chalk (#F4F0E4) and the wooden frame (#4A2A16, #7A4824). Passes are lime lines, dribbles wavy SERIES_D, runs dashed TEXT_PRIMARY, shots thick SERIES_B, with the same colours on the time line.
- Goals in 3D (`replay.rs`, `stage3d.rs`, `screens/goals.rs`): STAGE_* tokens for grass, lines, ball, keepers and
  one skin tone for everybody. The figures are nobody's likeness. The line under the picture says what is
  recorded and what is reconstructed; keep it true when the replay changes. Paused means nothing covers the
  picture. Without OpenGL 3.3 the same play is shown from above.
- Minutes are written as football does: 45+2' and 90+4' (`Event::label_minute`). Charts over the match run on a
  time line that includes added time and take their labels from `hub::Clock`. Own goals are named as such.

## External feeds, history and guardrails

- Hard invariants: nothing dated before 2000-01-01 (`catalog::DATA_FLOOR`) and no betting or odds data in structs, caches, fixtures or UI strings. `hub-core/tests/guardrails.rs` scans sources and fixtures for both.
- History: Settings > Historical seasons imports football-data.co.uk season files from 2000-01 with a column allowlist; rows are box scores (`Capability::BoxScoreOnly`) kept in a separate gz file and merged in memory. xG, xGD, PPDA and field tilt read a dash where no event data exists. The season picker on Tables selects any imported season.
- Upcoming fixtures: ESPN scoreboard and standings for the Top 5 leagues plus the Champions League, pulled only when the weekly update button is pressed, shown as a card on Home and on Team Season with crests on silver plates, local kickoff time and Preview in Compare (opens Compare > Season with both clubs). The BVB tab reads Dortmund's next fixture from the same feed.
- FPL: Fixture Difficulty Rating as `style::fdr_badge` (1 and 2 green, 3 amber, 4 and 5 red, 5 on a stronger tint) and availability as `style::status_badge` (red injured, suspended or out; amber doubtful) on Premier League Scout rows and cards.

## Fantasy

- Screen `screens/fantasy.rs` (sidebar and bottom-nav item, Cmd or Ctrl + Shift + F), four tabs in a `tab_row`: Team, Transfers, Plan, Best buys. Order and flow follow the official manager; colours, type and components are ours, no official artwork. Leagues are left out: there is no data for them.
- Team (`screens/fantasy_views.rs`): figures (market value, bank, deadline), matchday strip (official points of past matchdays, then three projected ones with `~`; the chosen one is lime and drives the pitch; a past one shows what each player of today's squad scored on it, a Star 1.5 times that, half a point rounded up as in the official app), Star and formation cards, the eleven as charcoal shields on a dark green pitch (`STAGE_GRASS` sunk into `BG_BASE`; Star: lime edge and star; out: red ground), bench strip, full squad by position with sub out and sub in. First press marks a player in amber, the second on somebody who can take the place swaps them.
- Player row, the same in squad and market: portrait, name with position chip, crest and club, total, average, last five matches (green tick started, amber arrow substitute, red bar did not play), next match as two club codes with day and time, our projection in lime with a green or red arrow for the next opponent; at the right a `BG_BASE` block with price and one action. A blocked action says why instead.
- Transfers: search, filter (a page on a phone, a side column from 1000 up), rows by price, and a drawer at the bottom with bank, number of transfers, Squad or All, Confirm. Transfers are a draft until confirmed; nothing is sent to the official game.
- Player page (from any row, shield or card; back closes it first): head, ten tiles (the official eight, then our two), next matches, chance to start, official points and minutes of every matchday, projection, season points; Buy or Sell and Star at the bottom.
- Plan: ranked transfer plan, the next three matchdays, the source card (what is official with its date, what is ours, matching report and calibration) and the accuracy of past projections. After the deadline the official figures turn amber and every tab says "OUT OF DATE".
- Best buys: position chips, club dropdown, minimum minutes slider, sort selector; three Star player cards, the first one lime; the table with a frozen player column and figures that scroll sideways. Sixty rows, then "Show more". A missing figure is a dash, never 0, and sorts last.
- A player whose club is unknown carries a `CLUB ?` tag (RATING_MID), `?` for the opponent and no crest guess; a price list with overcrowded clubs puts a RATING_LOW warning on the source card in place of the plan.
- Engine `hub-core/src/fantasy.rs`: the 2026/27 position-scaled matrix, the match scorer, floor and ceiling per 90, the buy score and the squad rules. Shortlist, squad, eleven, Stars, start chances and hand-set prices (only used without an official snapshot) persist in `fantasy.json` of the data folder.
- Projections: `fantasy::project` builds one `MatchdayProjection` per player and matchday (`expected_pts = start_prob * model.per_match * fixture_multiplier`; `fantasy_model::fit` makes `per_match`; the multiplier is the opponent's strength, 0.8 to 1.25, times `HOME_EDGE`, 5% either way, and `fill_strengths` stands in for clubs without matches; `per_match`: half xG and xA, shrinkage to the position mean, form, usual minutes, one factor per position to the official points per match); Best Buys, the Star cards, the solver, the planner and the scorecard all read that table. The start chance (100 Fit, 75 Doubtful, 25 Bench, 0 Out) is set on each row and persists in `fantasy.json`, with the budget cap and any override of the extra event points.
- Solver: `fantasy::solve_squad` is an exact mixed-integer search (microlp branch and bound) for the best 15-player squad within the budget, its eleven over every valid formation and the three 1.5x Stars; a provable dominance pruning keeps the optimum unchanged and a brute-force test checks it.
- What is kept: squad, watchlist, settings and the open draft of transfers live in `fantasy.json` (a file that cannot be read stays beside the new one as `fantasy.broken.json`). The import folder is looked at each time Fantasy opens; a team sheet replaces the squad and the draft only when its own date is new, never because of a newer price list.
- Sizes: rows, strip and tiles follow the text size, the shields on the pitch do not. On a narrow phone the action block goes below a player's figures; on a turned phone the tabs replace the title and the bar is one row. A toast stands above the bar.
- The Model Accuracy card is fed by `fantasy_predictions.json`, saved before each matchday's first kickoff and scored once its matches are on the device.
- No feed pulled: the Next 3 column falls back to the unplayed fixtures of the season (marked ~, order estimated) and a short feed is filled up to three matchdays.
- Character designer (`screens/designer.rs`): the figure left in a CARD_RADIUS stage, options right from Wide up, one column below that. Pictures of haircuts and beards are square tiles with CONTROL_RADIUS, the chosen one has a 3 px lime ring and a lime label; colours are 32 px circles in 48 px targets with a lime ring. Colours on offer are the tokens `CHAR_HAIRS`, `CHAR_DYES`, `CHAR_SKINS`, `CHAR_EYES`, `CHAR_BANDS`; `CHAR_HAIR`, `CHAR_IRIS` and `CHAR_INK` repeat the defaults of the video engine. They colour the figure only, never the interface.
