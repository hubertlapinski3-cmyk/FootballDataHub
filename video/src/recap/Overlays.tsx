// 2D type over the picture. Documentary grammar from the dark-toons look (a rule that draws on, a tracked title, a
// typewritten slug), set in the sports register: Poppins ExtraBold names, Courier stats, team colours on the rules.
// Every element takes the frame's safe area from useFmt(); numbers come from the data, never typed in by hand.
import React from "react";
import type { Fmt } from "./format";
import type { Team } from "./types";

const cl = (x: number) => Math.max(0, Math.min(1, x));
const ease = (x: number) => {
  const t = cl(x);
  return t * t * (3 - 2 * t);
};
const SANS = "Poppins, Arial, sans-serif";
const TYPE = '"Courier New", Courier, monospace';
const SHADOW = "0 3px 14px rgba(0,0,0,.85)";

/** lower third: a rule in the team colour draws on, the name in tracked capitals, then a typed stat slug */
export const LowerThird: React.FC<{ fmt: Fmt; title: string; slug: string; color: string; u: number; at: number; out: number; chips?: Array<[string, string]> }> = ({ fmt, title, slug, color, u, at, out, chips }) => {
  const a = u - at;
  if (a < 0 || u > out + 0.3) return null;
  const k = fmt.k;
  const fade = 1 - ease((u - out) / 0.3);
  const typed = slug.slice(0, Math.floor(cl((a - 0.45) / 0.8) * slug.length));
  const cursor = a > 0.45 && Math.floor(a * 3) % 2 === 0 && typed.length < slug.length;
  const bottom = fmt.vertical ? fmt.safe.bottom + 30 * k : 200 * (fmt.h / 1080);
  return (
    <div style={{ position: "absolute", left: fmt.safe.left + 6 * k, bottom, right: fmt.safe.right, opacity: fade, textShadow: SHADOW }}>
      <div style={{ height: 6 * k, width: 560 * k * ease(a / 0.45), background: color, marginBottom: 14 * k, boxShadow: "0 2px 10px rgba(0,0,0,.6)" }} />
      <div style={{ font: `800 ${66 * k}px ${SANS}`, letterSpacing: "0.06em", color: "#f6f1e6", textTransform: "uppercase", lineHeight: 1.05, opacity: ease((a - 0.15) / 0.4), transform: `translateY(${(1 - ease((a - 0.15) / 0.4)) * 14 * k}px)` }}>{title}</div>
      <div style={{ font: `700 ${34 * k}px ${TYPE}`, letterSpacing: "0.08em", color: "#f2c94c", marginTop: 10 * k, minHeight: 38 * k, whiteSpace: "pre" }}>
        {typed}
        {cursor ? "\u2588" : ""}
      </div>
      {chips ? (
        <div style={{ display: "flex", gap: 14 * k, marginTop: 16 * k }}>
          {chips.map(([lab, val], i) => {
            const c = ease((a - 0.9 - i * 0.18) / 0.3);
            return (
              <div key={lab} style={{ opacity: c, transform: `translateY(${(1 - c) * 18 * k}px)`, background: "rgba(10,10,14,.78)", border: `${3 * k}px solid ${color}`, padding: `${8 * k}px ${18 * k}px`, textAlign: "center" }}>
                <div style={{ font: `800 ${46 * k}px ${SANS}`, color: "#fff", lineHeight: 1 }}>{val}</div>
                <div style={{ font: `700 ${20 * k}px ${TYPE}`, color: "#cfc8b8", letterSpacing: "0.12em", marginTop: 4 * k }}>{lab.toUpperCase()}</div>
              </div>
            );
          })}
        </div>
      ) : null}
    </div>
  );
};

/** the score bug: two team blocks in kit colours, the score, the minute */
export const Scorebug: React.FC<{ fmt: Fmt; home: Team; away: Team; score: [number, number]; minute?: string; pulse?: number }> = ({ fmt, home, away, score, minute, pulse = 0 }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 0.9);
  const block = (t: Team, right: boolean) => (
    <div style={{ display: "flex", alignItems: "center", flexDirection: right ? "row-reverse" : "row", gap: 10 * k }}>
      <div style={{ width: 14 * k, height: 44 * k, background: t.kit.shirt, border: `${3 * k}px solid ${t.kit.trim}` }} />
      <div style={{ font: `800 ${36 * k}px ${SANS}`, color: "#f6f1e6", letterSpacing: "0.06em" }}>{t.short}</div>
    </div>
  );
  const pos: React.CSSProperties = fmt.vertical ? { top: fmt.safe.top, left: 0, right: 0, display: "flex", justifyContent: "center" } : { top: fmt.safe.top, left: fmt.safe.left };
  return (
    <div style={{ position: "absolute", ...pos }}>
      <div style={{ display: "flex", alignItems: "center", gap: 18 * k, background: "rgba(8,8,12,.82)", padding: `${10 * k}px ${22 * k}px`, borderBottom: `${4 * k}px solid #f2c94c`, boxShadow: "0 6px 24px rgba(0,0,0,.5)" }}>
        {block(home, false)}
        <div style={{ font: `800 ${44 * k}px ${SANS}`, color: "#fff", minWidth: 96 * k, textAlign: "center", transform: `scale(${1 + 0.25 * pulse})` }}>
          {score[0]}
          <span style={{ opacity: 0.5, margin: `0 ${6 * k}px` }}>-</span>
          {score[1]}
        </div>
        {block(away, true)}
        {minute ? <div style={{ font: `700 ${28 * k}px ${TYPE}`, color: "#f2c94c", marginLeft: 8 * k }}>{minute}</div> : null}
      </div>
    </div>
  );
};

