// The match short. One composition per format (Recap 9:16, RecapWide 16:9), both driven by one RecapInput and one
// timeline (plan.mjs buildTimeline):
//   hook     2.4 s  the board under the lamp, chalk lines draw on, 22 pucks drop into the kick-off shape; score and headline
//   action   6-12 s one key action replayed on the board from actions.json: grey felt, colour wiped back in behind the
//                   ball, a glowing run line, pucks pushed apart, the camera following the ball; GOAL stamp and the
//                   scorer's name rising out of the grass; lower third with minute, kind, VAEP, xG
//   react    2.2 s  the players involved as cut-out puppets on the desk beside the board, acting the moment
//   potm     3.6 s  player of the match on the centre spot under a floodlight, stat chips, the outlier line
//   end      2.4 s  full time, credit, "positions reconstructed from event data"
// Every frame is a pure function of the frame number and the props.
import React from "react";
import { AbsoluteFill, Audio, staticFile, useCurrentFrame } from "remotion";
import { Captions, makeChunks } from "../inkbeat/core/captions";
import { useFonts } from "../inkbeat/core/frame";
import type { MoodPreset } from "../inkbeat/core/moods";
import { View } from "../inkbeat/core/View";
import type { Cam } from "../inkbeat/core/View";
import type { V3 } from "../inkbeat/types";
import { camAt, ease, handheld, mix, perform } from "../toon/act";
import type { Beat, Key, Reg } from "../toon/act";
import { Cutout, Redraw, useLiveSprites } from "../toon/Cutout";
import { Ball, Board, DESK, DeskWorld, NameRise, Puck, RunPaint, Shafts, Stamp, pw } from "./Board";
import { playerOf, puppetOf, shortName, teamOf } from "./cast";
import { useFmt } from "./format";
import type { Fmt } from "./format";
import { DESK as DESK_MOOD, FLOOD } from "./look";
import { EndCard, HookTitle, LowerThird, Reconstructed, Scorebug, Slug } from "./Overlays";
import { FPS, L, W, ballAt, boardAt, buildTimeline, estimateWords, onPitch, planAction, scoreAt, trailTo } from "./plan.mjs";
import type { Plan, Segment, Timeline } from "./plan.mjs";
import type { KeyAction, RecapInput } from "./types";

type Shot = { cam: Cam; mood: MoodPreset; focus: V3; blur: number; scene: React.ReactNode; overlay: React.ReactNode };
type Ctx = { input: RecapInput; tl: Timeline; plans: Record<string, Plan>; fmt: Fmt; T: number };

const RUN_COLOR = "#ffd75e";
const kitOf = (input: RecapInput, id: string) => {
  const p = playerOf(input, id);
  const t = teamOf(input, p);
  return { p, kit: p.pos === "GK" ? t.keeper : t.kit };
};
const sign = (v: number) => (v >= 0 ? "+" : "") + v.toFixed(2);
const KIND: Record<KeyAction["kind"], string> = { goal: "GOAL", chance: "BIG CHANCE", save: "SAVE", tackle: "TACKLE", interception: "INTERCEPTION", other: "KEY MOMENT" };
const bounce = (x: number) => {
  // a puck dropped a few centimetres: falls, then two small settles
  const t = Math.max(0, Math.min(1, x));
  if (t < 0.55) return 1 - Math.pow(t / 0.55, 2);
  if (t < 0.8) return 0.12 * Math.sin(((t - 0.55) / 0.25) * Math.PI);
  return 0.03 * Math.sin(((t - 0.8) / 0.2) * Math.PI);
};

