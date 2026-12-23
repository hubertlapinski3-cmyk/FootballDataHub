// A move drawn in Data Hub's action creator: on the tactics board, then the whole of it in 3D, the finish, a replay and
// what it meant. Same stage, sounds and lettering as the recap; the input is a RecapInput with `created`.
import React from "react";
import { AbsoluteFill, Audio, Sequence, staticFile, useCurrentFrame } from "remotion";
import { useFonts } from "../inkbeat/core/frame";
import { playerOf, shortName } from "../recap/cast";
import { useFmt } from "../recap/format";
import { LIME, NameTag, ReplayMark, Shout, Story, Wipe } from "../recap/Overlays";
import { FPS, replayOf } from "../recap/plan.mjs";
import type { RecapInput } from "../recap/types";
import { Stage } from "../stage/Stage";
import type { Info } from "../stage/Stage";
import { createdTimeline } from "./play";
import type { CreatedLine } from "./play";
import { CreatedShow } from "./show";

type Cue = { src: string; at: number; dur: number; vol: number; fadeIn?: number; fadeOut?: number };
const cuesFor = (input: RecapInput, tl: CreatedLine): Cue[] => {
  const out: Cue[] = [], c = input.created!, fin = tl.shot;
  const cue = (src: string, at: number, vol: number, dur: number, o: Partial<Cue> = {}) => { out.push({ src, at: Math.max(0, at), dur, vol: vol * 0.8, ...o }); };
  cue("music", 0, 0.34, tl.total, { fadeIn: 0.05, fadeOut: 1 });
  tl.segments.forEach((s, i) => {
    cue(i % 2 ? "crowd_b" : "crowd_a", s.start - 0.15, s.kind === "action" ? 0.2 : 0.42, s.dur + 0.3, { fadeIn: 0.3, fadeOut: 0.3 });
    if (i && s.kind !== "finish") cue("swish", s.start - 0.22, 0.4, 0.6);
    if (s.kind === "action") for (const q of c.touches) if (q.kind !== "dribble" && q.t0 < s.dur) cue("tap", s.start + q.t0, 0.42, 0.3);
    if (s.kind === "build" || s.kind === "finish") {
      const from = s.kind === "build" ? 0 : tl.cut;
      for (const q of c.touches) if (q.kind === "pass" && q.t0 >= from && q.t0 < from + s.dur) cue("kick_soft", s.start + q.t0 - from, 0.6, 0.4);
    }
    if (s.kind === "finish" && fin) {
      const k = s.start + fin.tShot - tl.cut, e = s.start + fin.tEnd - tl.cut;
      cue("rise", k - 1.5, 0.42, 1.7, { fadeIn: 0.2, fadeOut: 0.25 });
      cue(fin.header ? "kick_soft" : "kick", k, 0.76, 0.6);
      cue("whoosh", k, 0.42, 0.7);
      if (fin.outcome === "goal") { cue("net", e + 0.06, 0.75, 0.9); cue("roar", e + 0.02, 0.86, 4.6, { fadeOut: 1.6 }); cue("boom", e + 0.1, 0.42, 1.4); }
      else { cue("groan", e + 0.08, 0.85, 2.4, { fadeOut: 0.8 }); if (fin.outcome === "saved") cue("glove", e, 0.95, 0.4); if (fin.outcome === "woodwork") cue("post", e, 0.9, 1.2); if (fin.outcome === "blocked") cue("kick_soft", e, 0.8, 0.4); }
    }
    if (s.kind === "replay" && fin) {
      const r = replayOf(fin);
      cue("slow", s.start, 0.32, r.dur, { fadeIn: 0.1, fadeOut: 0.4 });
      cue("kick_slow", s.start + r.a[1][0] + 0.06, 0.52, 1);
    }
    if (s.kind === "react") cue(fin?.outcome === "goal" ? "cheer" : "clap", s.start, 0.55, s.dur, { fadeIn: 0.25, fadeOut: 0.6 });
  });
  return out.filter((q) => q.at < tl.total);
};

