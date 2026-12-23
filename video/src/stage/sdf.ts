// Sculpting: signed distance functions turned into smooth meshes (naive surface nets). Every character part is
// modelled this way, so the chunky bodies have no seams and no modelling files have to travel with the project.
import * as THREE from "three";

export type V = [number, number, number];
export type SDF = (x: number, y: number, z: number) => number;
export const clamp = (x: number, a = 0, b = 1) => Math.max(a, Math.min(b, x));
export const lerp = (a: number, b: number, k: number) => a + (b - a) * k;
export const smooth = (a: number, b: number, x: number) => {
  const t = clamp((x - a) / (b - a || 1e-9));
  return t * t * (3 - 2 * t);
};
/** smooth union / smooth subtraction with blend radius k */
export const smin = (a: number, b: number, k: number) => {
  const h = clamp(0.5 + (0.5 * (b - a)) / k);
  return lerp(b, a, h) - k * h * (1 - h);
};
export const smax = (a: number, b: number, k: number) => -smin(-a, -b, k);
/** a capsule whose radius runs from ra to rb */
export const cone = (a: V, b: V, ra: number, rb: number): SDF => {
  const bx = b[0] - a[0], by = b[1] - a[1], bz = b[2] - a[2];
  const bb = bx * bx + by * by + bz * bz || 1e-9;
  return (x, y, z) => {
    const px = x - a[0], py = y - a[1], pz = z - a[2];
    const h = clamp((px * bx + py * by + pz * bz) / bb);
    return Math.hypot(px - bx * h, py - by * h, pz - bz * h) - lerp(ra, rb, h);
  };
};
export const ellipsoid = (c: V, r: V): SDF => (x, y, z) => {
  const px = (x - c[0]) / r[0], py = (y - c[1]) / r[1], pz = (z - c[2]) / r[2];
  const k0 = Math.hypot(px, py, pz);
  const k1 = Math.hypot(px / r[0], py / r[1], pz / r[2]);
  return k1 < 1e-6 ? -Math.min(r[0], r[1], r[2]) : (k0 * (k0 - 1)) / k1;
};

const cache = new Map<string, THREE.BufferGeometry>();
export const sculpt = (key: string, f: SDF, min: V, max: V, h: number): THREE.BufferGeometry => {
  const hit = cache.get(key);
  if (hit) return hit;
  const nx = Math.ceil((max[0] - min[0]) / h) + 1, ny = Math.ceil((max[1] - min[1]) / h) + 1, nz = Math.ceil((max[2] - min[2]) / h) + 1;
  const v = new Float32Array(nx * ny * nz);
  const at = (i: number, j: number, k: number) => i + nx * (j + ny * k);
  for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) v[at(i, j, k)] = f(min[0] + i * h, min[1] + j * h, min[2] + k * h);
  const id = new Int32Array(nx * ny * nz).fill(-1);
  const pos: number[] = [], nor: number[] = [], idx: number[] = [];
  const e = h * 0.5;
  for (let k = 0; k < nz - 1; k++)
    for (let j = 0; j < ny - 1; j++)
      for (let i = 0; i < nx - 1; i++) {
        let mask = 0;
        const c: number[] = [];
        for (let q = 0; q < 8; q++) {
          const d = v[at(i + (q & 1), j + ((q >> 1) & 1), k + (q >> 2))];
          c.push(d);
          if (d < 0) mask |= 1 << q;
        }
        if (mask === 0 || mask === 255) continue;
        let sx = 0, sy = 0, sz = 0, n = 0;
        for (let a = 0; a < 8; a++)
          for (let b = 0; b < 3; b++) {
            const o = a | (1 << b);
            if (o === a || c[a] < 0 === c[o] < 0) continue;
            const t = c[a] / (c[a] - c[o]);
            sx += (a & 1) + (b === 0 ? t : 0);
            sy += ((a >> 1) & 1) + (b === 1 ? t : 0);
            sz += (a >> 2) + (b === 2 ? t : 0);
            n++;
          }
        const x = min[0] + (i + sx / n) * h, y = min[1] + (j + sy / n) * h, z = min[2] + (k + sz / n) * h;
        id[at(i, j, k)] = pos.length / 3;
        pos.push(x, y, z);
        const gx = f(x + e, y, z) - f(x - e, y, z), gy = f(x, y + e, z) - f(x, y - e, z), gz = f(x, y, z + e) - f(x, y, z - e);
        const l = Math.hypot(gx, gy, gz) || 1;
        nor.push(gx / l, gy / l, gz / l);
      }
  const quad = (a: number, b: number, c: number, d: number, fl: boolean) => (fl ? idx.push(a, b, c, a, c, d) : idx.push(a, c, b, a, d, c));
  for (let k = 1; k < nz - 1; k++)
    for (let j = 1; j < ny - 1; j++)
      for (let i = 1; i < nx - 1; i++) {
        const s = v[at(i, j, k)] < 0;
        if (s !== v[at(i + 1, j, k)] < 0) quad(id[at(i, j - 1, k - 1)], id[at(i, j, k - 1)], id[at(i, j, k)], id[at(i, j - 1, k)], s);
        if (s !== v[at(i, j + 1, k)] < 0) quad(id[at(i - 1, j, k - 1)], id[at(i - 1, j, k)], id[at(i, j, k)], id[at(i, j, k - 1)], s);
        if (s !== v[at(i, j, k + 1)] < 0) quad(id[at(i - 1, j - 1, k)], id[at(i, j - 1, k)], id[at(i, j, k)], id[at(i - 1, j, k)], s);
      }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nor, 3));
  g.setIndex(idx);
  cache.set(key, g);
  return g;
};

export const hash = (n: number) => {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
};
