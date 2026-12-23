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
  /** clip speed over match speed, 1 to 1.3 */
  rate: number;
  ball: BallSeg[];
  keys: Record<string, Array<{ t: number; p: XY }>>;
  pucks: string[];
  goalAt: number | null;
  shotEnd: XY | null;
  scorer: string | null;
  minute: number;
  starts: number[];
};
export type Finish = {
  att: Side;
  from: number;
  /** put into his own net: the shooter plays for the other team */
  own: boolean;
  shooter: string;
  passer: string | null;
  S: XY;
  T: [number, number, number];
  A: XY | null;
  recv: XY;
  outcome: "goal" | "saved" | "off_target" | "woodwork" | "blocked";
  header: boolean;
  foot: "left" | "right";
  penalty: boolean;
  setPiece: boolean;
  lofted: boolean;
  range: number;
  reach: number;
  tPass: number;
  tRecv: number;
  tShot: number;
  tEnd: number;
  live: number;
};
export type Segment = { kind: "hook" | "action" | "finish" | "replay" | "react" | "potm" | "end"; start: number; dur: number; action?: string; index?: number };
export type Line = { id: string; text: string; start: number; max: number };
export type Timeline = { fps: number; total: number; frames: number; segments: Segment[]; lines: Line[]; wps: number };

export const motionKind: (kind: string) => MotionKind;
export const onPitch: (input: RecapInput, minute: number) => { home: Player[]; away: Player[] };
export const planAction: (input: RecapInput, ka: KeyAction) => Plan;
export const ballAt: (plan: Plan, t: number) => [number, number, number];
export const puckAt: (input: RecapInput, plan: Plan, id: string, t: number) => { p: XY; on: boolean };
export const boardAt: (input: RecapInput, plan: Plan, t: number) => Array<{ id: string; p: XY; on: boolean }>;
export const trailTo: (plan: Plan, t: number, step?: number) => Array<[number, number, number]>;
export const GOAL_HALF: number;
export const BAR: number;
export const finishOf: (input: RecapInput, ka: KeyAction) => Finish | null;
export const replayOf: (fin: Finish) => { a: [number, number][]; b: [number, number][]; cut: number; dur: number };
export const goalTime: (tl: Timeline, input: RecapInput, ka: KeyAction) => number;
export const SEG: { hook: number; party: number; react: number; potm: number; end: number };
export const buildTimeline: (input: RecapInput) => Timeline;
export const estimateWords: (tl: Timeline) => Word[];
export const scoreAt: (input: RecapInput, tl: Timeline, T: number) => [number, number];