// ------------------------------------------------------------------ cameras on the board
// vertical: behind the goal the attack runs away from, so the attack goes up the screen; wide: along the near touchline
const overview = (fmt: Fmt): Cam => (fmt.vertical ? { pos: [-14.2, 17.2, 0], look: [0.9, 0, 0], fov: 37, roll: 0 } : { pos: [0, 9.6, 10.4], look: [0, 0, 0.35], fov: 36, roll: 0 });
const follow = (fmt: Fmt, b: [number, number]): Cam => {
  const [X, , Z] = pw(b[0], b[1]);
  if (fmt.vertical) {
    // keep the far goal in the upper third: the look point never runs past 2.6 units short of the goal line
    const look: V3 = [Math.min(X + 0.8, 2.6), 0, Z * 0.5];
    return { pos: [look[0] - 9.0, 9.6, look[2] * 0.7], look, fov: 38, roll: 0 };
  }
  const look: V3 = [X * 0.85, 0, Z * 0.45];
  return { pos: [look[0], 5.6, look[2] + 7.4], look, fov: 31, roll: 0 };
};
const lerpCam = (a: Cam, b: Cam, k: number): Cam => ({
  pos: [mix(a.pos[0], b.pos[0], k), mix(a.pos[1], b.pos[1], k), mix(a.pos[2], b.pos[2], k)],
  look: [mix(a.look[0], b.look[0], k), mix(a.look[1], b.look[1], k), mix(a.look[2], b.look[2], k)],
  fov: mix(a.fov, b.fov, k),
  roll: mix(a.roll ?? 0, b.roll ?? 0, k),
});
const softBall = (plan: Plan, u: number): [number, number] => {
  const tt = Math.min(u, plan.dur - (plan.goalAt != null ? 1.6 : 0.9)); // hold the end state
  let x = 0, y = 0;
  const w = [0.1, 0.2, 0.4, 0.2, 0.1];
  [-0.6, -0.3, 0, 0.3, 0.6].forEach((d, i) => {
    const b = ballAt(plan, tt + d);
    x += b[0] * w[i];
    y += b[1] * w[i];
  });
  return [x, y];
};

// ------------------------------------------------------------------ pucks
const Pucks: React.FC<{ input: RecapInput; list: Array<{ id: string; p: [number, number]; on: boolean }>; drop?: (i: number) => number; glow?: (id: string) => number; dim?: number }> = ({ input, list, drop, glow, dim = 0 }) => (
  <>
    {list.map((q, i) => {
      const { p, kit } = kitOf(input, q.id);
      return <Puck key={q.id} p={pw(q.p[0], q.p[1])} shirt={kit.shirt} trim={kit.trim} n={p.number} drop={drop ? drop(i) : 0} glow={glow ? glow(q.id) : 0} dim={q.on ? 0 : dim} />;
    })}
  </>
);

// ------------------------------------------------------------------ hook
const shotHook = (c: Ctx, u: number): Shot => {
  const { input, fmt } = c;
  const sq = onPitch(input, 0);
  const list = [...sq.home.map((p) => ({ id: p.id, p: p.slot!, on: true })), ...sq.away.map((p) => ({ id: p.id, p: [L - p.slot![0], W - p.slot![1]] as [number, number], on: true }))];
  const cam = handheld(lerpCam(overview(fmt), { ...overview(fmt), pos: [overview(fmt).pos[0] * 0.92, overview(fmt).pos[1] * 0.92, overview(fmt).pos[2] * 0.92] }, ease(u / 2.4)), u + 3, 0.0015);
  const m = input.match;
  return {
    cam,
    mood: DESK_MOOD,
    focus: [0, 0, 0],
    blur: 0.8,
    scene: (
      <>
        <DeskWorld />
        <Board lines={u / 1.3} />
        <Pucks input={input} list={list} drop={(i) => bounce((u - 0.55 - i * 0.045) / 0.4)} />
      </>
    ),
    overlay: <HookTitle fmt={fmt} u={u} slug={(m.matchday ? `${m.competition}  //  matchday ${m.matchday}` : `${m.competition}  //  ${m.date}`).toUpperCase()} home={m.home} away={m.away} score={m.score} headline={input.copy.headline} />,
  };
};

