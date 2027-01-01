// Print the video timeline for an input file: segment starts and lengths (seconds and frames), and the voiceover
// slots the writer and tools/tts.py must fit. Uses the same planner as the render.
//   node tools/timeline.mjs examples/demo-input.json            -> JSON on stdout
//   node tools/timeline.mjs examples/demo-input.json --motion   -> also every key action's motion plan (motion.json)
import { readFileSync } from "node:fs";
import { buildTimeline, planAction } from "../src/recap/plan.mjs";

const [file, ...flags] = process.argv.slice(2);
if (!file) {
  console.error("usage: node tools/timeline.mjs <input.json> [--motion]");
  process.exit(2);
}
const raw = JSON.parse(readFileSync(file, "utf8"));
const input = raw.input ?? raw; // accepts the bare RecapInput or Remotion props { input }
const tl = buildTimeline(input);
const out = {
  total: +tl.total.toFixed(3),
  frames: tl.frames,
  fps: tl.fps,
  segments: tl.segments.map((s) => ({ ...s, start: +s.start.toFixed(3), dur: +s.dur.toFixed(3), frames: [Math.round(s.start * tl.fps), Math.round((s.start + s.dur) * tl.fps) - 1] })),
  lines: tl.lines,
  words_per_second: tl.wps,
};
if (flags.includes("--motion")) out.motion = Object.fromEntries(input.recap.key_actions.map((k) => [k.id, planAction(input, k)]));
console.log(JSON.stringify(out, null, 2));
