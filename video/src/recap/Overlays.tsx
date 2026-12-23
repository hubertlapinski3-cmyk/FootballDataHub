// Type and graphics over the picture, in Data Hub's own black and lime: round black plates, lime for the one thing that
// matters, Poppins for names and shouts, Inter for facts. Every element keeps to the frame's safe area (useFmt), and only
// one text block stands in the lower frame at a time, so nothing ever overlaps. Numbers come from the data.
import React from "react";
import { Img } from "remotion";
import type { Fmt } from "./format";
import type { Team } from "./types";

const cl = (x: number) => Math.max(0, Math.min(1, x));
export const ease = (x: number) => 1 - Math.pow(1 - cl(x), 3);
/** past the target, then settle */
const spring = (x: number) => (x <= 0 ? 0 : 1 - Math.exp(-6.5 * x) * Math.cos(x * 11));
const SANS = "Poppins, Arial, sans-serif";
const TEXT = '"Inter Hub", Arial, sans-serif';
export const LIME = "#b8f400";
const INK = "#0a0b09";
const PLATE = "rgba(10,11,9,.88)";
const WHITE = "#f4f6ef";
const SOFT = "#c5cabd";
const abs = (s: React.CSSProperties): React.CSSProperties => ({ position: "absolute", ...s });

const Swatch: React.FC<{ t: Team; s: number }> = ({ t, s }) => {
  const k = t.kit, b = k.second ?? k.trim;
  const bg = k.pattern === "stripes" ? `repeating-linear-gradient(90deg, ${k.shirt} 0 ${s / 5}px, ${b} ${s / 5}px ${(s * 2) / 5}px)` : k.pattern === "hoops" ? `repeating-linear-gradient(0deg, ${k.shirt} 0 ${s / 5}px, ${b} ${s / 5}px ${(s * 2) / 5}px)` : k.shirt;
  return <div style={{ width: s, height: s, borderRadius: s, background: bg, boxShadow: `inset 0 0 0 ${s * 0.08}px rgba(255,255,255,.85)` }} />;
};

export const Scorebug: React.FC<{ fmt: Fmt; home: Team; away: Team; score: [number, number]; minute?: string; pulse?: number }> = ({ fmt, home, away, score, minute, pulse = 0 }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.05);
  const pos: React.CSSProperties = fmt.vertical ? { top: fmt.safe.top, left: 0, right: 0, display: "flex", justifyContent: "center" } : { top: fmt.safe.top, left: fmt.safe.left };
  const name = (t: Team) => <div style={{ font: `800 ${38 * k}px ${SANS}`, color: WHITE, letterSpacing: "0.03em" }}>{t.short}</div>;
  return (
    <div style={abs(pos)}>
      <div style={{ display: "flex", alignItems: "center", gap: 16 * k, background: PLATE, height: 84 * k, padding: `0 ${10 * k}px 0 ${24 * k}px`, borderRadius: 42 * k, boxShadow: "0 8px 30px rgba(0,0,0,.4)" }}>
        <Swatch t={home} s={34 * k} />
        {name(home)}
        <div style={{ font: `800 ${46 * k}px ${SANS}`, color: pulse > 0.02 ? LIME : "#fff", minWidth: 104 * k, textAlign: "center", transform: `scale(${1 + 0.35 * pulse})` }}>
          {score[0]}
          <span style={{ color: SOFT, margin: `0 ${9 * k}px` }}>-</span>
          {score[1]}
        </div>
        {name(away)}
        <Swatch t={away} s={34 * k} />
        <div style={{ font: `700 ${32 * k}px ${TEXT}`, color: INK, background: LIME, height: 64 * k, minWidth: 84 * k, borderRadius: 32 * k, display: "flex", alignItems: "center", justifyContent: "center", padding: `0 ${14 * k}px`, boxSizing: "border-box", marginLeft: 6 * k }}>{minute}</div>
      </div>
    </div>
  );
};

/** where the one text block of the lower frame sits */
const lower = (fmt: Fmt): React.CSSProperties => (fmt.vertical ? { left: fmt.safe.left, right: fmt.safe.right, bottom: fmt.safe.bottom + 24 * fmt.k } : { left: fmt.safe.left, bottom: fmt.safe.bottom + 6 * fmt.k, width: fmt.w * 0.5 });

