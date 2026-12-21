import type { KeyAction, Player, RecapInput, Side, XY } from "./types";
import type { Word } from "../inkbeat/core/captions";

export const L: number;
export const W: number;
export const FPS: number;
export type MotionKind = "pass" | "carry" | "shot" | "save" | "duel";
export type BallSeg = { t0: number; t1: number; a: XY; b: XY; arc: number; kind: MotionKind | "roll" };
export type Plan = {
  id: string;
  att: Side;
  dur: number;
  lead: number;
  ball: BallSeg[];
  keys: Record<string, Array<{ t: number; p: XY }>>;
  pucks: string[];
  goalAt: number | null;
  shotEnd: XY | null;
  scorer: string | null;
  minute: number;
};
export type Segment = { kind: "hook" | "action" | "react" | "potm" | "end"; start: number; dur: number; action?: string; index?: number };
export type Line = { id: string; text: string; start: number; max: number };
export type Timeline = { fps: number; total: number; frames: number; segments: Segment[]; lines: Line[]; wps: number };

export const motionKind: (kind: string) => MotionKind;
export const onPitch: (input: RecapInput, minute: number) => { home: Player[]; away: Player[] };
export const planAction: (input: RecapInput, ka: KeyAction) => Plan;
export const ballAt: (plan: Plan, t: number) => [number, number, number];
export const offball: (input: RecapInput, plan: Plan, p: Player, t: number) => XY;
export const puckAt: (input: RecapInput, plan: Plan, id: string, t: number) => { p: XY; on: boolean };
export const boardAt: (input: RecapInput, plan: Plan, t: number, minGap?: number) => Array<{ id: string; p: XY; on: boolean }>;
export const trailTo: (plan: Plan, t: number, step?: number) => Array<[number, number, number]>;
export const SEG: { hook: number; react: number; potm: number; end: number };
export const buildTimeline: (input: RecapInput) => Timeline;
export const estimateWords: (tl: Timeline) => Word[];
export const scoreAt: (input: RecapInput, tl: Timeline, T: number) => [number, number];