// ------------------------------------------------------------------ one key action on the board
const shotAction = (c: Ctx, seg: Segment, u: number): Shot => {
  const { input, fmt } = c;
  const ka = input.recap.key_actions.find((k) => k.id === seg.action)!;
  const plan = c.plans[ka.id];
  const b = ballAt(plan, u);
  const list = boardAt(input, plan, u);
  const kin = ease(u / plan.lead);
  const cam = handheld(lerpCam(overview(fmt), follow(fmt, softBall(plan, u)), kin * 0.999), u + seg.start, 0.0018, plan.goalAt != null ? [[plan.goalAt, 0.01]] : [], u);
  const att = input.match[plan.att];
  const sc = plan.scorer ? kitOf(input, plan.scorer) : null;
  const g = plan.goalAt;
  const copy = input.copy.actions.find((a) => a.id === ka.id);
  const player = playerOf(input, ka.player);
  const color = kitOf(input, ka.player).kit.shirt;
  const glow = (id: string) => {
    const ks = plan.keys[id];
    if (!ks) return 0;
    return Math.max(...ks.map((k) => Math.max(0, 1 - Math.abs(u - k.t) / 0.5)));
  };
  const slug = [`${ka.minute}'`, KIND[ka.kind], `VAEP ${sign(ka.vaep)}`, ka.xg != null ? `xG ${ka.xg.toFixed(2)}` : ""].filter(Boolean).join("  ");
  const end = plan.shotEnd ?? [b[0], b[1]];
  return {
    cam,
    mood: DESK_MOOD,
    focus: pw(b[0], b[1]),
    blur: fmt.vertical ? 1.5 : 1.3,
    scene: (
      <>
        <DeskWorld />
        <Board grey />
        <RunPaint path={trailTo(plan, u)} color={RUN_COLOR} />
        <Pucks input={input} list={list} glow={glow} dim={0.6} />
        <Ball x={b[0]} y={b[1]} z={b[2]} />
        {g != null ? <Stamp text="GOAL" p={pw(L - 13, W / 2 + (end[1] < W / 2 ? 6 : -6), 0.75)} w={fmt.vertical ? 2.6 : 2.4} k={(u - g - 0.05) / 0.3} cam={cam.pos} /> : null}
        {g != null && sc ? <NameRise text={shortName(sc.p).toUpperCase()} p={pw(L - 27, W / 2, 0)} cam={cam.pos} k={(u - g - 0.35) / 0.8} color={sc.kit.shirt} w={fmt.vertical ? 3.4 : 3.8} /> : null}
      </>
    ),
    overlay: (
      <>
        <Slug fmt={fmt} text={copy?.caption ?? `${att.name}`} u={u - 0.2} />
        <LowerThird fmt={fmt} title={player.name} slug={slug} color={color} u={u} at={0.35} out={plan.dur - 0.35} />
        <Reconstructed fmt={fmt} />
      </>
    ),
  };
};

// ------------------------------------------------------------------ puppets react on the desk
type Role = { id: string; beats: Beat[]; prop?: string };
const reactRoles = (input: RecapInput, ka: KeyAction, plan: Plan): Role[] => {
  if (ka.kind === "goal")
    return [
      { id: ka.player, beats: [{ t: -1, pose: "hips", expr: "happy", yaw: 0.25 }, { t: 0.15, pose: "cheer", expr: "happy", hop: 0.22, wag: 12, dur: 0.6, stomp: 0.05 }, { t: 1.5, pose: "point", expr: "smug", yaw: 0.5, lean: -0.05, dur: 0.6 }] },
      ...(ka.assist ? [{ id: ka.assist, beats: [{ t: -1, pose: "idle", expr: "neutral", yaw: -0.3 }, { t: 0.55, pose: "point", expr: "happy", yaw: -0.5, dur: 0.6, head: -4 }, { t: 1.4, pose: "cheer", expr: "happy", hop: 0.12, dur: 0.6 }] as Beat[] }] : []),
    ];
  if (ka.kind === "save") {
    const shooter = [...ka.chain].reverse().map((id) => input.actions.find((r) => String(r.id) === String(id))).find((r) => r && r.side !== playerOf(input, ka.player).side);
    return [
      { id: ka.player, beats: [{ t: -1, pose: "spread", expr: "shocked", yaw: 0.2 }, { t: 0.4, pose: "hips", expr: "smug", yaw: 0.35, nod: true, dur: 0.6 }, { t: 1.4, pose: "point", expr: "smug", yaw: 0.5, wag: 8, dur: 0.6 }] },
      ...(shooter ? [{ id: shooter.player, beats: [{ t: -1, pose: "idle", expr: "shocked", yaw: -0.3 }, { t: 0.7, pose: "facepalm", expr: "weary", dur: 0.6, head: -6, pitch: 0.5 }] as Beat[] }] : []),
    ];
  }
  if (ka.kind === "chance")
    return [
      { id: ka.player, beats: [{ t: -1, pose: "idle", expr: "shocked", yaw: 0.2 }, { t: 0.3, pose: "facepalm", expr: "weary", dur: 0.6, head: -6, pitch: 0.5 }, { t: 1.6, pose: "spread", expr: "sad", dur: 0.6 }] },
      ...(ka.assist ? [{ id: ka.assist, beats: [{ t: -1, pose: "hips", expr: "angry", yaw: -0.3 }, { t: 0.75, pose: "spread", expr: "angry", talk: true, wag: 8, dur: 0.5 }] as Beat[] }] : []),
    ];
  void plan;
  return [{ id: ka.player, beats: [{ t: -1, pose: "idle", expr: "neutral", yaw: 0.2 }, { t: 0.3, pose: "hips", expr: "smug", nod: true, dur: 0.6 }] }];
};
const PUP_X = 7.1, PUP_H = 2.0;
const reactCam = (fmt: Fmt): Key[][] =>
  fmt.vertical
    ? [[{ t: 0, pos: [16.4, 0.7, 2.4], look: [PUP_X, 0.75, 0.1], fov: 30, roll: -3 }, { t: 2.2, pos: [15.2, 0.75, 1.9], look: [PUP_X, 0.78, 0.1], fov: 29, roll: -1 }]]
    : [[{ t: 0, pos: [14.6, 0.9, 4.4], look: [PUP_X, 0.85, -0.1], fov: 28, roll: 2 }, { t: 2.2, pos: [13.8, 0.95, 3.9], look: [PUP_X, 0.85, -0.1], fov: 27, roll: 0 }]];