/** the story in one line: a small lime label, a sentence, an optional quiet line, optional figures */
export const Story: React.FC<{ fmt: Fmt; u: number; at?: number; out: number; label?: string; title: string; sub?: string; chips?: Array<[string, string]>; color?: string; photo?: string; credit?: string; /** under the score instead of at the foot, to leave the board free */ high?: boolean }> = ({ fmt, u, high, at = 0.12, out, label, title, sub, chips, color = LIME, photo, credit }) => {
  const a = u - at;
  if (a < 0 || u > out + 0.2) return null;
  const k = fmt.k * (fmt.vertical ? (high ? 0.82 : 1) : 1.1);
  const inn = ease(a / 0.32), gone = cl((u - out) / 0.2);
  const long = title.length > 34;
  return (
    <div style={abs({ ...(high && fmt.vertical ? { left: fmt.safe.left, right: fmt.safe.left, top: fmt.safe.top + 92 * fmt.k } : lower(fmt)), opacity: 1 - gone, transform: `translateX(${gone * -30 * k}px)` })}>
      {label ? (
        <div style={{ display: "inline-block", background: LIME, color: INK, font: `700 ${30 * k}px ${TEXT}`, borderRadius: 26 * k, padding: `${9 * k}px ${22 * k}px`, marginBottom: 14 * k, transform: `scale(${spring(a * 1.4)})`, transformOrigin: "0 50%" }}>{label}</div>
      ) : null}
      <div style={{ background: PLATE, borderRadius: 30 * k, padding: `${24 * k}px ${32 * k}px ${26 * k}px`, borderLeft: `${12 * k}px solid ${color}`, clipPath: `inset(0 ${(1 - inn) * 100}% 0 0 round ${30 * k}px)`, boxSizing: "border-box", width: "fit-content", maxWidth: "100%", ...(photo ? { display: "flex", alignItems: "center", gap: 28 * k } : {}) }}>
        {photo ? <div style={{ flex: "none" }}><Img src={photo} style={{ height: (chips?.length ? 230 : 150) * k, width: "auto", borderRadius: 18 * k, display: "block", flex: "none" }} />{credit ? <div style={{ marginTop: 6 * k, maxWidth: 190 * k, fontSize: 15 * k, lineHeight: 1.2, color: "rgba(255,255,255,0.7)", fontFamily: "Inter" }}>Photo: {credit}</div> : null}</div> : null}
        <div>
        <div style={{ font: `800 ${(long ? 46 : title.length > 21 ? 52 : 62) * k}px ${SANS}`, lineHeight: 1.1, color: "#fff", letterSpacing: "-0.01em", textWrap: "balance" }}>{title}</div>
        {sub ? <div style={{ font: `600 ${32 * k}px ${TEXT}`, lineHeight: 1.3, color: SOFT, marginTop: 10 * k }}>{sub}</div> : null}
        {chips && chips.length ? (
          <div style={{ display: "flex", gap: 30 * k, marginTop: 20 * k }}>
            {chips.map(([lab, val], i) => (
              <div key={lab} style={{ opacity: ease((a - 0.3 - i * 0.1) / 0.25) }}>
                <div style={{ font: `800 ${54 * k}px ${SANS}`, color: LIME, lineHeight: 1 }}>{val}</div>
                <div style={{ font: `600 ${26 * k}px ${TEXT}`, color: SOFT, marginTop: 6 * k }}>{lab}</div>
              </div>
            ))}
          </div>
        ) : null}
        </div>
      </div>
    </div>
  );
};

/** a name that rides on a player: small plate with a pointer */
export const NameTag: React.FC<{ fmt: Fmt; x: number; y: number; text: string; color: string; op: number }> = ({ fmt, x, y, text, color, op }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.15);
  const X = Math.max(fmt.safe.left + 110 * k, Math.min(fmt.w - fmt.safe.left - 110 * k, x));
  return (
    <div style={abs({ left: X, top: Math.max(fmt.safe.top + 150 * k, y), transform: "translate(-50%, -100%)", opacity: op, textAlign: "center" })}>
      <div style={{ background: PLATE, color: "#fff", font: `800 ${32 * k}px ${SANS}`, borderRadius: 24 * k, padding: `${7 * k}px ${20 * k}px`, borderBottom: `${5 * k}px solid ${color}`, whiteSpace: "nowrap" }}>{text}</div>
      <div style={{ width: 0, height: 0, margin: "0 auto", borderLeft: `${10 * k}px solid transparent`, borderRight: `${10 * k}px solid transparent`, borderTop: `${12 * k}px solid ${color}` }} />
    </div>
  );
};

