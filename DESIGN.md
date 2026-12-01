# Data Hub design system: fixa

Data Hub's visual identity follows the fixa film-lab board: warm paper ("Print"), forest-black darkroom
("Darkroom"), one emerald ("Fixer"), Schibsted Grotesk type and a halftone dot motif.

The app is Rust + egui (NativeActivity), not Jetpack Compose. Material 3 roles below are the naming
contract; the tokens live in `crates/hub-app/src/style.rs`, and screens read only those constants and
helpers (`card`, `cta`, `ghost`, `chip`, `metric_chip`, `tab_row`, `back_button`, `section_title`,
`backdrop`, `halftone`).

## Colour tokens

| Token | Hex | Use |
|---|---|---|
| `FIXER` | `#1C7C54` | Primary: CTA fill, active nav disc, selected chips, chart highlight |
| `FOREST` | `#145A3D` | Emerald 1: primary text accent on Print, active nav label |
| `SAGE` | `#6BA68B` | Emerald 3: links, tab underline, index markers and accents on Darkroom |
| `MINT` | `#C5DFD2` | Emerald 4: pale series / category cards |
| `PRINT` | `#F5F3EE` | Light surface; text on Darkroom and on Fixer |
| `PRINT_CARD` | `#E9EFEA` | Light surfaceContainer |
| `PRINT_CARD_HI` | `#DCE7DF` | Light surfaceContainerHigh (metric chips, disabled CTA) |
| `PRINT_MUTED` | `#4F5F56` | Light onSurfaceVariant |
| `PRINT_LINE` | `#C9D6CD` | Light outlineVariant |
| `INK` | `#0B1510` | Dark surface; text on Print |
| `ROOM_CARD` | `#12211A` | Dark surfaceContainer |
| `ROOM_CARD_HI` | `#1A2E24` | Dark surfaceContainerHigh |
| `ROOM_MUTED` | `#A3B3AA` | Dark onSurfaceVariant |
| `ROOM_LINE` | `#24382D` | Dark outlineVariant |
| `ERROR_PRINT` / `ERROR_ROOM` | `#B3261E` / `#F2B8B5` | Error text and destructive fills |

Team colours on boards come from the match theme (club colours) and are data, not brand.

### Material 3 role mapping

| Role | Print (light) | Darkroom (dark) |
|---|---|---|
| surface | `PRINT` | `INK` |
| surfaceContainer | `PRINT_CARD` | `ROOM_CARD` |
| surfaceContainerHigh | `PRINT_CARD_HI` | `ROOM_CARD_HI` |
| onSurface | `INK` | `PRINT` |
| onSurfaceVariant | `PRINT_MUTED` | `ROOM_MUTED` |
| outlineVariant | `PRINT_LINE` | `ROOM_LINE` |
| primary / onPrimary | `FIXER` / `PRINT` | `FIXER` / `PRINT` |
| primary as text | `FOREST` | `SAGE` |
| error | `ERROR_PRINT` | `ERROR_ROOM` |

### Measured contrast (WCAG 2.x, computed from the hex values)

| Pair | Ratio |
|---|---|
| `INK` on `PRINT` / `PRINT_CARD` / `PRINT_CARD_HI` | 16.8 / 15.9 / 14.7 |
| `PRINT_MUTED` on `PRINT` / `PRINT_CARD_HI` | 6.1 / 5.3 |
| `PRINT` on `INK` / `ROOM_CARD` / `ROOM_CARD_HI` | 16.8 / 15.1 / 13.0 |
| `ROOM_MUTED` on `INK` / `ROOM_CARD` / `ROOM_CARD_HI` | 8.5 / 7.6 / 6.6 |
| `PRINT` on `FIXER` (CTA label) | 4.66 |
| `SAGE` on `INK` / `ROOM_CARD` | 6.6 / 5.9 |
| `FIXER` on `INK` | 3.6: graphics and large shapes only, never body text |
| `ERROR_PRINT` on `PRINT`, `ERROR_ROOM` on `INK` | 5.9 / 10.9 |

## Typography

