# Making 3D for the recap videos with Claude and Blender

Our version of Semichenko's "How to Make 3D in Blender With Claude", cut to what a football recap needs.
Read this before changing a body, a kit, a head or a look. When something goes wrong twice, add the correction here.

## What we take and what we leave

- Blender runs without a window, from a script: `pip install bpy` in a venv, then `python body.py`. Nothing has to be installed on the PC that renders videos.
- Blender makes what code draws badly: cloth. The film itself is drawn by `video/src/stage` (three.js in Remotion), which reads the finished mesh `src/stage/body-mesh.json`.
- Heads and hair stay code (`src/stage/head.ts`), because a new player must work without anyone opening Blender.
- No live connection to somebody's open Blender, no paid model generators, no downloaded characters.

## Rules

1. Every step is a script that can run again from nothing. Never repair a mesh by hand: change the script and run it.
2. Numbers before shapes. Sizes sit at the top of `body.py`; face sizes come from `tools/measure_faces.py`, never from "looks about right".
3. One part at a time: bare body, then shorts, then shirt, then the hems. Look at each part alone (front, side, back) before the next.
4. A caricature pushes what sets a man apart from the average. A look holds distances from the squad's average (`build` in `looks.json`), not absolute sizes.
5. Weights follow rules, not a brush: the torso takes nothing from the arms, hands and boots belong wholly to one bone, a sleeve goes with the arm it covers.
6. Cloth is simulated in the rest pose. Shorts first; the finished shorts are then an obstacle for the shirt, so it hangs outside.
7. Cut hems with planes (bisect). Deleting whole faces leaves teeth.
8. Check that normals point outwards by the sign of the volume, or the cloth falls through the body.
9. After every change render the same view as the reference and put both side by side: `Lineup` next to the portraits.
10. Three repair rounds on one fault at most. After that choose another method.
11. Movement is checked on consecutive frames, not on one still. A foot that stands does not move; measure it.
12. A fresh critic sees only the renders and the references and gives at most five faults, each with a correction in numbers.
13. Keep the version that works until the new one is better in the film.

## Looks and photos

- Photos are a reference for figures. They are never put on a figure and never committed.
- A photo is shown flat only when its source states a licence, with the author's name.
- Check that a photo shows the right man: same surname is not enough (a "Nacho" turned out to be another Nacho).
- Skin tone is measured from a photo when one exists, and otherwise one neutral tone. It is never guessed from a name or nationality.
- A look without a photo is general knowledge and may be out of date. Say so.

## Prompts that work here

- "Change only the shorts in body.py: the leg opening is 0.02 too narrow when the knee is up. Render outfield front and side, then frames 1041 to 1100 as a strip."
- "Measure these portraits with measure_faces.py, put the numbers in looks.json, render Lineup and show me each man next to his photo."
- "You did not make this. Here are the renders and the photos. Five faults at most, worst first, each with a number to change."

## Faults already met

| Seen | Cause | Cure |
| --- | --- | --- |
| White dots on curls | shiny material on small balls | `matt` hair |
| Cloth falls through the body | faces wound inwards | check the volume's sign |
| Shirt inside the shorts | both draped at once | shorts first, then an obstacle |
| Black bodies | a shader value missing in one half | declare it in `pars` as well |
| Orange faces | floodlights add warmth | `litSkin` takes colour and light out first |
| Beard looks like a tan, then like a mask | painted over flat brown skin, too high on the cheek | top edge at the mouth, grey the skin first, speckle it, 68 percent cover (stubble 28) |
| Pale men turn brown in shade | floodlight from behind, little light from the front | `SKIN_FILL`: light from the lens on skin turned away from the key |
| Hair like a shiny helmet | highlight 0.2 | 0.055, and a wide soft one |
| Replay shows only grass | the ball was still 6 metres out, or the lens too close | start 0.12 to 0.2 seconds before contact, keeper whole in the frame |
