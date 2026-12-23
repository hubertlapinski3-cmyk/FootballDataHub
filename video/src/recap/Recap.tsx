// The match recap. One composition per format (Recap 9:16, RecapWide 16:9), both driven by one RecapInput and one
// timeline (plan.mjs buildTimeline):
//   hook     the tactics board under a lamp: chalk lines draw on, 22 pucks drop into the kick-off shape; score, headline
//   action   the build-up of one key action on the board, then the camera falls to the grass
//   finish   the last pass and the shot in 3D (src/stage): real foot, real spot, real placement, reconstructed runs
//   replay   slow motion from the striker's boots, then from behind the net (or beside the keeper)
//   react    what it meant: a celebration in front of the fans, or a man alone with a miss
//   potm     player of the match with the trophy          end   full time, scorers, credit
// Every frame is a pure function of the frame number and the props.
import React from "react";
import { AbsoluteFill, Audio, Sequence, staticFile, useCurrentFrame } from "remotion";
import { Captions, makeChunks } from "../inkbeat/core/captions";
import { useFonts } from "../inkbeat/core/frame";
import { Stage } from "../stage/Stage";
import type { Info } from "../stage/Stage";
import { playerOf, shortName } from "./cast";
import { cuesOf } from "./cues.mjs";
import { useFmt } from "./format";
import { EndCard, HookTitle, LIME, NameTag, Reconstructed, ReplayMark, Scorebug, Shout, Story, Wipe } from "./Overlays";
import { FPS, buildTimeline, estimateWords, finishOf, goalTime, scoreAt } from "./plan.mjs";
import type { KeyAction, RecapInput } from "./types";