- App UI: **Schibsted Grotesk** Regular / Medium / SemiBold, bundled in `crates/hub-app/assets/fonts/`
  (OFL). The files are static instances cut from the variable font with **tabular figures frozen
  into the digit glyphs**, because egui cannot switch OpenType features: every number in the app is
  tabular.
- Helpers: `head()` SemiBold display, `bold()` SemiBold, `semi()` Medium, `body()` Regular. All take
  the in-app text size (Settings > Text size, 100–150 %).
- Hero figures use `-0.02em` tracking (`extra_letter_spacing`).
- Boards keep Inter and Barlow Condensed (`board_font`), the faces their layouts are measured in, and
  do not follow the text-size setting (they zoom with pinch instead).
- No serif italic is bundled yet; empty-state taglines use Schibsted Regular.

## Shape and spacing

- Primary button: full pill, `FIXER` fill, `PRINT` label. Secondary: 1dp outlined pill in `INK`
  (Print) or `PRINT` (Darkroom).
- Chips: pill, outlined when idle, `FIXER` fill when selected.
- Cards: 20dp radius, tonal step only (no shadows, no strokes).
- Bottom navigation: pill container in `PRINT_CARD` / `ROOM_CARD`, active item on a `FIXER` disc.
- Touch targets: 48dp minimum, 8dp minimum gap.
- Section headers carry an editorial index marker (`No. 01`) in `SAGE`.

## Motif

- `halftone()`: hexagonal dot matrix whose dots shrink toward the edge, in `FIXER`. Used on the
  Darkroom backdrop (top right). Keep it to one motif per screen.

## Charts and boards

- Boards always render in Darkroom: board panels draw in `ROOM_CARD`, the ground is `INK` to `#0F1C15`.
- Tooltips: `SCRIM` (ink) card, `ROOM_LINE` hairline, `FIXER` indicator dot, `PRINT` text. Tap to
  inspect; hover only adds a preview on desktop.
- Legends double as layer toggles; colour is never the only channel (shapes, dashes, labels).

## Known gaps

- Boards stay Darkroom in Print mode (their generator draws for a dark ground).
- System font scale: NativeActivity does not expose it; the app offers its own text size instead.
- `systemGestureExclusion` is not reachable from egui on NativeActivity; edge swipes go to the system.
- Time-frame pill selectors (7D / 30D / 90D / ALL) do not apply: every board covers one match.

## League scout

- League pills: `chip`, one row that scrolls sideways (Saved, All 7, then the seven leagues). Search is a 48dp pill
  in `ROOM_CARD_HI` (Darkroom) or `PRINT_CARD_HI` (Print).
- Leaderboard: a sticky name column (name, club, role badge) beside figure columns that scroll sideways; rows are
  56dp and grow with the text size; digits are tabular. Role percentile badges: `FIXER` fill from 75, `ROOM_CARD_HI` below.
- Season card: the player card layout (hero, four key figures, percentile ring, average position); a forward is
  measured on attacking output only. League players in Compare take the two accents (`SAGE`, `PRINT`) instead of
  team colours.

## Polish checks and credit

The UI went through a redline polish in the style of the unslop method (spacing, colour, icons, copy,
type, layout details, motion). The method is by Damir Sokolovsky (@heydamir),
<https://heydamir.design/unslop>, licensed CC-BY-4.0; no text of it is reproduced here, only the checks:

- Spacing on a 4dp grid; section titles 24dp above and 8dp below; nested radii (outer radius minus padding, never below 4dp).
- Colour: chrome stays in the `PRINT` / `INK` neutral ramps with `FIXER` / `SAGE` as the only accent. No gradients or glows on chrome.
- Icons: 2.4dp strokes, drawn in the colour of their text role, in fixed-size slots. No emoji in UI strings.
- Copy: no trailing period on short labels and captions; no exclamation marks.
- Type: sentence case for labels (no tracked all-caps); weights Regular, Medium and SemiBold; digits tabular; no italics.
- Motion: exponential fling decay, eased zoom (`1 - 0.001^dt`), 0.18 s legend fade, one cubic-out entrance stagger; all of it off under reduced motion.


## Peacock palette (dark theme)

All colour values live in the `:root` block at the top of `crates/hub-app/src/style.rs` (app) and `crates/hub-core/src/theme.rs` (boards). Screens and board renderers hold no hex values.

