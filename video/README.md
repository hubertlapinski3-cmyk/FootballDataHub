# matchday-recap-toons

Remotion project behind the matchday-recap-toons skill (`.agents/skills/matchday-recap-toons/SKILL.md`).

- `src/recap/Recap.tsx`: the video; compositions `Recap` (9:16) and `RecapWide` (16:9) in `src/Root.tsx`.
- `src/recap/plan.mjs`: motion planner and timeline, shared with the tools (types in `plan.d.mts`). `finishOf` times the last pass and the shot, `replayOf` the replay at half speed.
- `src/recap/cues.mjs`: every sound cue, from the same timeline.
- `src/recap/Overlays.tsx`: scorebug, captions, shout, title and end card.
- `src/recap/types.ts`: the data contract. `src/recap/demo/match.ts` and `examples/demo-input.json`: synthetic demo data.
- `src/stage/`: the 3D engine, plain three.js. `show.ts` (every shot and camera), `play.ts` (who runs where), `pose.ts` (poses), `figure.ts` (the player), `world.ts` (pitch, goals, crowd, grass), `board.ts` (tactics board), `light.ts` and `post.ts` (shading, lens, grade), `sdf.ts` (sculpting).
- `src/toon/`, `src/inkbeat/`, `src/recap/Board.tsx`: the older flat puppets and board, used by the cast sheets.
- `tools/`: `stills.mjs` (fast stills while working), `make_sounds.py` (makes `public/sfx`), `timeline.mjs` (segments, voice slots), `tts.py` (optional voiceover), `mix.py` (voice mix, loudness, checks).
