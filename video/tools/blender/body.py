"""Builds the player's body in Blender, with no window: bare body, then shirt and shorts as real cloth that is dropped
onto it, thickened and exported for src/stage/figure.ts.

    pip install bpy numpy scikit-image      (bpy is Blender as a Python module, free)
    python tools/blender/body.py            -> src/stage/body-mesh.json

Every number is in metres and matches the rest pose in figure.ts: standing, arms 45 degrees down, facing +z, y up.
"""
import base64, json, math, os, sys
import bpy
import numpy as np
from skimage.measure import marching_cubes

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "..", "src", "stage", "body-mesh.json")
HIP_X, HIP_Y, SH_X, SH_Y, UPPER, FORE, A = 0.115, 0.76, 0.2, 1.16, 0.225, 0.215, math.sqrt(0.5)
STEP = 0.0125


# ---------------------------------------------------------------- shapes as distance fields
def cone(a, b, ra, rb):
    a, b = np.array(a, float), np.array(b, float)
    d = b - a
    def f(p):
        h = np.clip(((p - a) @ d) / (d @ d), 0, 1)
        return np.linalg.norm(p - a - h[..., None] * d, axis=-1) - (ra + (rb - ra) * h)
    return f
def ball(c, r):
    c, r = np.array(c, float), np.array(r, float)
    def f(p):
        q = (p - c) / r
        k0, k1 = np.linalg.norm(q, axis=-1), np.linalg.norm(q / r, axis=-1)
        return k0 * (k0 - 1) / np.maximum(k1, 1e-9)
    return f
def smin(a, b, k):
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * k * 0.25
def smax(a, b, k):
    return -smin(-a, -b, k)
def flat(p):  # people are flatter than cylinders
    q = p.copy()
    q[..., 2] = q[..., 2] / 0.82
    return q
def on_arm(d):
    return (SH_X + A * d, SH_Y - A * d, 0)
def mir(p):
    q = p.copy()
    q[..., 0] = np.abs(q[..., 0])
    return q
def arm_d(p):  # distance down the arm
    return (np.abs(p[..., 0]) - SH_X) * A + (SH_Y - p[..., 1]) * A

def in_arm(p):  # beside the arm's axis, not down the flank
    return ((np.abs(p[..., 0]) - SH_X) * A - (SH_Y - p[..., 1]) * A > -0.125) & (np.abs(p[..., 0]) > 0.2)

def torso(p, grow):
    t = smin(cone((0, 0.8, 0), (0, 1.08, 0), 0.172 + grow, 0.178 + grow)(flat(p)), ball((0, 1.06, 0.01), (0.222 + grow, 0.18 + grow, 0.155 + grow))(p), 0.05)
    return t
def bare(p):
    """arms, neck, thighs, socks: everything the kit does not hide"""
    m = mir(p)
    x = HIP_X
    leg = cone((x, HIP_Y, 0), (x, 0.43, 0.004), 0.098, 0.078)(m)
    calf = smin(cone((x, 0.36, -0.012), (x, 0.2, 0), 0.081, 0.066)(m), cone((x, 0.4, 0), (x, 0.08, 0), 0.073, 0.06)(m), 0.03)
    band = cone((x, 0.385, -0.006), (x, 0.355, -0.008), 0.088, 0.088)(m)
    arm = smin(cone((SH_X, SH_Y, 0), on_arm(UPPER), 0.064, 0.056)(m), cone(on_arm(UPPER), on_arm(UPPER + FORE), 0.057, 0.05)(m), 0.03)
    neck = cone((0, 1.1, -0.005), (0, 1.32, 0), 0.085, 0.085)(p)
    body = smin(torso(p, 0), neck, 0.03)
    return np.minimum(np.minimum(smin(body, arm, 0.04), np.minimum(leg, calf)), band)
def shirt(p, gk):
    m = mir(p)
    t = smin(torso(p, 0.022), cone((0, 0.7, 0), (0, 0.9, 0), 0.24, 0.208)(flat(p)), 0.05)
    s = 0.42 if gk else 0.185
    sl = cone((SH_X - 0.01, SH_Y - 0.004, 0), on_arm(s + 0.03), 0.082, 0.078 if gk else 0.112)(m)
    return smin(t, sl, 0.06)
def shorts(p):
    m = mir(p)
    x = HIP_X
    leg = cone((x * 0.86, HIP_Y, 0), (x * 1.3, 0.47, 0.004), 0.112, 0.126)(m)
    waist = cone((0, 0.8, 0), (0, 0.76, 0), 0.182, 0.188)(flat(p))
    # the two legs meet at the crotch, with daylight below it
    leg = smax(leg, 0.006 - m[..., 0] - np.maximum(0, p[..., 1] - 0.62) * 4, 0.012)
    return smin(leg, waist, 0.035)


