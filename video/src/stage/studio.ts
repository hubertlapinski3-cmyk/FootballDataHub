// One figure alone, close up, in front of a plain wall: the pictures of the haircuts and beards the app's character
// designer shows, and the check sheet of all of them (compositions `Styles` and `StyleTile`).
import * as THREE from "three";
import type { Look, Kit } from "../recap/types";
import { FACES, Figure, HEAD_Y } from "./figure";
import { mat, setMood, U } from "./light";
import * as P from "./pose";
import { Renderer } from "./post";
import STYLES from "./styles.json";
import { NIGHT } from "./world";

export const KIT: Kit = { shirt: "#b8f400", trim: "#15161c", shorts: "#15161c", socks: "#b8f400", pattern: "plain" };
/** the light of the Lineup sheet; the app's live figure uses it too */
export const STUDIO = { ...NIGHT, keyI: 1.9, dir: [0.35, 0.62, 0.75] as [number, number, number], groundI: 0.2 };
export type Tile = { id: string; label: string; look: Look };
const PALE = "#dba986";
export const TILES: Tile[] = [
  ...[STYLES.bald, ...STYLES.hair, ...STYLES.older].map((h) => ({ id: `hair-${h.id}`, label: h.label, look: { hair: h.id, hairColor: "#6a4426", skin: PALE, build: {} } })),
  ...[STYLES.clean, ...STYLES.beards].map((b) => ({ id: `beard-${b.id}`, label: b.label, look: { hair: "short", hairColor: "#4a2e1a", beardStyle: b.id, skin: PALE, build: {} } })),
];
export class Studio {
  r: Renderer;
  scene = new THREE.Scene();
  cam: THREE.PerspectiveCamera;
  figs = new Map<string, Figure>();
  constructor(canvas: HTMLCanvasElement, public w: number, public h: number) {
    this.r = new Renderer(canvas, w, h);
    this.cam = new THREE.PerspectiveCamera(20, w / h, 0.1, 50);
    const wall = new THREE.Mesh(new THREE.PlaneGeometry(60, 60), mat({ key: "wall", surf: "alb = vec3(0.0); spec = 0.0; rim = 0.0; ao = 0.0; emit = vec3(0.042, 0.047, 0.058);" }));
    wall.position.z = -3;
    this.scene.add(wall);
  }
  /** `across` figures beside each other in rows, each seen a little from the side */
  draw(tiles: Tile[], across: number, frame: number) {
    setMood({ ...STUDIO, fogD: 0 });
    U.uTime.value = 1;
    for (const f of this.figs.values()) f.group.visible = false;
    const rows = Math.ceil(tiles.length / across), W = 1.16, H = 1.16;
    tiles.forEach((t, i) => {
      let f = this.figs.get(t.id);
      if (!f) this.figs.set(t.id, (f = new Figure({ id: t.id, name: "", number: 10, gk: false, kit: KIT, ...t.look, hero: true })));
      if (!f.group.parent) this.scene.add(f.group);
      f.group.visible = true;
      // the head alone: a shirt sixty times over only distracts, and in a sheet it would hide the row below
      for (const c of f.group.children) c.visible = c === f.head;
      f.apply(((i % across) - (across - 1) / 2) * W, -Math.floor(i / across) * H, 0, 0.42, P.pose({}));
      f.setFace(FACES.calm, 1, [-0.25, 0], false);
    });
    const y = HEAD_Y + (tiles[0].id.startsWith("beard") ? -0.1 : 0.04) - ((rows - 1) / 2) * H, d = 9;
    this.cam.fov = (Math.atan((rows * H) / 2 / d) * 360) / Math.PI;
    this.cam.position.set(0, y + 0.25, d);
    this.cam.lookAt(0, y, 0);
    this.cam.updateProjectionMatrix();
    this.cam.updateMatrixWorld();
    this.r.render(this.scene, this.cam, { focus: d, blur: 0, bloom: 0, vig: 0 }, new THREE.Vector3(0, y, 0), 6, frame);
  }
}
