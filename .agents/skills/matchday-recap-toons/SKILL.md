---
name: matchday-recap-toons
description: Make a dark, cinematic football match recap short (9:16, with 16:9 as an option) in Remotion from match data: key actions replayed as pucks on a felt tactics board on a desk, animated from actions.json (coordinates, VAEP, goal chains), cut-out caricature puppets of the players reacting between actions, stat lower thirds, word-timed captions and a TTS voiceover. Use for a Bundesliga or other matchday recap video, a tactics-board replay, or /matchday-recap-toons.
---

# matchday-recap-toons

Turns one match's data into a 30 to 60 second short: a felt tactics board under a desk lamp, at 1 metre of pitch = 1 centimetre of board, where every key action of the match is replayed from the event data, cut against hand-drawn puppets of the players acting the moment. Everything is code and renders on the CPU with Chrome. No broadcast footage is used anywhere.

`video/` at the repository root is the working Remotion project, with the whole look wired and a finished demo built from synthetic data (two invented clubs, four key actions). Build on it; do not rebuild it. The Data Hub app writes each built match's input to `<data>/matches/<id>/recap_input.json` (`crates/hub-core/src/recap.rs`) and renders it from the match screen's Recap video card (`crates/hub-app/src/recap_video.rs`).

This covers phases 3 and 4 of the matchday recap workflow (render benchmark and pilot video). It reads what the earlier phases produce. In Data Hub, phases 1 and 2 are `matchhub::recap` (actions.json and recap_input.json, written next to every built match, deterministic: VAEP, xG and the scouting index decide, never a model); its copy is template text until a writer agent replaces it.

## 0. Setup

Needs Node.js 20+, FFmpeg and an installed Chrome. Python 3.10+ for the voice and mix tools. Optional: `pip install piper-tts` plus a Piper voice (local TTS), `faster-whisper` (word timings).

