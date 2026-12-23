// Every sound in the video, from the same timeline as the picture: one cue for each thing that visibly happens, the
// crowd rising with the play, music under it. Files are in public/sfx, made by tools/make_sounds.py (no samples used).
import { finishOf, planAction, replayOf } from "./plan.mjs";

/** brings a whole recap to about -15 LUFS with its peak near -1 dB */
const MASTER = 0.8;

/** @returns {{src: string, at: number, dur: number, vol: number, fadeIn?: number, fadeOut?: number}[]} */
export const cuesOf = (input, tl) => {
  const out = [];
  const cue = (src, at, vol, dur, o = {}) => { if (at + dur > 0) out.push({ src, at: Math.max(0, at), dur, vol: vol * MASTER, ...o }); };
  const total = tl.total;
  // the stadium is always there: low on the board, close on the grass
  tl.segments.forEach((s, i) => {
    const near = s.kind !== "hook" && s.kind !== "action" && s.kind !== "end";
    cue(i % 2 ? "crowd_b" : "crowd_a", s.start - 0.15, near ? 0.42 : 0.2, s.dur + 0.3, { fadeIn: 0.3, fadeOut: 0.3 });
  });
  cue("music", 0, 0.38, total, { fadeIn: 0.05, fadeOut: 1.2 });
  tl.segments.forEach((s, i) => {
    if (i && s.kind !== "finish") cue("swish", s.start - 0.22, 0.4, 0.6);
    if (s.kind === "hook") for (let k = 0; k < 11; k++) cue("puck", 0.25 + k * 0.07 + 0.26, 0.3 - k * 0.012, 0.3);
    if (!s.action) {
      if (s.kind === "potm") { cue("cheer", s.start + 0.3, 0.6, 3.6, { fadeOut: 0.8 }); cue("sparkle", s.start + 0.75, 0.5, 1.4); }
      if (s.kind === "end") cue("whistle_end", s.start + 0.1, 0.24, 1.9);
      return;
    }
    const ka = input.recap.key_actions.find((k) => k.id === s.action);
    const fin = finishOf(input, ka), plan = planAction(input, ka);
    if (s.kind === "action") {
      for (const b of plan.ball) if (b.kind !== "roll" && b.kind !== "carry" && b.t0 < s.dur - 0.15) cue(b.kind === "pass" ? "tap" : "puck", s.start + b.t0, 0.42, 0.3);
      if (fin) cue("drop", s.start + s.dur - 0.5, 0.55, 0.9);
      if (ka.minute <= 1 || (!i && ka)) cue("whistle", s.start, 0.3, 0.8);
    }
    if (s.kind === "finish" && fin) {
      if (fin.passer) cue("kick_soft", s.start + fin.tPass, 0.6, 0.4);
      cue("rise", s.start + Math.max(0, fin.tShot - 1.5), 0.42, 1.7, { fadeIn: 0.2, fadeOut: 0.25 });
      cue(fin.header ? "kick_soft" : "kick", s.start + fin.tShot, 0.76, 0.6);
      cue("whoosh", s.start + fin.tShot, 0.42, 0.7);
      const e = s.start + fin.tEnd;
      if (fin.outcome === "goal") { cue("net", e + 0.06, 0.75, 0.9); cue("roar", e + 0.02, 0.86, 4.6, { fadeOut: 1.6 }); cue("boom", e + 0.1, 0.42, 1.4); }
      else { cue("groan", e + 0.08, 0.85, 2.4, { fadeOut: 0.8 }); if (fin.outcome === "saved") cue("glove", e, 0.95, 0.4); if (fin.outcome === "woodwork") cue("post", e, 0.9, 1.2); if (fin.outcome === "blocked") cue("kick_soft", e, 0.8, 0.4); }
    }
    if (s.kind === "replay" && fin) {
      const r = replayOf(fin);
      cue("slow", s.start, 0.32, r.dur, { fadeIn: 0.1, fadeOut: 0.4 });
      cue("kick_slow", s.start + r.a[1][0] + 0.06, 0.52, 1.0);
      cue(fin.outcome === "goal" ? "net" : fin.outcome === "saved" ? "glove" : fin.outcome === "woodwork" ? "post" : "whoosh", s.start + r.b[2][0] - 0.05 + (fin.outcome === "goal" ? 0.12 : 0), 0.6, 0.9);
    }
    if (s.kind === "react") cue(ka.kind === "goal" ? "cheer" : ka.kind === "chance" ? "groan" : "clap", s.start, ka.kind === "goal" ? 0.62 : 0.45, s.dur + 0.3, { fadeIn: 0.25, fadeOut: 0.6 });
  });
  return out;
};
