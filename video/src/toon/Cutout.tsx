// Hand-drawn 2D characters (the SVG rig) used as textures on flat cards standing in the 3D scene: the reference's
// look is drawn art moved through real depth, so the characters stay drawings and only the space is 3D.
import React from "react";
import { continueRender, delayRender } from "remotion";
import { useThree } from "@react-three/fiber";
import * as THREE from "three";
import type { V3 } from "../inkbeat/types";

// ------------------------------------------------------------------ SVG -> texture (loaded before the frame renders)
const texStore = new Map<string, THREE.CanvasTexture>();
const loadSvg = (key: string, svg: string, store: Map<string, THREE.CanvasTexture> = texStore) =>
  new Promise<void>((res, rej) => {
    if (store.has(key)) return res();
    const img = new Image();
    img.onload = () => {
      const c = document.createElement("canvas");
      c.width = img.width;
      c.height = img.height;
      c.getContext("2d")!.drawImage(img, 0, 0);
      const t = new THREE.CanvasTexture(c);
      t.colorSpace = THREE.SRGBColorSpace;
      t.anisotropy = 8;
      store.set(key, t);
      res();
    };
    img.onerror = () => rej(new Error("svg texture failed: " + key));
    img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
  });
/** load a set of drawn sprites; returns true once every one is a texture */
export const useSprites = (sprites: Record<string, string>) => {
  const keys = Object.keys(sprites).join("|");
  const [ok, setOk] = React.useState(() => Object.keys(sprites).every((k) => texStore.has(k)));
  React.useEffect(() => {
    if (Object.keys(sprites).every((k) => texStore.has(k))) return setOk(true);
    const h = delayRender("sprites " + keys.slice(0, 40));
    Promise.all(Object.entries(sprites).map(([k, s]) => loadSvg(k, s))).then(() => {
      setOk(true);
      continueRender(h);
    });
  }, [keys]);
  return ok;
};

// ------------------------------------------------------------------ live puppets: one drawing per frame
// The rig draws the in-between for this exact frame; the drawing is loaded as a texture, then the 3D view is drawn
// again (the canvas only redraws by itself when the frame number changes). The store is bounded.
const liveStore = new Map<string, THREE.CanvasTexture>();
const LIVE_MAX = 24;
export const hashKey = (name: string, svg: string) => {
  let h = 5381;
  for (let i = 0; i < svg.length; i++) h = ((h << 5) + h + svg.charCodeAt(i)) | 0;
  return name + "#" + (h >>> 0).toString(36) + "." + svg.length;
};
/** returns a counter that goes up each time a new set of drawings has become textures; pass it to <Redraw/> */
export const useLiveSprites = (sprites: Record<string, string>) => {
  const sig = Object.keys(sprites).join("|");
  const [ver, setVer] = React.useState(0);
  const hold = React.useRef<number | null>(null);
  React.useLayoutEffect(() => {
    const keys = Object.keys(sprites);
    const miss = keys.filter((k) => !liveStore.has(k));
    if (!miss.length) return;
    const h = delayRender("live drawings");
    hold.current = h;
    let off = false;
    Promise.all(miss.map((k) => loadSvg(k, sprites[k], liveStore))).then(() => {
      for (const k of [...liveStore.keys()]) {
        if (liveStore.size <= LIVE_MAX) break;
        if (!keys.includes(k)) {
          liveStore.get(k)!.dispose();
          liveStore.delete(k);
        }
      }
      if (off) return;
      setVer((n) => n + 1);
    });
    return () => {
      off = true;
      if (hold.current === h) {
        continueRender(h);
        hold.current = null;
      }
    };
  }, [sig]);
  const done = React.useCallback(() => {
    if (hold.current !== null) {
      continueRender(hold.current);
      hold.current = null;
    }
  }, []);
  return { ver, done };
};
/** put inside the <View/>: draws the 3D view again once new drawings are in, then lets the frame be captured */
export const Redraw: React.FC<{ ver: number; done: () => void }> = ({ ver, done }) => {
  const { advance } = useThree();
  React.useEffect(() => {
    if (ver === 0) return;
    advance(performance.now());
    done();
  }, [ver, advance, done]);
  return null;
};

/** a drawn character standing at `p` (its feet), `h` world units tall, turned to face the camera around the y axis */
export const Cutout: React.FC<{ sprite: string; p: V3; h: number; cam: V3; flip?: boolean; lean?: number; shadow?: boolean; lit?: boolean; squash?: number; tilt?: number; hop?: number }> = ({ sprite, p, h, cam, flip, lean = 0, shadow = true, lit = false, squash = 1, tilt = 0, hop = 0 }) => {
  const tex = texStore.get(sprite) ?? liveStore.get(sprite);
  if (!tex) return null;
  const k = h / 600; // the rig draws a figure about 600 units tall in a 660 x 720 box, feet 20 above the bottom edge
  const yaw = Math.atan2(cam[0] - p[0], cam[2] - p[2]);
  // from a high camera the card leans back toward the lens (as the reference does in its top-down shots), so it never reads as a thin edge
  const pitch = Math.max(0, Math.min(1.25, Math.atan2(cam[1] - (p[1] + h * 0.5), Math.hypot(cam[0] - p[0], cam[2] - p[2])))) * 0.85;
  return (
    <group position={p}>
      {shadow ? (
        <mesh rotation={[-Math.PI / 2, 0, 0]} position={[0, 0.006, 0]} userData={{ outline: false }}>
          <circleGeometry args={[h * 0.3, 32]} />
          <meshBasicMaterial color="#3a2030" transparent opacity={0.22} depthWrite={false} />
        </mesh>
      ) : null}
      <group rotation={[0, yaw, 0]}>
        <group position={[0, hop, 0]} rotation={[-pitch, 0, tilt]} scale={[1 / Math.sqrt(squash), squash, 1]}>
        <mesh position={[0, 340 * k, 0]} rotation={[lean, 0, 0]} scale={[flip ? -1 : 1, 1, 1]}>
          <planeGeometry args={[660 * k, 720 * k]} />
          {lit ? (
            <meshLambertMaterial map={tex} alphaTest={0.5} side={THREE.DoubleSide} userData={{ cutout: true }} />
          ) : (
            <meshBasicMaterial map={tex} alphaTest={0.5} toneMapped={false} side={THREE.DoubleSide} userData={{ cutout: true }} />
          )}
        </mesh>
        </group>
      </group>
    </group>
  );
};
