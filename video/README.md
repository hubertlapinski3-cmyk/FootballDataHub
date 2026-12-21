# matchday-recap-toons starter

Remotion project behind the matchday-recap-toons skill. See SKILL.md one folder up.

- src/recap/Recap.tsx: the short (hook, board clips, puppet reactions, player of the match, end card); compositions Recap (9:16) and RecapWide (16:9) in src/Root.tsx.
- src/recap/plan.mjs: motion planner and timeline, shared with the tools (types in plan.d.mts).
- src/recap/Board.tsx: desk world, felt board, chalk lines, pucks, ball, colour wipe, name rise, stamp.
- src/recap/types.ts: the data contract. src/recap/demo/match.ts and examples/demo-input.json: synthetic demo data.
- src/toon/: the 2D puppet rig (with the football kit), cut-out cards, acting and camera helpers.
- src/inkbeat/: toon post chain, moods and kit helpers.
- tools/: timeline.mjs (segments, voice slots, motion plans), tts.py (voiceover), mix.py (effects, music, loudness, checks).
