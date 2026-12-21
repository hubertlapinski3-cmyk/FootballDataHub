// One scene, two outputs: the 9:16 short (1080 x 1920) and the 16:9 video (1920 x 1080). Everything on screen asks
// useFmt() where it may sit. The vertical safe area keeps clear of the TikTok / Shorts / Reels interface: the top
// 210 px (status and tabs), the bottom 440 px (caption, sound, buttons) and the right 150 px (like, comment, share).
import { useVideoConfig } from "remotion";

export type Fmt = {
  vertical: boolean;
  w: number;
  h: number;
  /** type scale: 1 at 1080 px wide vertical, 0.8 on the wide frame */
  k: number;
  safe: { top: number; bottom: number; left: number; right: number };
  /** centre line of the word captions, share of the height */
  capY: number;
};
export const fmtOf = (w: number, h: number): Fmt =>
  h > w
    ? { vertical: true, w, h, k: w / 1080, safe: { top: 210 * (w / 1080), bottom: 440 * (w / 1080), left: 64 * (w / 1080), right: 150 * (w / 1080) }, capY: 0.6 }
    : { vertical: false, w, h, k: (h / 1080) * 0.8, safe: { top: 70 * (h / 1080), bottom: 70 * (h / 1080), left: 96 * (h / 1080), right: 96 * (h / 1080) }, capY: 0.86 };
export const useFmt = () => {
  const { width, height } = useVideoConfig();
  return fmtOf(width, height);
};