const shotReact = (c: Ctx, seg: Segment, u: number, t: number, reg: Reg): Shot => {
  const { input, fmt } = c;
  const ka = input.recap.key_actions.find((k) => k.id === seg.action)!;
  const plan = c.plans[ka.id];
  const roles = reactRoles(input, ka, plan).slice(0, 2);
  const zs = roles.length === 1 ? [0] : [-0.95, 0.95];
  const cam = handheld(camAt(reactCam(fmt), u), t, 0.004);
  const acts = roles.map((r, i) => perform(reg, `${r.id}`, puppetOf(input, r.id, r.prop), r.beats, u, t + i, 3 + i));
  const main = playerOf(input, ka.player);
  const color = kitOf(input, ka.player).kit.shirt;
  const team = teamOf(input, main);
  const after = ka.score_after ? `  ${ka.score_after[0]}-${ka.score_after[1]}` : "";
  return {
    cam,
    mood: DESK_MOOD,
    focus: [PUP_X, 1.0, 0],
    blur: 2.2,
    scene: (
      <>
        <DeskWorld />
        <Board grey={false} />
        <Pucks input={input} list={boardAt(input, plan, plan.dur)} />
        <pointLight position={[10.5, 3.2, 2.6]} color="#ffc890" intensity={22} distance={9} decay={2} />
        <pointLight position={[5.2, 2.6, -2.4]} color="#8fa6ff" intensity={10} distance={7} decay={2} />
        {roles.map((r, i) => (
          <Cutout key={r.id} sprite={acts[i].sprite} p={[PUP_X + (i ? 0.25 : 0), DESK, zs[i]]} h={PUP_H} cam={cam.pos} lit squash={acts[i].squash} tilt={acts[i].tilt} hop={acts[i].hop} />
        ))}
      </>
    ),
    overlay: <LowerThird fmt={fmt} title={shortName(main)} slug={`${team.name.toUpperCase()}  ${KIND[ka.kind]}${after}`} color={color} u={u} at={0.25} out={seg.dur - 0.25} />,
  };
};

// ------------------------------------------------------------------ player of the match
const shotPotm = (c: Ctx, u: number, t: number, reg: Reg): Shot => {
  const { input, fmt } = c;
  const pm = input.recap.player_of_match;
  const p = playerOf(input, pm.player);
  const color = kitOf(input, pm.player).kit.shirt;
  const beats: Beat[] = [{ t: -1, pose: "hold", expr: "smug", yaw: 0.2 }, { t: 1.1, pose: "cheer", expr: "happy", hop: 0.18, dur: 0.6, wag: 10 }, { t: 2.6, pose: "hold", expr: "smug", yaw: 0.35, nod: true, dur: 0.6 }];
  const A = perform(reg, `potm-${p.id}`, puppetOf(input, p.id, "trophy"), beats, u, t, 9);
  const setups: Key[][] = fmt.vertical
    ? [[{ t: 0, pos: [10.4, 0.8, 1.8], look: [0, 0.75, 0], fov: 30, roll: -4 }, { t: 3.6, pos: [9.2, 0.85, 1.4], look: [0, 0.8, 0], fov: 29, roll: -1 }]]
    : [[{ t: 0, pos: [8.6, 0.9, 4.6], look: [0, 1.0, 0], fov: 29, roll: 3 }, { t: 3.6, pos: [7.8, 0.95, 4.0], look: [0, 1.0, 0], fov: 28, roll: 0 }]];
  const cam = handheld(camAt(setups, u), t, 0.004);
  const out = pm.outlier ? `${pm.outlier.pct}th percentile ${pm.outlier.metric} for ${pm.outlier.baseline}` : `VAEP ${sign(pm.vaep)}`;
  return {
    cam,
    mood: FLOOD,
    focus: [0, 1.2, 0],
    blur: 2.4,
    scene: (
      <>
        <DeskWorld lamp={0.35} />
        <Board />
        <pointLight position={[0.8, 4.5, 1.6]} color="#f4f6ff" intensity={30} distance={9} decay={2} />
        <pointLight position={[-1.5, 1.8, -1.8]} color="#8fb0ff" intensity={8} distance={6} decay={2} />
        <Shafts from={[0.2, 7.5, -0.4]} to={[0, 0, -0.2]} w={3.0} color="#e8eeff" op={0.035} />
        <Cutout sprite={A.sprite} p={[0, 0.0, 0]} h={2.4} cam={cam.pos} lit squash={A.squash} tilt={A.tilt} hop={A.hop} />
      </>
    ),
    overlay: (
      <>
        <Slug fmt={fmt} text="PLAYER OF THE MATCH" u={u} />
        <LowerThird fmt={fmt} title={p.name} slug={out.toUpperCase()} color={color} u={u} at={0.3} out={3.4} chips={pm.stats} />
      </>
    ),
  };
};

