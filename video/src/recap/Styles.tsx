// Every haircut and beard of the character designer. `Styles`: all of them with their names, twelve to a frame, to check
// that no two look alike. `StyleTile`: one to a frame, the small pictures the app shows (tools/bake_designer.mjs).
import React from "react";
import { AbsoluteFill, continueRender, delayRender, useCurrentFrame, useVideoConfig } from "remotion";
import { useFonts } from "../inkbeat/core/frame";
import { Studio, TILES } from "../stage/studio";

export const PER = 12;
export const stylePages = Math.ceil(TILES.length / PER);
export const tileCount = TILES.length;
export const Styles: React.FC<{ single?: boolean }> = ({ single }) => {
  const f = useCurrentFrame(), { width, height } = useVideoConfig(), ready = useFonts();
  const n = single ? 1 : PER, tiles = TILES.slice(f * n, f * n + n);
  const ref = React.useRef<HTMLCanvasElement>(null), studio = React.useRef<Studio | null>(null);
  React.useLayoutEffect(() => {
    if (!ready) return;
    const h = delayRender(`styles ${f}`);
    studio.current ??= new Studio(ref.current!, width, height);
    studio.current.draw(single ? tiles : [...tiles], single ? 1 : 4, f);
    const g = studio.current.r.gl.getContext();
    g.readPixels(0, 0, 1, 1, g.RGBA, g.UNSIGNED_BYTE, new Uint8Array(4));
    continueRender(h);
  }, [f, ready, width, height]);
  return (
    <AbsoluteFill style={{ background: "#0a0b0d" }}>
      <canvas ref={ref} width={width} height={height} />
      {!single && (
        <div style={{ position: "absolute", inset: 0, display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gridAutoRows: height / Math.ceil(tiles.length / 4), fontFamily: "Poppins", fontWeight: 700, fontSize: 24, color: "#fff" }}>
          {tiles.map((t) => <div key={t.id} style={{ padding: 14, textAlign: "center", alignSelf: "end" }}>{t.label}</div>)}
        </div>
      )}
    </AbsoluteFill>
  );
};
