---
name: matchday-recap-toons
description: Make a football match recap video (9:16, with 16:9 as an option) in Remotion from match data: each key action built up on a tactics board from actions.json, then the last pass and the shot in real 3D with chunky cartoon players in kit, a slow-motion replay, the celebration, player of the match, stadium sound and music. Use for a Bundesliga or other matchday recap video, a tactics-board replay, a goal recreated in 3D, or /matchday-recap-toons.
---

# matchday-recap-toons

Turns one match's data into a 45 to 75 second video. Every key action starts on a tactics board under a lamp, then the camera falls into a night stadium where cartoon players act out the last pass and the shot: the real spot, foot and placement, with the runs between reconstructed. Everything is code and renders with Chrome. No footage, recordings, crests or sponsors are used anywhere.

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

Compositions: `Recap` (1080 x 1920), `RecapWide` (1920 x 1080, same timeline), `Created` and `CreatedWide` (a move drawn in the app's action creator, played on the board and then whole in 3D from `input.created`; example `examples/created-input.json`), `Lineup` (every player in 3D, six to a frame, to check looks), `CastSheet` and `CastSheetAway` (the older flat puppets of one team in kit, for a look check). Without `--props` they render the demo. `--scale` must give whole-pixel sizes (0.25, 0.5 or 1). The duration comes from the data, never from a typed number.

## 1. Data contract

One object, `{ "input": RecapInput }`, passed with `--props`. Types and comments: `src/recap/types.ts`. A complete example: `examples/demo-input.json` (the same data as `src/recap/demo/match.ts`).

- `match`: competition, season, matchday, date, `home` / `away` teams (`name`, `short` 3 letters, `kit` and `keeper` kits as plain colours: shirt, trim, shorts, socks, pattern plain / stripes / hoops / sash), final `score`, and `coords`.
- `coords`: `"attacking"` (default, WhoScored style: every row in its own team's attacking direction) or `"home"` (one fixed frame, home attacking toward x = 105). Get this right first: a wrong value mirrors every save and tackle.
- `players`: id, name, number, side, pos (GK, DF, MF, FW), `slot` (formation slot in metres in the team's own attacking frame, own goal at x = 0), optional `on` [from, to) minutes for substitutes, optional `look` (hair, hairColor, hairTips, beardStyle, brows, face, headband, glasses, skin; values in `video/src/recap/types.ts`).
- `actions`: rows of `actions.json` as phase 1 writes them: id, period, t, minute, side, player, kind, success, x, y, end_x, end_y, possession, sequence, vaep_off, vaep_def, xt_added, xg, psxg, and `goal: true` on the scoring shot. Shots also carry `outcome` (goal, saved, off_target, woodwork, blocked), `body` (right, left, head, other), `goal_u` (-1 to 1 across the goal, positive to the attacker's left), `goal_z` (0 to 1 up to the bar), `penalty`, `first_time`; without them the finish is guessed from the end point. Only rows referenced by a key action chain are needed.
- `recap`: `key_actions` (id, kind goal / chance / save / tackle / interception / other, minute, side, player, assist, `chain` of action ids from the first own-team event of the possession, vaep, xg, `score_after` on goals), `player_of_match` (player, vaep, `outlier` {metric, value, pct, baseline}, `stats` chips), `best`, `quiet`. `quiet` is never shown: the phase 2 rule keeps "worst" out of the video until the selection is validated.
- `copy`: `headline`, `hook_vo`, per action `caption` (10 words at most) and `voiceover`, `potm_line`. Every number in it must come from the recap (the writer's fact checker).
- `voice`: `{ src, words }`, written by `tools/tts.py`. Without words, captions are estimated at 2.5 words a second.
- `credit`: the end card line. Default: "Data: WhoScored / Opta. Positions reconstructed from event data."

## 2. Time everything from the planner

`src/recap/plan.mjs` is plain JavaScript shared by the picture, the sound and the tools.

- `buildTimeline(input)`: hook 2.6 s, then per key action `action` (board), `finish` (3D), `replay` (goals, saves, chances) and `react`, then `potm` and `end`. With more than four goals, only goals keep a replay.
- `finishOf(input, ka)`: the last pass and the shot as times and points (`tPass`, `tRecv`, `tShot`, `tEnd`, S, T, outcome, foot, header, penalty). `goalTime` is the moment the score changes.
- `node tools/timeline.mjs <input.json>`: every segment and voiceover slot. Never type a cut time by eye.
- A key action without a shot (tackle, interception) stays on the board and goes to the reaction.

## 3. The stage (`src/stage`)

Plain three.js in one canvas, one pure function of time: `Show.draw(T, frame)`. No `Math.random`, no `Date`, no async drawing.

- World metres: x along the pitch (the attack always runs to +x), y up, z across, centre spot at 0. `w2` in `play.ts` converts pitch metres; y grows to the attacker's left, so z = 34 - y.
- `show.ts`: one method per segment. Cameras in the finish and the replays are not typed: `fit(pos, points, ...)` turns and zooms until the listed points (shooter, ball, goal, keeper) sit inside the clear part of the picture. `clearView` removes anyone who would block the lens during that shot.
- `play.ts`: who runs where, the ball's path, the keeper's dive, the net. `pose.ts`: poses as numbers, blended over time. `figure.ts`: one sculpted, skinned body with a drawn face. Hair, beard and skin tone come from the player's cached portrait when Data Hub has a safe match (`recap::add_portraits`, at render time); without one, a toy skin tone and a haircut from the player id. Known players have a hand-written haircut, beard and face shape in `crates/hub-core/src/looks.json`, which wins over the photo measurement; never write a skin tone there. Face proportions (`build`) are measured from portraits with `tools/measure_faces.py`. Bodies and kits are cloth made by `tools/blender/body.py`; read `tools/blender/RULES.md` before changing a figure. An own goal is staged for the team it counts for, struck by the man who scored it, who holds his head. Tackles and interceptions stay on the board. Haircuts, beards and face shapes live in `head.ts`; look at them with the `Lineup` composition. The photo itself is only shown flat, with its credit, on the scorer and player of the match strips, only when its licence is known, and never on the figure.
- `world.ts`: pitch lines at true size, goals, a crowd that rises with the play, floodlights, grass blades near the lens. `board.ts`: the tactics board and its pucks.
- `src/recap/crew.mjs`: where all 22 are at every moment of a board move. Recorded touches (and `input.positions`, when given: one point per player about every 0.5 s) are pins that hold; everyone else follows a recorded attack whose ball path is most like ours, on top of a small network for team shape. Speed and acceleration stay human and pucks keep 4 m apart. The data is `movement.mjs`, made by `tools/build_movement.py` from SkillCorner Open Data (MIT licence, credit SkillCorner). A move whose row has `restart` corner, or free kick sent into the box, starts from one of 18 recorded set pieces. Players without a pin are estimates, about 8 m off the true places on average.
- `light.ts` and `post.ts`: one lighting model, soft shadows, film curve. No lens blur, bloom, flashes, grain, shakes or wipes: the picture stays plain.
- 60 frames a second (`FPS` in `plan.mjs`), every frame drawn. `steady()` averages a camera over half a second inside its shot, `sampleActor` averages each pose over a tenth of a second, narrower at a strike. New movement goes through these, so nothing jerks.
- A beaten keeper leaves at least 0.3 m of clear air around the ball (`beaten()` in `play.ts` tries dives until one does).

## 4. Shot rules

- The board tells who and where; the 3D tells how it was struck. The disclosure "Movement reconstructed from match data" stays on both.
- On the board all 22 are in the picture from the first frame to the last: one still camera a move (`whole()` in `show.ts`), no dimming, no caption or label over the pitch. Judge it on frames in a row, never on one still.
- One idea a shot. The camera moves slowly and evenly. A finish is one take, the replay runs at one steady half speed.
- Keep the scorer's face or the ball clear of the scorebug (top 13 percent) and the caption (66 to 77 percent of the height on 9:16).
- On-screen numbers come from the data. Wording is short and plain.
- Black, white and the app's lime, plus the kit colours. Nothing else.

## 5. Sound

- `src/recap/cues.mjs` places one sound for each thing that visibly happens, over a crowd bed and music. Files are `public/sfx/*.mp3`, made by `python3 tools/make_sounds.py` (numpy and FFmpeg, no samples). The mix lands near -15 LUFS with the peak near -1 dB.
- Optional voice: `python3 tools/tts.py <input.json> --engine piper --voice <voice.onnx>` writes `<input>.voiced.json`; render with it and the rest drops under the voice, with word captions. `tools/mix.py` then sets exact loudness and runs the checks.

## 6. Build and check

1. `npx tsc --noEmit` before every render.
2. `node tools/stills.mjs Recap out/stills 250,520,633,676 --props <input.json> --scale 0.5` draws chosen frames quickly. Look at each segment, and at the shot and the goal of every finish, in both formats.
3. Look for: someone in front of the lens, the ball or scorer out of frame, a head behind the scorebug, mirrored numbers, two kits too close.
4. Render, then make a contact sheet from the video and look again. Say what was not checked (sound not heard, not watched at full speed).
5. Speed: about 0.6 to 1 s a frame on four CPU cores with no graphics card. The crowd is the largest cost.

## 7. Before anything is published

- The events are WhoScored's, from Opta. Credit the source on every video; read the terms before a public or monetised channel (the workflow doc's licence section).
- The board and the finish say the movement is reconstructed. Do not remove it.
- No crests, sponsors or exact kit designs. Plain kit colours only.
- A human looks at every video before it goes out.

## 8. Mistakes already paid for

- Pitch y grows to the attacker's left. A sign slip mirrors every shot.
- A camera placed by hand loses the ball as soon as the pass is long. Fit it to the points instead.
- One defender near the lens hides the goal. Check `clearView` for every new shot.
- Numbers on shirts and pucks mirror easily. Check one still from behind and one from the front.
- Remotion fails the whole render when one sound file is missing, even with `--muted`.