// ------------------------------------------------------------------ end card
const shotEnd = (c: Ctx, u: number): Shot => {
  const { input, fmt } = c;
  const cam = handheld({ ...overview(fmt), fov: overview(fmt).fov + 2 * ease(u / 2.4) }, u, 0.0012);
  return {
    cam,
    mood: DESK_MOOD,
    focus: [0, 0, 0],
    blur: 1.0,
    scene: (
      <>
        <DeskWorld lamp={1 - 0.4 * ease(u / 2.4)} />
        <Board grey />
      </>
    ),
    overlay: (
      <EndCard fmt={fmt} u={u} home={input.match.home} away={input.match.away} score={input.match.score} credit={input.credit ?? "Data: WhoScored / Opta. Positions reconstructed from event data."} />
    ),
  };
};

// ------------------------------------------------------------------ the composition
export const Recap: React.FC<{ input: RecapInput }> = ({ input }) => {
  const fonts = useFonts();
  const f = useCurrentFrame();
  const fmt = useFmt();
  const tl = React.useMemo(() => buildTimeline(input), [input]);
  const plans = React.useMemo(() => Object.fromEntries(input.recap.key_actions.map((k) => [k.id, planAction(input, k)])), [input]);
  const chunks = React.useMemo(() => makeChunks(input.voice?.words ?? estimateWords(tl), tl.total), [input, tl]);
  const T = f / FPS;
  let si = 0;
  while (si < tl.segments.length - 1 && T >= tl.segments[si + 1].start) si++;
  const seg = tl.segments[si];
  const u = T - seg.start;
  const t = 1.2 + T;
  const { sh, reg } = React.useMemo(() => {
    const reg: Reg = {};
    const c: Ctx = { input, tl, plans, fmt, T };
    const sh = seg.kind === "hook" ? shotHook(c, u) : seg.kind === "action" ? shotAction(c, seg, u) : seg.kind === "react" ? shotReact(c, seg, u, t, reg) : seg.kind === "potm" ? shotPotm(c, u, t, reg) : shotEnd(c, u);
    return { sh, reg };
  }, [f, fmt.w, fmt.h, input]);
  const live = useLiveSprites(reg);
  if (!fonts) return <AbsoluteFill style={{ background: "#000" }} />;
  const score = scoreAt(input, tl, T);
  const goalPulse = Math.max(0, ...tl.segments.filter((s) => s.kind === "action").map((s) => {
    const p = plans[s.action!];
    if (p.goalAt == null) return 0;
    const d = T - (s.start + p.goalAt);
    return d >= 0 && d < 0.5 ? Math.sin((d / 0.5) * Math.PI) : 0;
  }));
  const ka = seg.action ? input.recap.key_actions.find((k) => k.id === seg.action) : null;
  return (
    <AbsoluteFill style={{ background: "#000" }}>
      <View key={si} mood={sh.mood} cam={sh.cam} t={t} focus={sh.focus} blur={sh.blur} sky={false} width={fmt.w} height={fmt.h}>
        {sh.scene}
        <Redraw ver={live.ver} done={live.done} />
      </View>
      {sh.overlay}
      {seg.kind === "action" || seg.kind === "react" || seg.kind === "potm" ? <Scorebug fmt={fmt} home={input.match.home} away={input.match.away} score={score} minute={ka ? `${ka.minute}'` : "FT"} pulse={goalPulse} /> : null}
      <Captions chunks={chunks} t={T} width={1080 * fmt.k} height={fmt.h} y={fmt.capY} until={tl.total - 0.2} />
      {input.voice ? <Audio src={staticFile(input.voice.src)} /> : null}
      {input.music ? <Audio src={staticFile(input.music.src)} volume={input.music.volume ?? 0.18} /> : null}
    </AbsoluteFill>
  );
};
export const recapFrames = (input: RecapInput) => buildTimeline(input).frames;