def surface(f, lo, hi, h):
    ax = [np.arange(a, b + h, h) for a, b in zip(lo, hi)]
    g = np.stack(np.meshgrid(*ax, indexing="ij"), -1)
    v, t, _, _ = marching_cubes(f(g), 0.0, spacing=(h, h, h))
    # faces look outward: positive volume
    if np.einsum("ij,ij->i", v[t[:, 0]], np.cross(v[t[:, 1]], v[t[:, 2]])).sum() < 0:
        t = t[:, ::-1]
    return v + np.array(lo), t


# ---------------------------------------------------------------- Blender (z up there: x, -z, y)
def to_bl(v):
    return np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)
def from_bl(v):
    return np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1)
def make(name, v, t):
    me = bpy.data.meshes.new(name)
    me.from_pydata(to_bl(v).tolist(), [], t.tolist())
    me.update()
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    return ob
def cut(ob, planes):
    """clean hems: each plane is (point, normal, which faces it may cut); what lies beyond it goes"""
    import bmesh
    from mathutils import Vector
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    side = lambda v, p, n: (v - np.array(p)) @ np.array(n)
    for p, n, of in planes:
        mid = lambda: from_bl(np.array([f.calc_center_median() for f in bm.faces]))
        fs = [f for f, q in zip(list(bm.faces), of(mid())) if q]
        geom = list({e for f in fs for e in f.edges} | {v for f in fs for v in f.verts}) + fs
        to = lambda q: Vector((q[0], -q[2], q[1]))
        bmesh.ops.bisect_plane(bm, geom=geom, dist=0.0015, plane_co=to(p), plane_no=to(n))
        c = mid()
        gone = of(c) & (side(c, p, n) > 0)
        bmesh.ops.delete(bm, geom=[f for f, q in zip(list(bm.faces), gone) if q], context="FACES")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0055)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=0.001)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(ob.data)
    bm.free()
def coords(ob):
    a = np.empty(len(ob.data.vertices) * 3)
    ob.data.vertices.foreach_get("co", a)
    return from_bl(a.reshape(-1, 3))

def drape(ob, body, pin, frames, grow, name):
    vg = ob.vertex_groups.new(name="pin")
    p = coords(ob)
    for i, w in enumerate(pin(p)):
        if w > 0:
            vg.add([i], float(w), "REPLACE")
    m = ob.modifiers.new("cloth", "CLOTH")
    s = m.settings
    s.quality = 8
    s.mass = 0.25
    s.tension_stiffness = s.compression_stiffness = 22
    s.shear_stiffness = 8
    s.bending_stiffness = 0.35
    s.air_damping = 2
    s.vertex_group_mass = "pin"
    s.shrink_min = s.shrink_max = -grow  # a kit is cut larger than the man: the spare cloth has to fold
    c = m.collision_settings
    c.distance_min = 0.004
    c.use_self_collision = False
    m.point_cache.frame_start, m.point_cache.frame_end = 1, frames
    sc = bpy.context.scene
    sc.frame_start, sc.frame_end = 1, frames
    for f in range(1, frames + 1):
        sc.frame_set(f)
    ev = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
    q = np.empty(len(ev.data.vertices) * 3)
    ev.data.vertices.foreach_get("co", q)
    q = from_bl(q.reshape(-1, 3))
    ob.modifiers.remove(m)
    print(name, len(p), "verts, moved", round(float(np.linalg.norm(q - p, axis=1).mean()) * 1000, 1), "mm on average, most", round(float(np.linalg.norm(q - p, axis=1).max()) * 1000, 1), "mm", flush=True)
    return p, q

def thicken(v, rest, t, th):
    """a second layer inside and a rolled edge, so hems have a thickness"""
    n = normals(v, t)
    e = {}
    for a, b, c in t:
        for i, j in ((a, b), (b, c), (c, a)):
            e[(i, j)] = 1
    rim = [(i, j) for (i, j) in e if (j, i) not in e]
    idx = sorted({i for r in rim for i in r})
    near = {i: k for k, i in enumerate(idx)}
    k = len(v)
    # only a strip inside the opening is needed: nobody sees further in
    inn = v[idx] - n[idx] * th
    up = v[idx] - n[idx] * th
    nb = {i: set() for i in idx}
    for a, b, c in t:
        for i, o in ((a, (b, c)), (b, (a, c)), (c, (a, b))):
            if i in nb:
                nb[i].update(x for x in o if x not in near)
    for q, i in enumerate(idx):
        if nb[i]:
            d = v[list(nb[i])].mean(0) - v[i]
            up[q] += d / (np.linalg.norm(d) + 1e-9) * 0.035
    m = len(idx)
    faces = []
    for i, j in rim:
        a, b = near[i], near[j]
        faces += [(j, i, k + a), (j, k + a, k + b), (k + b, k + a, k + m + a), (k + b, k + m + a, k + m + b)]
    return np.vstack([v, inn, up]), np.vstack([rest, rest[idx], rest[idx]]), np.vstack([t, np.array(faces)])