const KIND: Record<KeyAction["kind"], string> = { goal: "Goal", chance: "Big chance", save: "Save", tackle: "Tackle", interception: "Interception", other: "Key moment" };
const lum = (h: string) => {
  const n = parseInt(h.slice(1), 16);
  return (0.2126 * (n >> 16) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255;
};
const odds = (xg: number) => {
  const n = Math.round(1 / Math.max(0.01, xg));
  return n <= 1 ? "A chance that is nearly always scored" : `A chance like this goes in about 1 time in ${n}`;
};

export const Recap: React.FC<{ input: RecapInput }> = ({ input }) => {
  const fonts = useFonts();
  const f = useCurrentFrame();
  const fmt = useFmt();
  const [info, setInfo] = React.useState<Info | null>(null);
  const tl = React.useMemo(() => buildTimeline(input), [input]);
  const cues = React.useMemo(() => cuesOf(input, tl), [input, tl]);
  const chunks = React.useMemo(() => (input.voice ? makeChunks(input.voice.words ?? estimateWords(tl), tl.total) : []), [input, tl]);
  const T = f / FPS;
  let si = 0;
  while (si < tl.segments.length - 1 && T >= tl.segments[si + 1].start - 1e-6) si++;
  const seg = tl.segments[si], u = T - seg.start;
  const m = input.match;
  const ka = seg.action ? input.recap.key_actions.find((k) => k.id === seg.action)! : null;
  const fin = React.useMemo(() => (ka ? finishOf(input, ka) : null), [ka, input]);
  const copy = ka ? input.copy.actions.find((a) => a.id === ka.id) : null;
  const who = ka ? playerOf(input, ka.player) : null;
  const team = ka ? m[ka.side] : m.home;
  const color = team.kit.shirt;
  const pulse = Math.max(0, ...input.recap.key_actions.filter((k) => k.score_after).map((k) => {
    const d = T - goalTime(tl, input, k);
    return d >= 0 && d < 0.6 ? Math.sin((d / 0.6) * Math.PI) : 0;
  }));
  // wipes sit on every cut except the fall from the board to the grass
  let wx = 2, wc: [string, string] = [LIME, "#fff"];
  tl.segments.forEach((s, i) => {
    if (i === 0 || s.kind === "finish") return;
    const x = (T - s.start) / 0.24;
    if (Math.abs(x) < 1) {
      wx = x;
      const k = input.recap.key_actions.find((q) => q.id === (s.action ?? tl.segments[i - 1].action));
      if (k) wc = [m[k.side].kit.shirt, "#fff"];
    }
  });
  if (!fonts) return <AbsoluteFill style={{ background: "#000" }} />;
  const tag = info && info.frame === f ? info.tag : null;
  const shotText = fin?.own ? "Into his own net" : fin?.penalty ? `Penalty, ${fin.foot} foot` : fin ? `${fin.header ? "Header" : fin.foot === "left" ? "Left foot" : "Right foot"}, ${Math.round(Math.hypot(105 - fin.S[0], 34 - fin.S[1]))} metres out` : "";
  const missed = fin?.outcome === "saved" ? "SAVED!" : fin?.outcome === "blocked" ? "BLOCKED!" : fin?.outcome === "woodwork" ? "OFF THE POST!" : fin && fin.T[2] > 2.5 ? "OVER!" : "WIDE!";
  const scorers = (["home", "away"] as const).map((s) => {
    const by = new Map<string, number[]>();
    for (const k of input.recap.key_actions) if (k.kind === "goal" && k.side === s) by.set(k.player, [...(by.get(k.player) ?? []), k.minute]);
    return [...by].map(([id, ms]) => `${shortName(playerOf(input, id))}${playerOf(input, id).side === s ? "" : " (own goal)"} ${ms.map((x) => `${x}'`).join(", ")}`);
  }) as [string[], string[]];
  const pm = input.recap.player_of_match, pp = playerOf(input, pm.player);
  return (
    <AbsoluteFill style={{ background: "#000" }}>
      <Stage input={input} T={T} frame={f} onInfo={setInfo} />
      {tag ? <NameTag fmt={fmt} x={tag.x} y={tag.y} text={tag.text} color={tag.color} op={tag.op} /> : null}
      {seg.kind === "hook" ? <HookTitle fmt={fmt} u={u} out={seg.dur - 0.25} slug={m.matchday ? `${m.competition}, matchday ${m.matchday}` : `${m.competition}, ${new Date(m.date + "T12:00:00Z").toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" })}`} home={m.home} away={m.away} score={m.score} headline={input.copy.headline} /> : null}
      {seg.kind === "action" && ka ? <Story high fmt={fmt} u={u} out={seg.dur - 0.45} label={`${ka.own_goal ? "Own goal" : KIND[ka.kind]}, ${ka.minute}'`} title={copy?.caption ?? team.name} color={color} /> : null}
      {seg.kind === "finish" && ka && fin ? (
        <Shout fmt={fmt} u={u - fin.tEnd - 0.08} text={fin.own ? "OWN GOAL!" : fin.outcome === "goal" ? "GOAL!" : missed} color={fin.outcome === "goal" ? (lum(color) > 0.08 ? color : "#ffffff") : "#ffffff"} edge={fin.outcome === "goal" && lum(color) < 0.55 && lum(color) > 0.08 ? "#ffffff" : "#0a0b09"} sub={fin.outcome === "goal" && who ? `${shortName(who)} ${ka.score_after ? ka.score_after.join("-") : ""}` : undefined} />
      ) : null}
      {seg.kind === "replay" && ka && fin ? (
        <>
          <ReplayMark fmt={fmt} u={u} />
          <Story fmt={fmt} u={u} at={0.2} out={seg.dur - 0.25} title={shotText} sub={ka.xg != null && !fin.own ? odds(ka.xg) : undefined} color={m[fin.att].kit.shirt} />
        </>
      ) : null}
      {seg.kind === "react" && ka && who ? <Story photo={who.portrait} credit={who.portraitCredit} fmt={fmt} u={u} at={0.25} out={seg.dur - 0.25} title={shortName(who)} sub={ka.score_after ? `${ka.own_goal ? "Own goal" : team.name}, ${ka.minute}'. It is ${ka.score_after.join("-")}.` : `${team.name}, ${KIND[ka.kind].toLowerCase()} in minute ${ka.minute}`} color={color} /> : null}
      {seg.kind === "potm" ? <Story photo={pp.portrait} credit={pp.portraitCredit} fmt={fmt} u={u} at={0.3} out={seg.dur - 0.25} label="Player of the match" title={pp.name} sub={pm.outlier ? `Better than ${pm.outlier.pct}% of ${pm.outlier.baseline} for ${pm.outlier.metric}` : m[pp.side].name} chips={pm.stats} color={m[pp.side].kit.shirt} /> : null}
      {seg.kind === "end" ? <EndCard fmt={fmt} u={u} home={m.home} away={m.away} score={m.score} scorers={scorers} credit={input.credit ?? "Data: WhoScored / Opta. Movement reconstructed from match data."} /> : null}
      {ka ? <Scorebug fmt={fmt} home={m.home} away={m.away} score={scoreAt(input, tl, T)} minute={`${ka.minute}'`} pulse={pulse} /> : null}
      {seg.kind === "action" || (seg.kind === "finish" && fin && u < fin.tEnd) ? <Reconstructed fmt={fmt} high={seg.kind === "action"} /> : null}
      <Wipe fmt={fmt} x={wx} colors={wc} />
      {input.voice ? <Captions chunks={chunks} t={T} width={1080 * fmt.k} height={fmt.h} y={fmt.capY} until={tl.total - 0.2} /> : null}
      {cues.map((c, i) => (
        <Sequence key={i} from={Math.max(0, Math.round(c.at * FPS))} durationInFrames={Math.max(1, Math.round(c.dur * FPS))} layout="none">
          <Audio src={staticFile(`sfx/${c.src}.mp3`)} volume={(q) => c.vol * Math.min(1, (q + 1) / Math.max(1, (c.fadeIn ?? 0) * FPS)) * Math.min(1, (c.dur * FPS - q) / Math.max(1, (c.fadeOut ?? 0.05) * FPS)) * (input.voice ? 0.6 : 1)} />
        </Sequence>
      ))}
      {input.voice ? <Audio src={staticFile(input.voice.src)} /> : null}
      {input.music ? <Audio src={staticFile(input.music.src)} volume={input.music.volume ?? 0.18} /> : null}
    </AbsoluteFill>
  );
};
export const recapFrames = (input: RecapInput) => buildTimeline(input).frames;