/** the shout: letters slam in one after another, shake, and leave with the cut */
export const Shout: React.FC<{ fmt: Fmt; u: number; text: string; color: string; edge: string; sub?: string }> = ({ fmt, u, text, color, edge, sub }) => {
  if (u < 0) return null;
  const k = fmt.k * (fmt.vertical ? 1 : 1.15);
  const size = Math.min(300, 1330 / text.length) * k;
  return (
    <div style={abs({ left: 0, right: 0, top: fmt.vertical ? fmt.h * 0.565 : fmt.h * 0.5, textAlign: "center", transform: `rotate(-4deg) scale(${1 + u * 0.05})` })}>
      <div style={{ whiteSpace: "nowrap", lineHeight: 0.9 }}>
        {[...text].map((c, i) => {
          const a = u - i * 0.035, s = a <= 0 ? 0 : 1 + 1.5 * Math.exp(-a * 15) * Math.cos(a * 20);
          return (
            <span key={i} style={{ display: "inline-block", whiteSpace: "pre", font: `800 ${size}px ${SANS}`, color, letterSpacing: "-0.02em", transform: `scale(${Math.max(0, s)}) rotate(${(i % 2 ? 1 : -1) * 3 * Math.exp(-Math.max(0, a) * 5)}deg)`, WebkitTextStroke: `${size * 0.12}px ${edge}`, paintOrder: "stroke fill", textShadow: `0 ${size * 0.06}px 0 ${edge}, 0 ${size * 0.12}px ${size * 0.2}px rgba(0,0,0,.45)` }}>
              {c}
            </span>
          );
        })}
      </div>
      {sub ? <div style={{ display: "inline-block", marginTop: 26 * k, background: LIME, color: INK, font: `800 ${54 * k}px ${SANS}`, padding: `${8 * k}px ${34 * k}px`, borderRadius: 48 * k, transform: `scale(${spring((u - 0.22) * 1.3)})` }}>{sub}</div> : null}
    </div>
  );
};

/** REPLAY, with a blinking dot */
export const ReplayMark: React.FC<{ fmt: Fmt; u: number }> = ({ fmt, u }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.05);
  const pos: React.CSSProperties = fmt.vertical ? { top: fmt.safe.top + 104 * k, left: 0, right: 0, display: "flex", justifyContent: "center" } : { top: fmt.safe.top, right: fmt.safe.right };
  return (
    <div style={abs({ ...pos, opacity: ease(u / 0.2) })}>
      <div style={{ display: "flex", alignItems: "center", gap: 14 * k, background: PLATE, borderRadius: 32 * k, padding: `${11 * k}px ${26 * k}px`, font: `700 ${30 * k}px ${TEXT}`, color: WHITE }}>
        <div style={{ width: 18 * k, height: 18 * k, borderRadius: 18 * k, background: LIME, opacity: 0.35 + 0.65 * Math.abs(Math.sin(u * 4)) }} />
        Replay
      </div>
    </div>
  );
};

/** three slanted bars that sweep the frame; the cut happens under them. `x` -1..1, 0 = the cut */
export const Wipe: React.FC<{ fmt: Fmt; x: number; colors: [string, string] }> = ({ fmt, x, colors }) => {
  if (x <= -1 || x >= 1) return null;
  const e = (v: number) => (v < 0 ? -Math.pow(-v, 1.6) : Math.pow(v, 1.6));
  const w = fmt.w * 1.75;
  return (
    <div style={abs({ inset: 0, overflow: "hidden" })}>
      {[INK, LIME, colors[0]].map((c, i) => (
        <div key={i} style={abs({ top: -fmt.h * 0.1, height: fmt.h * 1.2, width: w * (1 - i * 0.1), left: fmt.w / 2 - (w * (1 - i * 0.1)) / 2 + e(cl((x + 1) / 2 - 0) * 2 - 1) * fmt.w * (1.75 + i * 0.12), background: c, transform: "skewX(-14deg)" })} />
      ))}
    </div>
  );
};

export const Reconstructed: React.FC<{ fmt: Fmt; /** above the board, beside the label, off the players */ high?: boolean }> = ({ fmt, high }) => (
  <div style={abs({ ...(high && fmt.vertical ? { right: fmt.safe.left, top: fmt.safe.top + 96 * fmt.k } : fmt.vertical ? { left: fmt.safe.left + 6, bottom: fmt.safe.bottom - 34 * fmt.k } : { right: fmt.safe.right, bottom: fmt.safe.bottom - 20 * fmt.k }), font: `600 ${(high && fmt.vertical ? 28 : 34) * fmt.k * (fmt.vertical ? 1 : 1.1)}px ${TEXT}`, color: "rgba(244,246,239,.92)", textShadow: "0 1px 6px rgba(0,0,0,.9)" })}>Movement reconstructed from match data</div>
);