const lum = (h: string) => {
  const n = parseInt(h.slice(1), 16);
  return (0.2126 * (n >> 16) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255;
};
export const Created: React.FC<{ input: RecapInput }> = ({ input }) => {
  const fonts = useFonts(), f = useCurrentFrame(), fmt = useFmt();
  const [info, setInfo] = React.useState<Info | null>(null);
  const tl = React.useMemo(() => createdTimeline(input), [input]);
  const cues = React.useMemo(() => cuesFor(input, tl), [input, tl]);
  if (!fonts) return <AbsoluteFill style={{ background: "#000" }} />;
  const T = f / FPS, c = input.created!, ka = input.recap.key_actions[0], fin = tl.shot;
  let i = 0;
  while (i < tl.segments.length - 1 && T >= tl.segments[i + 1].start - 1e-6) i++;
  const seg = tl.segments[i], u = T - seg.start, color = input.match[c.att].kit.shirt;
  let wx = 2;
  tl.segments.forEach((s, j) => {
    const x = (T - s.start) / 0.24;
    if (j && s.kind !== "finish" && Math.abs(x) < 1) wx = x;
  });
  const tag = info && info.frame === f ? info.tag : null;
  // the user's own words, while the step they belong to is played
  const now = seg.kind === "build" ? u : seg.kind === "finish" ? u + tl.cut : -1;
  const said = c.notes.map((n) => ({ ...n, end: Math.max(n.t1, n.t0 + 1.6) })).filter((n) => now >= n.t0 && now < n.end + 0.2).sort((a, b) => b.t0 - a.t0)[0];
  const who = playerOf(input, ka.player);
  const missed = fin?.outcome === "saved" ? "SAVED!" : fin?.outcome === "blocked" ? "BLOCKED!" : fin?.outcome === "woodwork" ? "OFF THE POST!" : fin && fin.T[2] > 2.5 ? "OVER!" : "WIDE!";
  const goal = fin?.outcome === "goal";
  return (
    <AbsoluteFill style={{ background: "#000" }}>
      <Stage input={input} T={T} frame={f} onInfo={setInfo} make={(q, w, h, x) => new CreatedShow(q, w, h, x)} />
      {tag ? <NameTag fmt={fmt} x={tag.x} y={tag.y} text={tag.text} color={tag.color} op={tag.op} /> : null}
      {seg.kind === "action" ? <Story fmt={fmt} u={u} out={seg.dur - 0.45} title={c.name} color={color} /> : null}
      {said && !(fin && now > fin.tEnd) ? <Story fmt={fmt} u={now - said.t0} at={0} out={Math.min(said.end - said.t0, fin ? fin.tEnd - said.t0 : 99)} title={said.text} color={color} /> : null}
      {seg.kind === "finish" && fin ? <Shout fmt={fmt} u={now - fin.tEnd - 0.08} text={goal ? "GOAL!" : missed} color={goal && lum(color) > 0.08 ? color : "#ffffff"} edge={goal && lum(color) < 0.55 && lum(color) > 0.08 ? "#ffffff" : "#0a0b09"} sub={goal ? shortName(playerOf(input, fin.shooter)) : undefined} /> : null}
      {seg.kind === "replay" ? <ReplayMark fmt={fmt} u={u} /> : null}
      {seg.kind === "react" ? <Story fmt={fmt} u={u} at={0.25} out={seg.dur - 0.25} title={shortName(who)} sub={c.name} color={input.match[who.side].kit.shirt} /> : null}
      <Wipe fmt={fmt} x={wx} colors={[color || LIME, "#fff"]} />
      {cues.map((q, k) => (
        <Sequence key={k} from={Math.round(q.at * FPS)} durationInFrames={Math.max(1, Math.round(q.dur * FPS))} layout="none">
          <Audio src={staticFile(`sfx/${q.src}.mp3`)} volume={(x) => q.vol * Math.min(1, (x + 1) / Math.max(1, (q.fadeIn ?? 0) * FPS)) * Math.max(0, Math.min(1, (q.dur * FPS - x) / Math.max(1, (q.fadeOut ?? 0.05) * FPS)))} />
        </Sequence>
      ))}
    </AbsoluteFill>
  );
};
export const createdFrames = (input: RecapInput) => createdTimeline(input).frames;
