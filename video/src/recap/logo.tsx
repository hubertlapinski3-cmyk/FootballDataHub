// The Data Hub mark: a pitch in a circle. The small cut has heavier lines, for sizes under about 40 pixels.
// Same drawing as crates/hub-app/assets/brand.
import React from "react";

export const MARK = {
  full: { d: "M104.5 512a407.5 407.5 0 1 1 815 0a407.5 407.5 0 1 1 -815 0ZM104.5 512H919.5M404.2 512a107.8 107.8 0 1 1 215.6 0a107.8 107.8 0 1 1 -215.6 0ZM338.1 143.47V271.5H685.9V143.47M426.94 271.5A95.7 95.7 0 0 0 597.06 271.5M338.1 880.53V752.5H685.9V880.53M426.94 752.5A95.7 95.7 0 0 1 597.06 752.5", w: 23.8 },
  small: { d: "M56 512a456 456 0 1 1 912 0a456 456 0 1 1 -912 0ZM56 512H968M384 512a128 128 0 1 1 256 0a128 128 0 1 1 -256 0ZM312 102.2V262H712V102.2M312 921.8V762H712V921.8", w: 76 },
};
export const MARK_STOPS: Array<[number, string]> = [[0, "#10B981"], [0.5, "#A3E635"], [1, "#FCCC12"]];
export const Mark: React.FC<{ size: number }> = ({ size }) => (
  <svg width={size} height={size} viewBox="0 0 1024 1024" style={{ display: "block" }}>
    <defs>
      <linearGradient id="datahub" gradientUnits="userSpaceOnUse" x1="262" y1="762" x2="762" y2="262">
        {MARK_STOPS.map(([o, c]) => <stop key={o} offset={o} stopColor={c} />)}
      </linearGradient>
    </defs>
    <path d={MARK.full.d} fill="none" stroke="url(#datahub)" strokeWidth={MARK.full.w} />
  </svg>
);
/** the mark on a canvas, `s` pixels wide with its corner at x, y */
export const drawMark = (g: CanvasRenderingContext2D, x: number, y: number, s: number) => {
  const c = g.createLinearGradient(262, 762, 762, 262);
  for (const [o, q] of MARK_STOPS) c.addColorStop(o, q);
  g.save();
  g.translate(x, y);
  g.scale(s / 1024, s / 1024);
  g.strokeStyle = c;
  g.lineWidth = MARK.small.w;
  g.stroke(new Path2D(MARK.small.d));
  g.restore();
};