1. In `video/`, run `npm install`.
2. Render with the installed Chrome (Remotion's own browser download often fails):

```
npx remotion still src/index.ts Recap out/test.jpg --frame=120 --scale=0.5 --gl=angle --timeout=240000 --chrome-mode=chrome-for-testing --browser-executable="<path to chrome>"
npx remotion render src/index.ts Recap out/recap.mp4 --props=work/<match>/input.voiced.json --scale=1 --concurrency=3 --gl=angle --timeout=240000 --chrome-mode=chrome-for-testing --browser-executable="<path to chrome>"
```

Compositions: `Recap` (1080 x 1920), `RecapWide` (1920 x 1080, same timeline), `CastSheet` and `CastSheetAway` (one team's puppets in kit, for a look check). Without `--props` they render the demo. `--scale` must give whole-pixel sizes (0.25, 0.5 or 1). The duration comes from the data, never from a typed number.

## 1. Data contract

One object, `{ "input": RecapInput }`, passed with `--props`. Types and comments: `src/recap/types.ts`. A complete example: `examples/demo-input.json` (the same data as `src/recap/demo/match.ts`).

- `match`: competition, season, matchday, date, `home` / `away` teams (`name`, `short` 3 letters, `kit` and `keeper` kits as plain colours: shirt, trim, shorts, socks, pattern plain / stripes / hoops / sash), final `score`, and `coords`.
- `coords`: `"attacking"` (default, WhoScored style: every row in its own team's attacking direction) or `"home"` (one fixed frame, home attacking toward x = 105). Get this right first: a wrong value mirrors every save and tackle.
- `players`: id, name, number, side, pos (GK, DF, MF, FW), `slot` (formation slot in metres in the team's own attacking frame, own goal at x = 0), optional `on` [from, to) minutes for substitutes, optional puppet `look` (hair, hairColor, facial, glasses).
- `actions`: rows of `actions.json` as phase 1 writes them: id, period, t, minute, side, player, kind, success, x, y, end_x, end_y, possession, sequence, vaep_off, vaep_def, xt_added, xg, psxg, and `goal: true` on the scoring shot. Only rows referenced by a key action chain are needed.
- `recap`: `key_actions` (id, kind goal / chance / save / tackle / interception / other, minute, side, player, assist, `chain` of action ids from the first own-team event of the possession, vaep, xg, `score_after` on goals), `player_of_match` (player, vaep, `outlier` {metric, value, pct, baseline}, `stats` chips), `best`, `quiet`. `quiet` is never shown: the phase 2 rule keeps "worst" out of the video until the selection is validated.
- `copy`: `headline`, `hook_vo`, per action `caption` (10 words at most) and `voiceover`, `potm_line`. Every number in it must come from the recap (the writer's fact checker).
- `voice`: `{ src, words }`, written by `tools/tts.py`. Without words, captions are estimated at 2.5 words a second.
- `credit`: the end card line. Default: "Data: WhoScored / Opta. Positions reconstructed from event data."

## 2. Time everything from the planner

`src/recap/plan.mjs` is plain JavaScript shared by the render and the tools, so the writer, the voice and the cut all use the same times.

- `node tools/timeline.mjs <input.json>`: every segment (seconds and frame range) and every voiceover slot (start, and the most seconds the line may run). Give the writer these slots: at most `max x 2.5` words per line.
- `node tools/timeline.mjs <input.json> --motion`: also each key action's motion plan (the workflow's `motion.json`).
- Structure: hook 2.4 s, then per key action in match order its board clip (6 to 12 s, set by the chain) and a 2.2 s puppet reaction (`react: false` skips it), player of the match 3.6 s, end card 2.4 s. Keep a vertical short under 60 s: about 4 to 5 key actions.
- To check or re-render one beat, take its frame range from the timeline and render with `--frames=a-b`.

## 3. The board (from the 1-metre pitch prompt pack)

`src/recap/Board.tsx`. Scene units are 10 cm, so one pitch metre is `S = 0.1` and `pw(x, y, h)` turns pitch metres into the scene. The felt top is y = 0, the desk top `DESK = -0.2`.

- `DeskWorld`: dark wood desk, an architect's lamp top left with a warm 3000 K pool, coffee cup, chalk and pencil for scale.
- `Board`: wooden frame with a raised rim, dark green felt with mowing stripes and fibres, chalk lines at true measurements (centre circle 9.15 m, boxes 40.32 x 16.5 and 18.32 x 5.5, spots at 11 m, arcs, corner arcs, 12 cm lines), rubbed and dusty, drawing on in order with `lines` 0..1; goals; low ad boards (house text only, never a real sponsor).
- `Puck`: 3 cm magnetic puck in the kit colour with the shirt number on top, soft contact shadow, `drop` for the settle, `glow` while the player is on the ball, `dim` for players off the action. Keepers use the keeper kit.
- `RunPaint`: the pack's prompt 06. The board is grey; the colour wipes back in behind the ball with a soft edge and a thin glowing line follows the run.
- `NameRise`: the scorer's name rises out of the grass in the team colour. `Stamp`: GOAL slams onto the board.
- Not built, on purpose (the workflow's "not now"): pucks unfolding into 3D players, real off-ball tracking.

## 4. Motion from events

`planAction` turns one key action's chain into keyframes; `boardAt` samples every puck at a time.

- The team in possession when the chain begins always attacks toward x = 105: left to right on the wide camera, up the screen on the vertical one. The other team's rows are mirrored.
- Pass: the ball flies 0.4 to 1.2 s by distance, lofted above 28 m. Carry: puck and ball together. Shot: to the goal mouth, or its end point if it missed; goals land just inside the net. Save and duel: a short pop at the spot.
- Real pauses between touches are kept short (a quarter of the real gap, 0.08 to 0.5 s). The clip opens with a 0.9 s push-in and holds 1.3 s at the end, 2.2 s after a goal.
- The player on each event sits at its coordinates on that key; a pass hands the ball to the next event's player at the pass end point.
- Off-ball pucks: formation slot moved with the ball (block shift 40 to 45 percent, ball-side shift 22 percent, keepers almost fixed), then pushed apart so no two pucks overlap. This is a reconstruction: every board shot carries "positions reconstructed from event data".

## 5. Shot grammar

- The board carries the play; the puppets carry the emotion. Never two puppet beats in a row, never a board clip without its lower third.
- One key action per clip. The camera pushes in from the whole board to follow the ball (`follow` in `Recap.tsx`), keeping the far goal in the upper third on the vertical frame.
- Reactions by kind (`reactRoles` in `Recap.tsx`): goal, the scorer cheers and hops, the assister points; chance, the shooter's facepalm, the passer complains; save, the keeper's smug nod, the shooter's facepalm. Add kinds there, with beats staggered 0.3 to 0.6 s.
- Player of the match stands on the centre spot under a floodlight, holding the trophy, with stat chips and the outlier line ("97th percentile xG for Bundesliga strikers").
- On-screen numbers come from the data. Keep wording short and your own.

## 6. The look

- Moods in `src/recap/look.ts`: `DESK` (the board at night: one warm lamp, cool rim, deep vignette) and `FLOOD` (player of the match: hard white light from above, green bounce off the felt).
- Keep faces lit: the reaction shot adds a warm point light near the puppets.
- Light shafts go behind characters, never across faces. Emissive props stay under about 1.2 or they burn out.
- Type (`src/recap/Overlays.tsx`): `LowerThird` (team-colour rule draws on, name in tracked Poppins capitals, typed Courier stat slug, optional chips), `Scorebug`, `Slug`, `HookTitle`, `EndCard`, `Reconstructed`. Captions from `src/inkbeat/core/captions.tsx`.
- Formats (`src/recap/format.ts`): the vertical safe area keeps clear of the Shorts / TikTok / Reels interface (top 210 px, bottom 440 px, right 150 px). Captions sit at 60 percent of the height on 9:16 and 86 percent on 16:9.

## 7. Puppets

- Drawn by `src/toon/rig2d.gen.js` as SVG and shown on flat cards in the 3D set (`Cutout`). Football outfit: `outfit: { type: "kit", color, accent, trim, pants, socks, stripes | hoops | sash, number, sleeve: "short" }`. `puppetOf(input, id, prop)` in `src/recap/cast.ts` builds it from the team kit and the player's `look`. Props: ball, trophy, mic, flag, paper.
- Hair: side, short, long, bun, curly, sides, none. Facial: moustache, walrus, big.
- Real players are caricatures in this style, named in a lower third. Never trace a photo, never draw a crest or a sponsor; kits are plain colours.
- Do not `flip` a kit puppet: it mirrors the shirt number. Turn it with `yaw` in its beats instead.
- Poses: idle, hips, point, hold, spread, facepalm, cheer. Expressions: neutral, smug, angry, shocked, suspicious, weary, bored, sad, crying, sleepy, happy.
- Acting is a list of beats `{ t, pose, expr, dur?, yaw?, pitch?, lean?, head?, talk?, wag?, nod?, hop?, stomp? }` passed to `perform(reg, key, spec, beats, u, t, seed)` in `src/toon/act.ts`. The first beat is `t: -1`. The rig draws every in-between with anticipation, overshoot, blinks and a lagging off-hand.

## 8. Async puppets and the redraw rule

`ThreeCanvas` only redraws when the frame changes. Per-frame puppet drawings load asynchronously, so every view that shows a puppet needs:

```tsx
const live = useLiveSprites(reg);
<View ...>{scene}<Redraw ver={live.ver} done={live.done} /></View>
```

Without `Redraw` puppets go missing on random frames. Keep every frame a pure function of the frame number: no `Math.random`, no `Date`.

## 9. Voice and sound

1. Voice: `python3 tools/tts.py <input.json> --engine piper --voice <voice.onnx>` (or `--engine say --voice Daniel` on a Mac, no install). It synthesizes each line into its timeline slot, speeds a long line up to 1.12x at most and otherwise stops and names the line to shorten, then writes `public/vo/<match id>.wav` and `<input>.voiced.json` with word timings. Add `--whisper small.en` for aligned words.
2. Render with `--props=<input>.voiced.json`.
3. Mix: `python3 tools/mix.py out/recap.mp4 <input>.voiced.json --music <bed>` adds effects from the timeline (whoosh on cuts, boom on goals, ticks under lower thirds, pop on the score bug) from your own `public/sfx/` files, ducks the music under the voice, normalises to -14 LUFS and runs the ffprobe checks (duration, streams, resolution, loudness). Exit code 1 means needs_review.
4. Use your own effects and a royalty-free music bed. Do not ship licensed sounds inside a project you share. Check a Piper voice's own licence before monetising.

## 10. Build and check

1. `npx tsc --noEmit` before every render.
2. `node tools/timeline.mjs` and check the lines fit their slots before any voice work.
3. Render 10 to 12 stills across the short at scale 0.5 (one in each segment, plus each goal 0.4 s after `goalAt`) and tile them into one sheet. Look for: heads cut off, text inside the interface margins, a lower third over the captions, the GOAL stamp out of frame, pucks overlapping the ball carrier, mirrored numbers.
4. Render `CastSheet` and `CastSheetAway` for a new pair of teams: kit colours too close need the away team's second kit.
5. Render the short, make a 2 fps contact sheet from the video and look again.
6. Tell the user what was checked and what was not (for example, not watched at full speed, voice not heard).

## 11. Before anything is published

- The events are WhoScored's, from Opta. Credit the source on every video; read the terms before a public or monetised channel (the workflow doc's licence section).
- Every board shot says positions are reconstructed. Do not remove it.
- No crests, sponsors or exact kit designs. Plain kit colours only.
- A human looks at every video before it goes out.

## 12. Mistakes already paid for

- Simple pose swaps read as cheap. Use beats with in-betweens, stagger and reactions.
- Non-ASCII text in a JSX attribute string shows raw escape codes: use `text={"M\u00fcller"}`.
- A 3D stamp placed by guesswork lands half out of frame. Check a still at the frame it appears.
- A camera that follows the ball all the way to the goal line shows mostly desk on 9:16: the follow point is clamped short of the goal.
- Never type a cut time by eye: every time comes from `buildTimeline`.