| Token | Value | Use |
|---|---|---|
| BG_BASE | #04180C | page |
| BG_CARD | #072414 | cards, tables, panels |
| BG_ELEVATED | #0A2E1C | modals, dropdowns, tooltips |
| BG_HOVER | #0F7B6C at 20% | hover |
| BG_SELECTED | #003D2E | selected row, active nav |
| BORDER_SUBTLE | #1C4A33 | dividers, outlines, pitch lines |
| TEXT_PRIMARY / SECONDARY / MUTED | #EAF5EE / #9DBFA9 / #5E8570 | 7:1 / 4.5:1 / large labels only |
| ACCENT_PRIMARY | #1C988B (hover #1C9B88, pressed #0F7B6C) | buttons, links, active filters |
| NAV_TOP to NAV_BOTTOM | #2A157A to #2A1E7A, 180deg | nav bar and page headers only |
| ACCENT_LIVE | #3E5FD9 | live badge, unread |
| SERIES | #1C988B, #3E5FD9, #2A157A, #0F7B6C, #1C9B88 | xG / xA / shots |
| RATING_LOW / MID / HIGH | #D64545 / #E0A83C / #3DBE6B | 3:1 on BG_CARD |
| WIN / DRAW / LOSS | #3DBE6B / #9DBFA9 / #D64545 | badges on 15% tint |

Rules: one button style (ACCENT_PRIMARY fill, BG_BASE text, 6 px radius); cards are flat with a 1 px BORDER_SUBTLE outline and no shadow; tables zebra BG_BASE and BG_CARD with tabular digits; team colours are data, never chrome. `style.rs` tests check the contrast targets. The Print (light) theme keeps its own token set.

## Club crests

`scripts/fetch_crests.py` saves Transfermarkt crests to `<data>/crests/<key>.png`; `matchhub::crests::key` names the files. `App::club_crest` draws the file, or a shield with initials when absent.

## Visuals mapping (egui)

`style::visuals(dark)` builds the `egui::Visuals` of a theme; `style::apply_visuals` sets both the Dark and the Light theme every time, so egui never falls back to its own defaults. No other file assigns surfaces to egui. Frames that are not egui defaults take a token from `style.rs`: `style::card`, `style::glass`, or `Frame::new().fill(BG_*)`.

| egui field | Dark token | Light (Print) token |
|---|---|---|
| panel_fill (CentralPanel, SidePanel, TopBottomPanel) | BG_BASE | PRINT_SURFACE |
| window_fill (Window, popups, menus, dropdown lists) | BG_ELEVATED | PRINT_CARD_HI |
| extreme_bg_color, text_edit_bg_color (inputs, scroll tracks) | BG_CARD | PRINT_CARD |
| faint_bg_color (striped rows) | BG_CARD | PRINT_CARD |
| code_bg_color | BG_ELEVATED | PRINT_CARD_HI |
| window_stroke, widgets.*.bg_stroke | BORDER_SUBTLE | PRINT_LINE |
| widgets.noninteractive / inactive bg_fill | BG_CARD | PRINT_CARD |
| widgets.hovered bg_fill | BG_HOVER | PRINT_CARD |
| widgets.active bg_fill | ACCENT_PRESSED | ACCENT_PRESSED |
| widgets.open bg_fill | BG_SELECTED | PRINT_CARD |
| selection.bg_fill / stroke | ACCENT_PRIMARY / ON_ACCENT | same |
| hyperlink_color | ACCENT_PRIMARY | ACCENT_PRIMARY |
| override_text_color | TEXT_PRIMARY | BG_BASE |
| warn_fg_color / error_fg_color | RATING_MID / RATING_LOW | same |
| window_shadow, popup_shadow | none | none |

The central panel frame is set in `App::frame` (`lib.rs`): BG_BASE in dark, PRINT_SURFACE in light.

Cached boards keep the colours they were built with. `library::PALETTE_STAMP` names the current palette; when it changes, `Library::open` moves `<data>/matches` to `matches.old-palette` once so matches are built again. `tests/palette.rs` fails with file and line on any literal of a previous palette (hex, `0x`, or decimal r, g, b).