/** a small slug under the score bug (vertical) or in the top right (wide): the title of this beat, typed on */
export const Slug: React.FC<{ fmt: Fmt; text: string; u: number }> = ({ fmt, text, u }) => {
  const k = fmt.k;
  const typed = text.slice(0, Math.floor(cl(u / 0.6) * text.length));
  const pos: React.CSSProperties = fmt.vertical ? { top: fmt.safe.top + 96 * k, left: fmt.safe.left, right: fmt.safe.left, textAlign: "center" } : { top: fmt.safe.top + 12 * k, right: fmt.safe.right };
  return <div style={{ position: "absolute", ...pos, font: `700 ${28 * k}px ${TYPE}`, letterSpacing: "0.12em", color: "rgba(246,241,230,.82)", textShadow: SHADOW, textTransform: "uppercase" }}>{typed}</div>;
};

/** the small honesty line on every board shot */
export const Reconstructed: React.FC<{ fmt: Fmt }> = ({ fmt }) => (
  <div style={{ position: "absolute", right: fmt.safe.right + 4, bottom: fmt.vertical ? fmt.safe.bottom - 34 * fmt.k : fmt.safe.bottom, font: `700 ${18 * fmt.k}px ${TYPE}`, color: "rgba(246,241,230,.5)", letterSpacing: "0.08em" }}>
    POSITIONS RECONSTRUCTED FROM EVENT DATA
  </div>
);

/** the hook: competition slug, the final score large, the headline */
export const HookTitle: React.FC<{ fmt: Fmt; u: number; slug: string; home: Team; away: Team; score: [number, number]; headline: string }> = ({ fmt, u, slug, home, away, score, headline }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.15);
  const a = ease((u - 0.15) / 0.4), b = ease((u - 0.45) / 0.4);
  const top = fmt.vertical ? fmt.safe.top + 40 * k : fmt.safe.top + 40 * k;
  const team = (t: Team) => (
    <div style={{ display: "flex", alignItems: "center", gap: 12 * k }}>
      <div style={{ width: 18 * k, height: 58 * k, background: t.kit.shirt, border: `${4 * k}px solid ${t.kit.trim}` }} />
      <div style={{ font: `800 ${54 * k}px ${SANS}`, color: "#f6f1e6" }}>{t.short}</div>
    </div>
  );
  return (
    <div style={{ position: "absolute", top, left: fmt.safe.left, right: fmt.vertical ? fmt.safe.left : fmt.safe.right, textAlign: "center", textShadow: SHADOW }}>
      <div style={{ font: `700 ${28 * k}px ${TYPE}`, letterSpacing: "0.16em", color: "#f2c94c", opacity: a }}>{slug}</div>
      <div style={{ display: "flex", justifyContent: "center", alignItems: "center", gap: 28 * k, marginTop: 14 * k, opacity: a, transform: `scale(${0.9 + 0.1 * a})` }}>
        {team(home)}
        <div style={{ font: `800 ${120 * k}px ${SANS}`, color: "#fff", lineHeight: 1 }}>
          {score[0]}
          <span style={{ opacity: 0.45, margin: `0 ${10 * k}px` }}>-</span>
          {score[1]}
        </div>
        {team(away)}
      </div>
      <div style={{ font: `800 ${58 * k}px ${SANS}`, color: "#f6f1e6", marginTop: 18 * k, lineHeight: 1.1, opacity: b, transform: `translateY(${(1 - b) * 20 * k}px)`, textTransform: "uppercase", letterSpacing: "0.02em" }}>{headline}</div>
    </div>
  );
};

/** the end card: final score, source credit and the reconstruction note */
export const EndCard: React.FC<{ fmt: Fmt; u: number; home: Team; away: Team; score: [number, number]; credit: string; next?: string }> = ({ fmt, u, home, away, score, credit, next }) => {
  const k = fmt.k * (fmt.vertical ? 1 : 1.1);
  const a = ease(u / 0.5);
  return (
    <div style={{ position: "absolute", inset: 0, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", background: `rgba(4,5,7,${0.55 * a})`, opacity: a, textShadow: SHADOW }}>
      <div style={{ font: `700 ${30 * k}px ${TYPE}`, color: "#f2c94c", letterSpacing: "0.18em" }}>FULL TIME</div>
      <div style={{ font: `800 ${96 * k}px ${SANS}`, color: "#fff", marginTop: 8 * k }}>
        {home.short} {score[0]}-{score[1]} {away.short}
      </div>
      {next ? <div style={{ font: `800 ${40 * k}px ${SANS}`, color: "#f6f1e6", marginTop: 24 * k }}>{next}</div> : null}
      <div style={{ font: `700 ${22 * k}px ${TYPE}`, color: "rgba(246,241,230,.75)", marginTop: 40 * k, maxWidth: fmt.w * 0.8, textAlign: "center", lineHeight: 1.5, letterSpacing: "0.06em" }}>{credit}</div>
    </div>
  );
};