export const HookTitle: React.FC<{ fmt: Fmt; u: number; out: number; slug: string; home: Team; away: Team; score: [number, number]; headline: string }> = ({ fmt, u, out, slug, home, away, score, headline }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.05);
  const a = ease((u - 0.1) / 0.35), g = cl((u - out) / 0.2);
  const team = (t: Team, d: number) => (
    <div style={{ width: 300 * k, transform: `translateX(${(1 - ease((u - 0.15) / 0.4)) * d * 120 * k}px)`, opacity: a, display: "flex", flexDirection: "column", alignItems: "center", gap: 14 * k }}>
      <Swatch t={t} s={92 * k} />
      <div style={{ font: `800 ${40 * k}px ${SANS}`, color: "#fff", lineHeight: 1.05, textAlign: "center" }}>{t.name}</div>
    </div>
  );
  return (
    <div style={abs({ top: fmt.vertical ? fmt.safe.top + 20 * k : fmt.safe.top, left: 0, right: 0, display: "flex", flexDirection: "column", alignItems: "center", opacity: 1 - g })}>
      <div style={{ background: PLATE, borderRadius: 46 * k, padding: `${30 * k}px ${26 * k}px ${34 * k}px`, width: 940 * k, boxSizing: "border-box", transform: `translateY(${(1 - a) * -40 * k}px)`, opacity: a }}>
        <div style={{ font: `600 ${30 * k}px ${TEXT}`, color: LIME, textAlign: "center", marginBottom: 20 * k }}>{slug}</div>
        <div style={{ display: "flex", justifyContent: "center", alignItems: "center" }}>
          {team(home, -1)}
          <div style={{ font: `800 ${168 * k}px ${SANS}`, color: "#fff", lineHeight: 1, transform: `scale(${spring((u - 0.35) * 1.2)})`, whiteSpace: "nowrap", letterSpacing: "-0.03em", width: 300 * k, textAlign: "center" }}>
            {score[0]}
            <span style={{ color: LIME, margin: `0 ${6 * k}px` }}>-</span>
            {score[1]}
          </div>
          {team(away, 1)}
        </div>
      </div>
      {fmt.vertical ? null : <div style={{ height: 8 }} />}
      <div style={abs({ top: fmt.vertical ? fmt.h * 0.6 : fmt.h * 0.76, width: fmt.vertical ? 900 * k : 1500 * k, textAlign: "center", font: `800 ${84 * k}px ${SANS}`, lineHeight: 1.04, color: "#fff", letterSpacing: "-0.02em", textWrap: "balance", opacity: ease((u - 0.7) / 0.3), transform: `translateY(${(1 - ease((u - 0.7) / 0.4)) * 50 * k}px)`, WebkitTextStroke: `${16 * k}px ${INK}`, paintOrder: "stroke fill" })}>{headline}</div>
    </div>
  );
};

export const EndCard: React.FC<{ fmt: Fmt; u: number; home: Team; away: Team; score: [number, number]; scorers: [string[], string[]]; credit: string }> = ({ fmt, u, home, away, score, scorers, credit }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.15);
  const a = ease(u / 0.4);
  const col = (t: Team, s: string[]) => (
    <div style={{ width: 400 * k, display: "flex", flexDirection: "column", alignItems: "center" }}>
      <Swatch t={t} s={96 * k} />
      <div style={{ font: `800 ${44 * k}px ${SANS}`, color: "#fff", marginTop: 14 * k, textAlign: "center", lineHeight: 1.05 }}>{t.name}</div>
      <div style={{ font: `600 ${31 * k}px ${TEXT}`, color: SOFT, marginTop: 16 * k, textAlign: "center", lineHeight: 1.45, whiteSpace: "pre-line" }}>{s.join("\n")}</div>
    </div>
  );
  return (
    <div style={abs({ inset: 0, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", opacity: a, paddingBottom: fmt.vertical ? 160 * k : 0 })}>
      <div style={{ background: LIME, color: INK, font: `700 ${34 * k}px ${TEXT}`, borderRadius: 30 * k, padding: `${10 * k}px ${28 * k}px` }}>Full time</div>
      <div style={{ font: `800 ${270 * k}px ${SANS}`, color: "#fff", lineHeight: 1.12, letterSpacing: "-0.04em", transform: `scale(${spring(u * 1.3)})` }}>
        {score[0]}
        <span style={{ color: LIME, margin: `0 ${10 * k}px` }}>-</span>
        {score[1]}
      </div>
      <div style={{ display: "flex", gap: 40 * k, marginTop: 18 * k }}>
        {col(home, scorers[0])}
        {col(away, scorers[1])}
      </div>
      <div style={abs({ bottom: fmt.vertical ? fmt.safe.bottom : fmt.safe.bottom, font: `600 ${26 * k}px ${TEXT}`, color: "rgba(244,246,239,.92)", background: PLATE, borderRadius: 22 * k, padding: `${14 * k}px ${26 * k}px`, boxSizing: "border-box", textAlign: "center", width: fmt.vertical ? 780 * k : 1200 * k, lineHeight: 1.4, textWrap: "balance" })}>{credit}</div>
    </div>
  );
};