def normals(v, t):
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    n = np.zeros_like(v)
    for k in range(3):
        np.add.at(n, t[:, k], f)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
def tris(ob):
    ob.data.calc_loop_triangles()
    a = np.empty(len(ob.data.loop_triangles) * 3, int)
    ob.data.loop_triangles.foreach_get("vertices", a)
    return a.reshape(-1, 3)
def smooth(v, t, k, it, fixed=None):
    for _ in range(it):
        s, c = np.zeros_like(v), np.zeros(len(v))
        for i, j in ((0, 1), (1, 2), (2, 0)):
            np.add.at(s, t[:, i], v[t[:, j]]); np.add.at(c, t[:, i], 1)
            np.add.at(s, t[:, j], v[t[:, i]]); np.add.at(c, t[:, j], 1)
        w = v + (s / np.maximum(c, 1)[:, None] - v) * k
        v = w if fixed is None else np.where(fixed[:, None], v, w)
    return v


def build(gk):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sl = 0.42 if gk else 0.185
    bv, bt = surface(bare, (-0.62, 0.05, -0.26), (0.62, 1.36, 0.26), STEP)
    man = make("man", bv, bt)
    col = man.modifiers.new("col", "COLLISION")
    man.collision.thickness_outer = 0.006
    man.collision.cloth_friction = 6

    every = lambda c: np.ones(len(c), bool)
    pv, pt = surface(shorts, (-0.36, 0.36, -0.3), (0.36, 1.05, 0.3), STEP)
    po = make("shorts", pv, pt)
    cut(po, [((0, 0.515, 0), (0, -1, 0), every), ((0, 0.79, 0), (0, 1, 0), every)])
    p0, p1 = drape(po, man, lambda p: np.clip((p[:, 1] - 0.75) / 0.02, 0, 1), 45, 0.05, "shorts")
    po.data.vertices.foreach_set("co", to_bl(p1).ravel())
    po.data.update()
    po.modifiers.new("col", "COLLISION")
    po.collision.thickness_outer = 0.006

    sv, st = surface(lambda p: shirt(p, gk), (-0.62, 0.6, -0.3), (0.62, 1.4, 0.3), STEP)
    sh = make("shirt", sv, st)
    neck = lambda c: np.hypot(c[:, 0], c[:, 2])
    arm = lambda s: (lambda c: in_arm(c) & (c[:, 0] * s > 0))
    cut(sh, [((0, 0.752, 0), (0, -1, 0), lambda c: ~in_arm(c)), (on_arm(sl), (A, -A, 0), arm(1)), ((-on_arm(sl)[0], on_arm(sl)[1], 0), (-A, -A, 0), arm(-1)), ((0, 1.236, 0), (0, 1, 0.16), lambda c: np.abs(c[:, 0]) < 0.17)])
    s0, s1 = drape(sh, man, lambda p: np.clip((p[:, 1] - 1.15) / 0.05, 0, 1) * (neck(p) < 0.16), 45, 0.06, "shirt")

    parts = []
    for ob, a, b, part in ((sh, s0, s1, 1), (po, p0, p1, 2)):
        t = tris(ob)
        b = a + smooth(b - a, t, 0.5, 9)  # the fold stays, the crumple at triangle size goes
        parts.append((*thicken(b, a, t, 0.007), part))
    # the body only where it can be seen
    c = bv[bt].mean(1)
    hid = ((arm_d(c) < sl - 0.07) | ~in_arm(c)) & (c[:, 1] > 0.6) & (c[:, 1] < 1.15)
    bt2 = bt[~hid]
    used = np.unique(bt2)
    re = np.full(len(bv), -1); re[used] = np.arange(len(used))
    parts.insert(0, (bv[used], bv[used], re[bt2], 0))

    V, R, T, P, k = [], [], [], [], 0
    for v, r, t, part in parts:
        V.append(v); R.append(r); T.append(t + k); P.append(np.full(len(v), part)); k += len(v)
    V, R, T, P = np.vstack(V), np.vstack(R), np.vstack(T), np.concatenate(P)
    # the winding has to face outward for every part
    N = np.zeros_like(V)
    for q in range(3):
        sel = P[T[:, 0]] == q
        N += normals(V, T[sel]) * (P == q)[:, None]
    N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-9)
    print("gk" if gk else "outfield", len(V), "verts", len(T), "triangles", flush=True)
    b64 = lambda a, ty: base64.b64encode(a.astype(ty).tobytes()).decode()
    return {"n": len(V), "pos": b64(np.round(V * 20000), "<i2"), "rest": b64(np.round(R * 20000), "<i2"), "nor": b64(np.round(N * 32000), "<i2"), "part": b64(P, "u1"), "idx": b64(T, "<u2")}

if __name__ == "__main__":
    data = {"scale": 20000, "outfield": build(False), "keeper": build(True)}
    with open(OUT, "w") as f:
        json.dump(data, f)
    print("written", os.path.normpath(OUT), os.path.getsize(OUT) // 1024, "KB")
