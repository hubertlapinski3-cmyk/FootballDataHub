export const DEFS: string;
export const charSVG: (c: Record<string, unknown>, expr?: string, pose?: string, px?: number) => string;
export type Pose2 = { pose: string; expr: string };
export type LiveState = { a: Pose2; b?: Pose2; k?: number; kL?: number; ke?: number; blink?: number; mouth?: string; mouthOpen?: number; yaw?: number; pitch?: number; tilt?: number; dy?: number; sway?: number[] };
export const charLive: (c: Record<string, unknown>, st: LiveState, px?: number) => string;
