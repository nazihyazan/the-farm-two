"""Realistic procedural Blender models for the farm's baked plant sprites.

These builders replace the stylised low-poly models in ``sprite_models.py``
(matching ``build_*`` signatures: ``builder(mb, growth, variant)`` with world
+Z up, camera at -Y). The shapes are modelled, not just textured:

  * true leaf geometry — parametric pointed-oval blades with a raised
    midrib, arch and droop — scattered by the hundred for canopies;
  * bark-ribbed trunks and branches swept along curves (parallel-transport
    lathe with rib modulation);
  * ribbed gourds with groove shading, a phyllotaxis seed spiral and
    individual petal blades on the sunflower, areole bumps on the cactus;
  * a plank-by-plank treasure chest with curved lid slabs and iron bands.

Imported by ``render_realistic_sprites.py`` inside Blender's Python.
"""

import math
import random

import bpy
from mathutils import Vector

import sprite_models as sm

MeshBuilder = sm.MeshBuilder
add_ellipsoid = sm.add_ellipsoid
add_lathe = sm.add_lathe
add_tube = sm.add_tube
add_blade = sm.add_blade
add_box = sm.add_box
add_cylinder = sm.add_cylinder

TAU = math.tau


# ---------------------------------------------------------------------------
# Generic geometry helpers
# ---------------------------------------------------------------------------

def add_leaf_axes(mb, origin, fwd, right, up, length, width, mat,
                  arch=0.16, fold=0.30, droop=0.12, rows=6):
    """One modelled leaf: pointed-oval blade, raised midrib, arched centreline."""
    o = Vector(origin)
    f = Vector(fwd).normalized()
    r = Vector(right).normalized()
    u = Vector(up).normalized()
    verts = []
    for i in range(rows + 1):
        t = i / rows
        wp = width * 0.5 * (math.sin(math.pi * min(1.0, 0.10 + 0.90 * t)) ** 0.85) * (1.0 - 0.55 * t * t)
        arch_off = (arch * math.sin(math.pi * t) - droop * t * t) * length
        c = o + f * (t * length) + u * arch_off
        for s in (-1.0, 0.0, 1.0):
            ridge = u * (fold * width * 0.30 * (1.0 - abs(s)) * (1.0 - 0.45 * t))
            verts.append(tuple(c + r * (s * wp) + ridge))
    faces = []
    cols = 3
    for i in range(rows):
        a = i * cols
        b = a + cols
        faces.append((a, a + 1, b + 1, b))
        faces.append((a + 1, a + 2, b + 2, b + 1))
    mb.add(verts, faces, mat, True)


def leaf_axes(yaw, pitch):
    """(forward, right, up) for a leaf growing outward at yaw/pitch."""
    f = Vector((math.sin(yaw) * math.cos(pitch), -math.cos(yaw) * math.cos(pitch), math.sin(pitch)))
    r = Vector((math.cos(yaw), math.sin(yaw), 0.0))
    u = r.cross(f).normalized()
    return f, r, u


def add_leaf(mb, origin, yaw, pitch, length, width, mat, arch=0.16, fold=0.30, droop=0.12, roll=0.0):
    f, r, u = leaf_axes(yaw, pitch)
    if roll:
        c, s = math.cos(roll), math.sin(roll)
        r, u = r * c + u * s, u * c - r * s
    add_leaf_axes(mb, origin, f, r, u, length, width, mat, arch=arch, fold=fold, droop=droop)


def lathe_path(mb, spine, radii, mat, segs=16, ribs=0, rib_amp=0.0, cap=True):
    """Sweep a ribbed circular profile along a polyline spine.

    ``radii`` may be a list (one per spine point) or a scalar. ``ribs``
    adds a cosine modulation around the profile (bark ridges, cactus
    ribs, pumpkin stems).
    """
    pts = [Vector(p) for p in spine]
    n = len(pts)
    if n < 2:
        return
    if not isinstance(radii, (list, tuple)):
        radii = [radii] * n
    rings = []
    prev_u = None
    for i in range(n):
        if i == 0:
            tang = (pts[1] - pts[0]).normalized()
        elif i == n - 1:
            tang = (pts[-1] - pts[-2]).normalized()
        else:
            tang = (pts[i + 1] - pts[i - 1]).normalized()
        if prev_u is None:
            ref = Vector((0, 0, 1)) if abs(tang.z) < 0.9 else Vector((1, 0, 0))
            u = tang.cross(ref).normalized()
        else:
            u = prev_u - tang * prev_u.dot(tang)
            if u.length < 1e-6:
                ref = Vector((0, 0, 1)) if abs(tang.z) < 0.9 else Vector((1, 0, 0))
                u = tang.cross(ref)
            u.normalize()
        v = tang.cross(u).normalized()
        prev_u = u
        ring = []
        for ia in range(segs):
            th = TAU * ia / segs
            rr = radii[i] * (1.0 + rib_amp * math.cos(ribs * th)) if ribs else radii[i]
            ring.append(tuple(pts[i] + u * (math.cos(th) * rr) + v * (math.sin(th) * rr)))
        rings.append(ring)
    verts = [p for ring in rings for p in ring]
    faces = []
    for i in range(n - 1):
        a0 = i * segs
        b0 = (i + 1) * segs
        for ia in range(segs):
            ia2 = (ia + 1) % segs
            faces.append((a0 + ia, a0 + ia2, b0 + ia2, b0 + ia))
    if cap:
        cb = len(verts)
        verts.append(tuple(pts[0]))
        ct = len(verts)
        verts.append(tuple(pts[-1]))
        o = (n - 1) * segs
        for ia in range(segs):
            ia2 = (ia + 1) % segs
            faces.append((cb, ia2, ia))
            faces.append((ct, o + ia, o + ia2))
    mb.add(verts, faces, mat, True)


def scatter_leaf(mb, rng, origin, palette, size_lo=0.09, size_hi=0.17, pitch_lo=-0.5, pitch_hi=0.9):
    yaw = rng.uniform(0, TAU)
    pitch = rng.uniform(pitch_lo, pitch_hi)
    length = rng.uniform(size_lo, size_hi)
    mat = palette[rng.randrange(len(palette))]
    add_leaf(mb, origin, yaw, pitch, length, length * rng.uniform(0.42, 0.62), mat,
             arch=rng.uniform(0.08, 0.26), fold=rng.uniform(0.22, 0.42),
             droop=rng.uniform(0.04, 0.30), roll=rng.uniform(-0.9, 0.9))


GREENS_TREE = ('#2f4d0e', '#40661a', '#568326', '#6f9c30', '#8bb840', '#a9cc54')
GREENS_BUSH = ('#334f10', '#476d18', '#5d8a22', '#79a832', '#97c246')
GREENS_LEAF = ('#3c6b1a', '#548c26', '#6fa832', '#8cc244', '#a9d65c')


# ---------------------------------------------------------------------------
# Grass tuft: dense multi-segment blades + grain ears with individual grains
# ---------------------------------------------------------------------------

def build_grass(mb, p, variant):
    rng = random.Random(110 + variant * 31)
    greens = [mb.mat(h, 0.66) for h in ('#356317', '#4c801f', '#679a29', '#87b53c', '#a4cb58')]
    golds = [mb.mat(h, 0.58) for h in ('#a37424', '#c4912f', '#ddae45', '#efc96a')]
    ears = [mb.mat(h, 0.52) for h in ('#caa038', '#dfb654', '#f2d07f')]
    soil = mb.mat('#4c3a1c', 0.92)
    g = 0.34 + 0.66 * (p ** 0.85)
    # Dark soil mound so blades emerge from earth, not air.
    add_ellipsoid(mb, (0, 0, 0.015), (0.46, 0.38, 0.055), soil, segs=22, rings=10,
                  noise=0.10, rng=random.Random(117 + variant))
    n_blades = int(46 + 150 * p)
    for _ in range(n_blades):
        a = rng.uniform(0, TAU)
        r = (rng.random() ** 0.7) * 0.44
        bx, by = math.cos(a) * r, math.sin(a) * r * 0.86
        h = rng.uniform(0.26, 0.60) * g * (0.6 + 0.4 * p)
        add_blade(mb, (bx, by, 0.01), h, rng.uniform(0.12, 0.30) * g,
                  rng.uniform(0.018, 0.040), rng.uniform(0, TAU),
                  rng.uniform(0.25, 0.85), rng.uniform(0.15, 0.70),
                  greens[rng.randrange(len(greens))], segs=8, fold=0.38,
                  side_curve=rng.uniform(-0.14, 0.14))
    # Seed stalks with drooping ears of individual grains.
    n_stalks = int(4 + 16 * p)
    for _ in range(n_stalks):
        a = rng.uniform(0, TAU)
        r = rng.uniform(0.05, 0.40)
        bx, by = math.cos(a) * r, math.sin(a) * r * 0.86
        h_st = rng.uniform(0.62, 0.95) * g
        yaw = a + rng.uniform(-0.5, 0.5)
        lean = rng.uniform(0.15, 0.45)
        bend = rng.uniform(0.2, 0.5)
        add_blade(mb, (bx, by, 0.01), h_st, rng.uniform(0.16, 0.30), 0.016,
                  yaw, lean, bend, golds[rng.randrange(len(golds))] if p > 0.4 else greens[1],
                  segs=8, fold=0.3)
        if p > 0.4:
            dx, dy = math.sin(yaw), -math.cos(yaw)
            reach = lean + bend
            tip = Vector((bx + dx * 0.24 * reach, by + dy * 0.24 * reach, h_st * 0.94))
            em = ears[rng.randrange(len(ears))]
            for k in range(7):
                t = k / 6.0
                c = tip + Vector((dx * 0.16 * t, dy * 0.16 * t, 0.05 * t - 0.11 * t * t))
                rr = 0.032 * (1.0 - 0.45 * t) * (0.6 + 0.4 * g)
                add_ellipsoid(mb, tuple(c), (rr * 0.8, rr * 1.5, rr * 0.8), em,
                              segs=8, rings=5, rot_z=yaw + rng.uniform(-0.3, 0.3))


# ---------------------------------------------------------------------------
# Carrot: ringed root shoulder + feathery leaf spray
# ---------------------------------------------------------------------------

def build_carrot(mb, p, variant):
    rng = random.Random(220 + variant * 23)
    greens = [mb.mat(h, 0.62) for h in GREENS_LEAF]
    soil = mb.mat('#54401f', 0.94)
    orange = [mb.mat(h, 0.48) for h in ('#b85c14', '#d97316', '#ef8c26')]
    g = 0.30 + 0.70 * (p ** 0.8)
    # Deep soil cone the root grows out of (buried tip stays hidden).
    add_lathe(mb, [(0.27, -0.19), (0.25, -0.06), (0.18, 0.02), (0.11, 0.055), (0.001, 0.07)],
              soil, segs=28, center=(0, 0, 0), wobble=0.05, rng=random.Random(228 + variant))
    # Long smooth root: thick at the crown (top), tapering to a fine point
    # at the buried tip, faint growth rings.
    prof = []
    steps = 16
    for i in range(steps + 1):
        t = i / steps
        z = -0.14 * g + t * 0.48 * g
        r = (0.19 * (t ** 1.6) + 0.004) * (0.55 + 0.45 * g)
        r *= 1.0 + 0.05 * math.sin(t * 30.0)
        prof.append((max(0.004, r), z))
    prof.append((0.001, 0.35 * g + 0.015))
    add_lathe(mb, prof, orange[1], segs=40, center=(0, 0, 0))
    crown_z = 0.33 * g
    # Feathery fronds: a central stem with paired fine leaflets, like the
    # reference bunch. 14-22 fronds arcing out of the crown.
    stem_mat = greens[1]
    n_fronds = int(10 + 12 * p)
    for _ in range(n_fronds):
        a = rng.uniform(0, TAU)
        reach = rng.uniform(0.22, 0.40) * g
        hgt = rng.uniform(0.30, 0.52) * g
        dx, dy = math.cos(a), math.sin(a)
        stem_pts = [(dx * 0.02, dy * 0.02, crown_z),
                    (dx * reach * 0.45, dy * reach * 0.45, crown_z + hgt * 0.62),
                    (dx * reach, dy * reach, crown_z + hgt)]
        lathe_path(mb, stem_pts, [0.011, 0.008, 0.004], stem_mat, segs=7)
        # Leaflets along the stem, angled out and forward.
        for k in range(6):
            t = 0.18 + 0.13 * k
            bx = dx * reach * t
            by = dy * reach * t
            bz = crown_z + hgt * (0.62 * (t / 0.45) if t < 0.45 else 0.62 + 0.38 * ((t - 0.45) / 0.55))
            for sgn in (-1, 1):
                yaw = a + sgn * rng.uniform(0.55, 0.95)
                add_blade(mb, (bx, by, bz), rng.uniform(0.05, 0.10) * g,
                          rng.uniform(0.07, 0.13) * g * (1.0 - 0.4 * t),
                          rng.uniform(0.008, 0.016), yaw,
                          rng.uniform(0.5, 0.9), rng.uniform(0.3, 0.7),
                          greens[rng.randrange(len(greens))], segs=5, fold=0.3)
    # Fine spray filling the crown.
    n = int(20 + 44 * p)
    for _ in range(n):
        a = rng.uniform(0, TAU)
        h = rng.uniform(0.14, 0.34) * g
        add_blade(mb, (rng.uniform(-0.03, 0.03), rng.uniform(-0.03, 0.03), crown_z),
                  h, rng.uniform(0.08, 0.20) * g, rng.uniform(0.010, 0.022),
                  a, rng.uniform(0.35, 0.95), rng.uniform(0.25, 0.8),
                  greens[rng.randrange(len(greens))], segs=7, fold=0.3,
                  side_curve=rng.uniform(-0.15, 0.15))
    # A few broad true leaves.
    for _ in range(int(2 + 4 * p)):
        a = rng.uniform(0, TAU)
        L = rng.uniform(0.24, 0.38) * g
        add_leaf(mb, (0, 0, crown_z), a, rng.uniform(0.5, 0.95), L, L * 0.5,
                 greens[rng.randrange(len(greens))], arch=0.22, droop=0.3)


# ---------------------------------------------------------------------------
# Pumpkin: deep-ribbed gourd, ridged stem, big lobed leaves, tendril
# ---------------------------------------------------------------------------

def _gourd_mats(mb):
    return [mb.mat(h, 0.34) for h in ('#8a3d08', '#c05f0c', '#e67f16', '#f7a83c', '#ffc46a')]


def build_pumpkin(mb, p, variant):
    rng = random.Random(330 + variant * 29)
    mats = _gourd_mats(mb)
    greens = [mb.mat(h, 0.64) for h in GREENS_LEAF]
    vine = mb.mat('#5c6e24', 0.72)
    g = 0.24 + 0.76 * (p ** 0.82)
    ribs = 10 if variant == 0 else 12
    phase = 0.35 + variant * 0.4
    rs, hs = 0.44 * g, 0.52 * g

    def radial(th, z, r):
        return 1.0 + 0.10 * math.cos(ribs * th + phase) * (0.5 + 0.5 * math.sin(math.pi * min(1.0, z / max(hs, 1e-4) * 0.95 + 0.03)))

    def face_mat(fx, fy, fz):
        ang = math.atan2(fy, fx)
        hfrac = (fz - 0.02) / max(hs, 1e-4)
        ribv = math.cos(ribs * ang + phase)
        light_side = -0.42 * fx / max(rs, 1e-4) + 0.55 * hfrac
        if ribv > 0.45:
            return mats[2] if light_side > 0.25 else mats[1]
        if ribv < -0.35:
            return mats[0] if light_side < 0.62 else mats[1]
        return mats[3] if light_side > 0.55 else mats[2]

    prof_pts = [(0.02, 0.004), (0.34, 0.018), (0.68, 0.06), (0.90, 0.15), (1.0, 0.27),
                (0.97, 0.39), (0.80, 0.47), (0.52, 0.515), (0.22, 0.515), (0.03, 0.495)]
    prof = [(r * rs, z * hs) for r, z in prof_pts]
    add_lathe(mb, prof, face_mat, segs=88, center=(0.0, 0.0, 0.02), radial=radial, cap=True,
              wobble=0.012, rng=rng)
    # Flared calyx star where the stem meets the fruit.
    calyx_mat = mb.mat('#6d7a2c', 0.72)
    add_lathe(mb, [(0.02, 0.0), (0.13 * g + 0.01, 0.012), (0.09 * g + 0.008, 0.035), (0.04 * g + 0.005, 0.05)],
              calyx_mat, segs=36, center=(0.0, 0.0, 0.02 + hs * 0.475))
    # Thick ridged bent stem leaning like the reference pumpkin's vine.
    stem_mat = mb.mat('#66591f', 0.78)
    lathe_path(mb, [(0.0, 0.0, 0.02 + hs * 0.50), (0.02 * g, 0.0, 0.02 + hs * 0.60),
                    (0.07 * g, 0.012, 0.02 + hs * 0.71), (0.15 * g, 0.02, 0.02 + hs * 0.76)],
               [0.068 * g + 0.010, 0.058 * g + 0.008, 0.042 * g + 0.006, 0.024 * g + 0.004],
               stem_mat, segs=22, ribs=5, rib_amp=0.22)
    # Big lobed leaves on petioles.
    n_leaves = int(round(2 + 5 * p))
    for i in range(n_leaves):
        yaw = TAU * i / max(1, n_leaves) + variant * 0.7 + rng.uniform(-0.3, 0.3)
        base = (math.cos(yaw) * 0.06, math.sin(yaw) * 0.06, 0.05)
        tip = (math.cos(yaw) * (0.34 * g), math.sin(yaw) * (0.34 * g), 0.20 * g + 0.05)
        lathe_path(mb, [base, ((base[0] + tip[0]) / 2, (base[1] + tip[1]) / 2, 0.13 * g + 0.05), tip],
                   [0.016, 0.012, 0.009], vine, segs=8)
        L = rng.uniform(0.42, 0.58) * g
        add_leaf(mb, tip, yaw + math.pi / 2 + rng.uniform(-0.4, 0.4), rng.uniform(0.25, 0.6),
                 L, L * 0.92, greens[rng.randrange(len(greens))], arch=0.22, fold=0.34, droop=0.35,
                 roll=rng.uniform(-0.4, 0.4))
    # Spiral tendril.
    if p > 0.35:
        pts = []
        cx0, cy0 = 0.20 * math.cos(variant * 2.0 + 0.6), 0.18 * math.sin(variant * 2.0 + 0.6)
        for k in range(9):
            t = k / 8.0
            a = t * TAU * 1.6
            pts.append((cx0 + 0.10 * t + 0.045 * math.cos(a) * (0.3 + t),
                        cy0 + 0.045 * math.sin(a) * (0.3 + t),
                        0.05 + 0.16 * t * g))
        lathe_path(mb, pts, [0.011 - 0.006 * (k / 8.0) for k in range(9)], vine, segs=7)


# ---------------------------------------------------------------------------
# Sunflower: ribbed stem, heart leaves, phyllotaxis seed disk, petal ring
# ---------------------------------------------------------------------------

def build_sunflower(mb, p, variant):
    rng = random.Random(440 + variant * 19)
    greens = [mb.mat(h, 0.62) for h in GREENS_LEAF]
    petal_mats = [mb.mat(h, 0.5) for h in ('#e08a10', '#f5ae16', '#ffc93e', '#ffd968')]
    seed_mats = [mb.mat(h, 0.55) for h in ('#4a3220', '#654628', '#7d5c34', '#9b8664')]
    bract = mb.mat('#4c7020', 0.66)
    g = 0.30 + 0.70 * (p ** 0.85)
    lean = 0.10 + 0.08 * variant
    top = Vector((lean * g * 0.4, -0.04 * g, 1.02 * g))
    # Ribbed stem.
    lathe_path(mb, [(0, 0, 0.0), (0.01 * g, 0, 0.34 * g), (lean * 0.3 * g, -0.02, 0.68 * g), tuple(top)],
               [0.034 * g + 0.006, 0.028 * g + 0.005, 0.023 * g + 0.004, 0.019 * g + 0.003],
               greens[1], segs=16, ribs=8, rib_amp=0.10)
    # Heart leaves on petioles.
    for i in range(int(round(1 + 3 * p))):
        yaw = rng.uniform(0, TAU)
        z0 = (0.25 + 0.45 * rng.random()) * g
        bx, by = math.cos(yaw) * 0.03, math.sin(yaw) * 0.03
        tip = (bx + math.cos(yaw) * 0.22 * g, by + math.sin(yaw) * 0.22 * g, z0 + 0.10 * g)
        lathe_path(mb, [(bx, by, z0), ((bx + tip[0]) / 2, (by + tip[1]) / 2, z0 + 0.03), tip],
                   [0.013, 0.010, 0.007], greens[0], segs=8)
        L = rng.uniform(0.30, 0.42) * g
        add_leaf(mb, tip, yaw + math.pi / 2, rng.uniform(0.15, 0.45), L, L * 0.78,
                 greens[rng.randrange(len(greens))], arch=0.18, droop=0.30, roll=rng.uniform(-0.3, 0.3))
    if p < 0.30:
        # Young bud: green sepals closing over a small disk.
        for k in range(9):
            a = TAU * k / 9
            d = Vector((math.cos(a) * 0.7, math.sin(a) * 0.7 - 0.45, 0.75)).normalized()
            rgt = Vector((-math.sin(a), math.cos(a), 0.0))
            up = rgt.cross(d).normalized()
            add_leaf_axes(mb, top, d, rgt, up, 0.20 * g, 0.08 * g, bract, arch=0.1, droop=0.05)
        return
    # Head: normal tilts toward the camera (-Y) and up.
    n = Vector((0.04 * variant - 0.02, -0.58, 0.81)).normalized()
    u = Vector((1.0, 0.0, 0.0))
    v = n.cross(u).normalized()
    u = v.cross(n).normalized()
    R = 0.265 * g
    center = top + n * 0.05 * g
    # Seed disk: shallow dome of packed seeds in a phyllotaxis spiral.
    n_seeds = int(40 + 110 * p)
    golden = 2.39996
    for k in range(n_seeds):
        rr = R * math.sqrt((k + 0.5) / n_seeds) * 0.92
        th = k * golden + variant
        pos = center + u * (math.cos(th) * rr) + v * (math.sin(th) * rr) + n * (0.028 * g * (1 - (rr / R) ** 2))
        sr = (0.030 * g) * (0.75 + 0.4 * (rr / R))
        add_ellipsoid(mb, tuple(pos), (sr, sr * 1.25, sr * 0.8), seed_mats[rng.randrange(len(seed_mats))],
                      segs=7, rings=5, rot_z=th)
    # Ray petals around the rim.
    n_petals = int(20 + 14 * p)
    for k in range(n_petals):
        th = TAU * k / n_petals + rng.uniform(-0.06, 0.06)
        radial_dir = u * math.cos(th) + v * math.sin(th)
        base = center + radial_dir * R * 0.92 - n * 0.012
        d = (radial_dir - n * rng.uniform(0.18, 0.40)).normalized()
        rgt = radial_dir.cross(n).normalized()
        up = rgt.cross(d).normalized()
        L = rng.uniform(0.22, 0.33) * g
        add_leaf_axes(mb, tuple(base), tuple(d), tuple(rgt), tuple(up), L, L * 0.30,
                      petal_mats[rng.randrange(len(petal_mats))], arch=0.22, fold=0.1, droop=0.28)
    # Green bracts behind the disk.
    for k in range(10):
        th = TAU * k / 10 + 0.3
        radial_dir = u * math.cos(th) + v * math.sin(th)
        base = center + radial_dir * R * 0.7 - n * 0.045 * g
        d = (radial_dir + n * -0.55).normalized()
        rgt = radial_dir.cross(n).normalized()
        up = rgt.cross(d).normalized()
        add_leaf_axes(mb, tuple(base), tuple(d), tuple(rgt), tuple(up), 0.15 * g, 0.07 * g,
                      bract, arch=0.12, fold=0.2, droop=0.2)


# ---------------------------------------------------------------------------
# Bush: branch framework buried in hundreds of leaf cards + berries
# ---------------------------------------------------------------------------

def build_bush(mb, p, variant):
    rng = random.Random(550 + variant * 27)
    greens = [mb.mat(h, 0.68) for h in GREENS_BUSH]
    bark = mb.mat('#4c3319', 0.85)
    g = 0.32 + 0.68 * (p ** 0.8)
    for i in range(6):
        a = TAU * i / 6 + variant * 0.5 + rng.uniform(-0.3, 0.3)
        tip = (math.cos(a) * rng.uniform(0.30, 0.48) * g, math.sin(a) * rng.uniform(0.26, 0.40) * g,
               rng.uniform(0.34, 0.52) * g)
        mid = (tip[0] * 0.5, tip[1] * 0.5, tip[2] * 0.45)
        lathe_path(mb, [(0, 0, 0.0), mid, tip], [0.030 * g + 0.006, 0.020 * g + 0.004, 0.009],
                   bark, segs=9, ribs=6, rib_amp=0.12)
    # Leaf-card canopy: shell-biased scatter in a dome.
    n_leaves = int(200 + 480 * p)
    for _ in range(n_leaves):
        a = rng.uniform(0, TAU)
        shell = 0.45 + 0.55 * (rng.random() ** 0.7)
        px = math.cos(a) * 0.52 * g * shell * rng.uniform(0.75, 1.0)
        py = math.sin(a) * 0.44 * g * shell * rng.uniform(0.75, 1.0)
        pz = (0.10 + 0.52 * rng.random() * shell) * g
        scatter_leaf(mb, rng, (px, py, pz), greens, 0.09, 0.17)
    if p > 0.45:
        purples = [mb.mat(h, 0.26) for h in ('#5e2a86', '#833fb4', '#a85fd2')]
        hi = mb.mat('#d3a4f0', 0.22)
        n_berry = int(3 + 9 * p)
        for i in range(n_berry):
            a = rng.uniform(0, TAU)
            rr = rng.uniform(0.38, 0.54) * g
            bx, by = math.cos(a) * rr, math.sin(a) * rr * 0.85 - 0.05
            bz = rng.uniform(0.22, 0.46) * g
            for k in range(5):
                off = TAU * k / 5 + i
                rad = rng.uniform(0.032, 0.050) * (0.6 + 0.4 * g)
                mat = hi if k == 0 else purples[rng.randrange(len(purples))]
                add_ellipsoid(mb, (bx + math.cos(off) * 0.05, by + math.sin(off) * 0.05 - 0.01,
                                   bz + math.sin(off * 1.3) * 0.04), (rad, rad, rad), mat,
                              segs=11, rings=7)
    if p >= 0.78:
        golds = [mb.mat(h, 0.3) for h in ('#d79726', '#f0bb45', '#ffe28a')]
        for k in range(3):
            a = variant + k * 2.2
            add_ellipsoid(mb, (math.cos(a) * 0.34 * g, math.sin(a) * 0.30 * g - 0.06, 0.40 * g),
                          (0.055,) * 3, golds[k % 2], segs=12, rings=8)


# ---------------------------------------------------------------------------
# Tree: bark-ribbed trunk, limbs, leaf-card canopy lobes, fruit
# ---------------------------------------------------------------------------

def build_tree(mb, p, variant):
    rng = random.Random(660 + variant * 21)
    barks = [mb.mat(h, 0.84) for h in ('#3a2010', '#57351a', '#75502a')]
    greens = [mb.mat(h, 0.70) for h in GREENS_TREE]
    g = 0.34 + 0.66 * (p ** 0.82)
    bend = 0.02 + 0.02 * variant
    # Trunk with root flare and bark ribs.
    lathe_path(mb, [(0, 0, -0.02), (bend * 0.4, 0, 0.22 * g), (bend, 0.01, 0.44 * g),
                    (bend * 1.4, 0.01, 0.62 * g)],
               [0.17 * g + 0.02, 0.115 * g + 0.014, 0.085 * g + 0.011, 0.058 * g + 0.008],
               barks[1], segs=22, ribs=9, rib_amp=0.13)
    for k in range(5):
        a = TAU * k / 5 + 0.5 + variant * 0.4
        lathe_path(mb, [(math.cos(a) * 0.20 * g, math.sin(a) * 0.20 * g, -0.01),
                        (math.cos(a) * 0.10 * g, math.sin(a) * 0.10 * g, 0.05 * g),
                        (math.cos(a) * 0.05 * g, math.sin(a) * 0.05 * g, 0.13 * g)],
                   [0.055 * g + 0.010, 0.042 * g + 0.008, 0.028 * g + 0.005], barks[0], segs=12, ribs=7, rib_amp=0.12)
    # Limbs into the canopy lobes.
    lobes = [
        (0.0, 0.0, 1.14, 0.36, 0.32, 0.30), (-0.32, 0.02, 0.98, 0.30, 0.27, 0.26),
        (0.33, 0.0, 1.00, 0.31, 0.27, 0.25), (-0.14, -0.10, 1.30, 0.28, 0.25, 0.23),
        (0.17, 0.10, 1.31, 0.27, 0.25, 0.22), (0.02, -0.14, 0.92, 0.26, 0.22, 0.22),
        (-0.24, -0.12, 0.84, 0.22, 0.20, 0.19), (0.26, -0.10, 0.86, 0.23, 0.20, 0.20),
    ]
    for (cx, cy, cz, rx, ry, rz) in lobes:
        ox, oz = cx * (0.72 + 0.28 * g), cz * g
        lathe_path(mb, [(bend, 0.01, 0.55 * g), (ox * 0.55, cy * 0.55, oz * 0.72), (ox, cy, oz - rz * 0.4)],
                   [0.045 * g + 0.006, 0.028 * g + 0.004, 0.014 * g + 0.002], barks[2], segs=10, ribs=6, rib_amp=0.10)
    # Canopy: leaf cards packed on each lobe shell, denser and smaller
    # than the first pass so no smooth lobe surface shows through.
    n_lobes = max(1, int(round(1 + 7 * (p ** 0.8))))
    for li, (cx, cy, cz, rx, ry, rz) in enumerate(lobes):
        if li >= n_lobes and li != 0:
            continue
        cs = g if li < 4 else (0.5 + 0.5 * g)
        ox, oz = cx * (0.72 + 0.28 * g) + 0.03 * variant, cz * g
        n = int(130 + 170 * p)
        for _ in range(n):
            # Random direction, biased to the outer shell and camera side.
            th = rng.uniform(0, TAU)
            ph = math.acos(rng.uniform(-1.0, 1.0))
            shell = rng.uniform(0.62, 1.05)
            px = ox + math.sin(ph) * math.cos(th) * rx * cs * shell
            py = cy + math.sin(ph) * math.sin(th) * ry * cs * shell
            pz = oz + math.cos(ph) * rz * cs * shell
            mat_pool = greens
            if pz > oz + rz * cs * 0.3:
                mat_pool = greens[3:]
            scatter_leaf(mb, rng, (px, py, pz), mat_pool, 0.09, 0.165)
        # Hanging leaf clusters under the lobe rim.
        for _ in range(int(14 * p) + 4):
            th = rng.uniform(0, TAU)
            px = ox + math.cos(th) * rx * cs * rng.uniform(0.55, 0.95)
            py = cy + math.sin(th) * ry * cs * rng.uniform(0.55, 0.95)
            pz = oz - rz * cs * rng.uniform(0.45, 0.85)
            scatter_leaf(mb, rng, (px, py, pz), greens[1:], 0.09, 0.15,
                         pitch_lo=-0.85, pitch_hi=-0.15)
    if p >= 0.78:
        fruits = [mb.mat(h, 0.30) for h in ('#c7841d', '#e7ad38', '#e2622b')]
        spots = [(-0.30, -0.20, 0.94), (0.23, -0.20, 1.04), (0.05, -0.24, 1.17),
                 (-0.13, -0.23, 0.83), (0.34, -0.12, 0.92), (-0.05, -0.26, 1.0)]
        for i, (fx, fy, fz) in enumerate(spots[:4 + variant]):
            sz = 0.068 * (0.65 + 0.35 * g)
            pos = (fx * (0.72 + 0.28 * g) + 0.03 * variant, fy - 0.05, fz * g)
            add_ellipsoid(mb, pos, (sz, sz, sz * 1.08), fruits[i % 3], segs=13, rings=9, rot_z=i * 0.7)
            lathe_path(mb, [(pos[0], pos[1], pos[2] + sz * 0.9), (pos[0] + 0.012, pos[1], pos[2] + sz * 1.5)],
                       [0.008, 0.004], barks[0], segs=6)


# ---------------------------------------------------------------------------
# Cactus: ribbed columns swept along spines + areole bumps
# ---------------------------------------------------------------------------

def _cactus_column(mb, spine_radii, mat, areole_mat, rng, ribs=12):
    pts = [Vector(s) for s, _r in spine_radii]
    radii = [r for _s, r in spine_radii]
    lathe_path(mb, [tuple(q) for q in pts], radii, mat, segs=36, ribs=ribs, rib_amp=0.055)
    # Areoles along the rib crests.
    for i in range(len(pts) - 1):
        a, b = pts[i], pts[i + 1]
        seg_len = (b - a).length
        n_steps = max(1, int(seg_len / 0.085))
        for si in range(n_steps):
            t = (si + 0.5) / n_steps
            c = a.lerp(b, t)
            rr = radii[i] * (1 - t) + radii[i + 1] * t
            for rib in range(ribs):
                th = TAU * rib / ribs
                pos = c + Vector((math.cos(th) * rr * 1.045, math.sin(th) * rr * 1.045, 0))
                add_ellipsoid(mb, tuple(pos), (0.013, 0.013, 0.017), areole_mat, segs=6, rings=4)


def build_cactus(mb, p, variant):
    rng = random.Random(770 + variant * 17)
    greens = [mb.mat(h, 0.52) for h in ('#2e6b1e', '#3f872a', '#57a238', '#74bc4a')]
    areole = mb.mat('#e8e3b0', 0.7)
    g = 0.34 + 0.66 * (p ** 0.82)
    H = 0.95 * g
    # Main column: straight spine, domed top via radius taper.
    spine = []
    profile = [(0.0, 0.19), (0.12, 0.20), (0.45, 0.195), (0.75, 0.185), (0.92, 0.165), (1.0, 0.10), (1.04, 0.02)]
    for (t, rf) in profile:
        spine.append(((0.012 * variant * t, 0.0, H * t), rf * g * (0.75 + 0.25 * min(1.0, t * 3))))
    mat_main = greens[1]
    _cactus_column(mb, spine, mat_main, areole, rng)
    # Arms: elbow spines out and up (lower/upper by variant).
    arm_base_z = (0.38 if variant == 0 else 0.30) * g
    for side, (out_r, up_h) in enumerate(((0.30, 0.52), (0.26, 0.42))):
        sgn = -1 if side == 0 else 1
        r_arm = 0.115 * g
        spine_arm = [
            ((sgn * 0.10 * g, 0, arm_base_z), r_arm * 0.9),
            ((sgn * (0.10 + out_r * 0.55) * g, 0, arm_base_z + 0.02), r_arm),
            ((sgn * (0.10 + out_r) * g, 0, arm_base_z + 0.10 * g), r_arm * 1.02),
            ((sgn * (0.10 + out_r) * g, 0, arm_base_z + up_h * 0.55 * g), r_arm * 0.98),
            ((sgn * (0.10 + out_r) * g, 0, arm_base_z + up_h * g), r_arm * 0.80),
            ((sgn * (0.10 + out_r) * g, 0, arm_base_z + up_h * g + 0.05 * g), r_arm * 0.35),
        ]
        _cactus_column(mb, spine_arm, greens[2] if side else greens[0], areole, rng)
    if p >= 0.7:
        pink = [mb.mat(h, 0.45) for h in ('#e86a8a', '#f48fb0', '#ffc2d4')]
        cx, cz = 0.012 * variant, H * 1.04
        for k in range(8):
            a = TAU * k / 8
            f, r, u = leaf_axes(a, 0.9)
            add_leaf_axes(mb, (cx, 0, cz), f, r, u, 0.09 * g, 0.045 * g, pink[k % 3],
                          arch=0.3, fold=0.15, droop=0.1)
        add_ellipsoid(mb, (cx, 0, cz + 0.01), (0.028 * g,) * 3, mb.mat('#f7d154', 0.4), segs=10, rings=7)


# ---------------------------------------------------------------------------
# Hedge: clipped core buried under outward leaf cards
# ---------------------------------------------------------------------------

def build_hedge(mb, p, variant):
    rng = random.Random(880 + variant * 13)
    greens = [mb.mat(h, 0.74) for h in ('#24380a', '#35520f', '#4c6e16', '#648c1f', '#7fa82c', '#9cc23e')]
    core = greens[1]
    add_ellipsoid(mb, (0.0, 0.0, 0.34), (0.415, 0.265, 0.33), core, segs=28, rings=16,
                  noise=0.03, rng=random.Random(881), exp=0.52)
    # Leaf cards just above the core surface (same superellipsoid param
    # add_ellipsoid uses), random orientations like the bush canopy,
    # biased to the camera-facing top/front so the visible faces cover.
    def _spow(v, e):
        return math.copysign(abs(v) ** e, v)
    for _ in range(1150):
        if rng.random() < 0.72:
            th = rng.uniform(math.pi * 0.82, math.pi * 2.18)
            ph = math.acos(rng.uniform(-0.25, 1.0))
        else:
            th = rng.uniform(0, TAU)
            ph = math.acos(rng.uniform(-0.85, 1.0))
        shell = rng.uniform(1.02, 1.13)
        sr = _spow(math.sin(ph), 0.52)
        px = sr * math.cos(th) * 0.415 * shell
        py = sr * math.sin(th) * 0.265 * shell
        pz = 0.34 + _spow(math.cos(ph), 0.52) * 0.33 * shell
        if pz < 0.04:
            continue
        L = rng.uniform(0.085, 0.15)
        add_leaf(mb, (px, py, pz), rng.uniform(0, TAU), rng.uniform(-0.25, 0.95),
                 L, L * 0.55, greens[rng.randrange(len(greens))],
                 arch=rng.uniform(0.1, 0.26), fold=0.3, droop=rng.uniform(0.08, 0.32),
                 roll=rng.uniform(-1.0, 1.0))


# ---------------------------------------------------------------------------
# Treasure chest: plank body, curved slab lid, iron bands, rivets, coins
# ---------------------------------------------------------------------------

def build_treasure(mb, p, variant):
    rng = random.Random(990 + variant * 17)
    woods = [mb.mat(h, 0.62) for h in ('#4a2a10', '#643a17', '#7d4b20', '#96602c', '#ad7438')]
    iron = mb.mat('#3d3a36', 0.42, metallic=0.85)
    iron_hi = mb.mat('#6b665e', 0.34, metallic=0.9)
    gold = [mb.mat(h, 0.28, metallic=0.9) for h in ('#b07f24', '#d3a13a', '#eec95e')]
    g = 0.55 + 0.45 * p
    W, D, H = 0.68 * g, 0.44 * g, 0.36 * g
    # Core + proud horizontal planks on front/back/sides.
    add_box(mb, (0, 0, H / 2), (W, D, H), woods[0])
    for i in range(3):
        z = H * (0.18 + 0.32 * i)
        th = 0.028 * g
        add_box(mb, (0, -D / 2 - 0.004, z), (W + 0.006, th, H * 0.27), woods[1 + (i % 3)])
        add_box(mb, (0, D / 2 + 0.004, z), (W + 0.006, th, H * 0.27), woods[2 + (i % 2)])
        add_box(mb, (-W / 2 - 0.004, 0, z), (th, D, H * 0.27), woods[3 - (i % 2)])
        add_box(mb, (W / 2 + 0.004, 0, z), (th, D, H * 0.27), woods[1 + ((i + 1) % 3)])
    # Corner posts.
    for sx in (-1, 1):
        for sy in (-1, 1):
            add_box(mb, (sx * W / 2, sy * D / 2, H / 2), (0.045 * g, 0.045 * g, H), woods[3])
    # Curved lid: five slabs following a half-cylinder arc on X.
    R = D / 2 + 0.012
    lid_cz = H
    for k in range(5):
        ang = math.radians(-68 + k * 34)
        cy = math.sin(ang) * R
        cz = lid_cz + math.cos(ang) * R * 0.82
        add_box(mb, (0, cy, cz), (W + 0.02, R * 0.62, 0.030 * g), woods[2 + (k % 3)],
                rot=(ang, 0, 0))
    add_box(mb, (0, 0, lid_cz + R * 0.82 - 0.01), (W + 0.02, 0.03, 0.03), iron)
    # Iron bands: two straps over lid and down the front/back.
    for bx in (-W * 0.30, W * 0.30):
        add_box(mb, (bx, -D / 2 - 0.012, H / 2), (0.050 * g, 0.014, H + 0.02), iron)
        add_box(mb, (bx, D / 2 + 0.012, H / 2), (0.050 * g, 0.014, H + 0.02), iron)
        for k in range(3):
            ang = math.radians(-52 + k * 52)
            cy = math.sin(ang) * (R + 0.018)
            cz = lid_cz + math.cos(ang) * (R + 0.018) * 0.82
            add_box(mb, (bx, cy, cz), (0.050 * g, R * 0.72, 0.016), iron_hi, rot=(ang, 0, 0))
        # Rivets down the front strap.
        for i in range(4):
            add_ellipsoid(mb, (bx, -D / 2 - 0.022, H * (0.15 + 0.23 * i)), (0.011 * g,) * 3,
                          iron_hi, segs=8, rings=6)
    # Lock plate + hasp + keyhole.
    add_box(mb, (0, -D / 2 - 0.020, H * 0.78), (0.10 * g, 0.016, 0.13 * g), iron_hi)
    add_ellipsoid(mb, (0, -D / 2 - 0.032, H * 0.78), (0.016 * g, 0.010, 0.022 * g),
                  mb.mat('#17120c', 0.5, metallic=0.4), segs=10, rings=7)
    # Side handles.
    for sx in (-1, 1):
        pts = [(sx * (W / 2 + 0.01), -0.09 * g, H * 0.62), (sx * (W / 2 + 0.07 * g), 0, H * 0.58),
               (sx * (W / 2 + 0.01), 0.09 * g, H * 0.62)]
        lathe_path(mb, pts, [0.011, 0.011, 0.011], iron, segs=8)
    if p > 0.5:
        # Spilled gold coins in front of the chest.
        dark = mb.mat('#2a1a0c', 0.8)
        add_ellipsoid(mb, (0.06, -D / 2 - 0.10 * g, 0.012), (0.13 * g, 0.09 * g, 0.018), dark,
                      segs=14, rings=8, noise=0.15, rng=rng)
        for i in range(int(8 + 10 * p)):
            cx = rng.uniform(-0.16, 0.20) * g
            cy = -D / 2 - rng.uniform(0.04, 0.17) * g
            yaw = rng.uniform(0, TAU)
            add_cylinder(mb, (cx, cy, 0.004 + 0.02 * rng.random()), (cx, cy, 0.012 + 0.02 * rng.random()),
                         0.026 * g, 0.026 * g, gold[rng.randrange(len(gold))], segs=14)


# ---------------------------------------------------------------------------
# Dead pumpkin: shrivelled ribbed husk with cracks
# ---------------------------------------------------------------------------

def build_dead_pumpkin(mb, p, variant):
    rng = random.Random(1150 + variant * 13)
    mats = [mb.mat(h, 0.82) for h in ('#4f3d22', '#6e562e', '#8a6f3c', '#a8905a')]
    stem_mat = mb.mat('#4a3d24', 0.88)
    g = 0.30 + 0.70 * (p ** 0.8)
    ribs = 13
    phase = 0.4 + variant * 0.3
    rs, hs = 0.40 * g, 0.52 * g

    def radial(th, z, r):
        v = 1.0 + 0.16 * math.cos(ribs * th + phase) * (0.45 + 0.55 * math.sin(math.pi * min(1.0, z / max(hs, 1e-4) * 0.9 + 0.05)))
        return v

    def face_mat(fx, fy, fz):
        ribv = math.cos(ribs * math.atan2(fy, fx) + phase)
        if ribv < -0.25:
            return mats[0]
        if ribv > 0.55:
            return mats[3]
        return mats[1] if ribv > 0.1 else mats[2]

    prof_pts = [(0.02, 0.004), (0.36, 0.02), (0.68, 0.07), (0.90, 0.17), (0.99, 0.28),
                (0.93, 0.38), (0.72, 0.46), (0.42, 0.50), (0.14, 0.52), (0.02, 0.525)]
    prof = [(r * rs, z * hs) for r, z in prof_pts]
    add_lathe(mb, prof, face_mat, segs=80, center=(0.0, 0.0, 0.02), radial=radial, cap=True,
              wobble=0.05, rng=rng)
    # Sunken dimples where the flesh collapsed.
    for _ in range(5):
        a = rng.uniform(0, TAU)
        add_ellipsoid(mb, (math.cos(a) * rs * 0.72, math.sin(a) * rs * 0.72, hs * rng.uniform(0.35, 0.6)),
                      (0.05 * g, 0.05 * g, 0.028 * g), mats[0], segs=10, rings=6)
    # Withered bent stem.
    lathe_path(mb, [(0.0, 0.0, 0.02 + hs * 0.48), (0.03 * g, 0.01, 0.02 + hs * 0.60),
                    (0.085 * g, 0.02, 0.02 + hs * 0.66)],
               [0.045 * g + 0.006, 0.032 * g + 0.004, 0.016 * g + 0.002],
               stem_mat, segs=16, ribs=6, rib_amp=0.28)
    # Cracks arcing over the surface.
    crack = mb.mat('#2b2010', 0.9)
    for ci in range(3):
        a0 = rng.uniform(0, TAU)
        pts = []
        for k in range(6):
            t = k / 5.0
            zz = hs * (0.15 + 0.7 * t)
            pr = rs * (0.55 + 0.45 * math.sin(math.pi * min(1.0, t * 1.15)))
            aa = a0 + 0.5 * t
            pts.append((math.cos(aa) * pr * 1.005, math.sin(aa) * pr * 1.005, 0.02 + zz))
        lathe_path(mb, pts, 0.006 * g + 0.002, crack, segs=6)
    # One shrivelled brown leaf at the base.
    dry = [mb.mat(h, 0.85) for h in ('#7a5c2c', '#97743a')]
    yaw = rng.uniform(0, TAU)
    add_leaf(mb, (math.cos(yaw) * 0.18, math.sin(yaw) * 0.18, 0.03), yaw + 1.2,
             rng.uniform(0.15, 0.4), 0.30 * g, 0.22 * g, dry[rng.randrange(2)],
             arch=0.06, fold=0.5, droop=0.5, roll=rng.uniform(-0.5, 0.5))


PLANT_DEFS = [
    ('grass', build_grass, 2),
    ('carrot', build_carrot, 2),
    ('pumpkin', build_pumpkin, 2),
    ('sunflower', build_sunflower, 2),
    ('bush', build_bush, 2),
    ('tree', build_tree, 2),
    ('cactus', build_cactus, 2),
    ('hedge', build_hedge, 1),
    ('treasure', build_treasure, 1),
    ('dead_pumpkin', build_dead_pumpkin, 1),
]


# ---------------------------------------------------------------------------
# Decorative farm props (baked to props.webp, drawn by drawProp3D)
# ---------------------------------------------------------------------------

def add_torus(mb, center, radius, tube, mat, axis='Z', segs=26, rings=11):
    """Torus via ring sweep; ``axis`` is the ring normal ('X'/'Y'/'Z')."""
    A = {'X': Vector((1, 0, 0)), 'Y': Vector((0, 1, 0)), 'Z': Vector((0, 0, 1))}[axis]
    ref = Vector((0, 0, 1)) if abs(A.z) < 0.9 else Vector((1, 0, 0))
    u = A.cross(ref).normalized()
    v = A.cross(u).normalized()
    C = Vector(center)
    verts = []
    faces = []
    for i in range(segs):
        th = TAU * i / segs
        radial = u * math.cos(th) + v * math.sin(th)
        ring_c = C + radial * radius
        for j in range(rings):
            ph = TAU * j / rings
            verts.append(tuple(ring_c + radial * (math.cos(ph) * tube) + A * (math.sin(ph) * tube)))
    for i in range(segs):
        i2 = (i + 1) % segs
        for j in range(rings):
            j2 = (j + 1) % rings
            a = i * rings + j
            b = i2 * rings + j
            c = i2 * rings + j2
            d = i * rings + j2
            faces.append((a, b, c, d))
    mb.add(verts, faces, mat, True)


def _wood(mb, seed=0):
    return [mb.mat(h, 0.66) for h in ('#5b3a1c', '#77512a', '#8f6535', '#a87c44')]


def prop_haybale(mb, p, variant):
    straws = [mb.mat(h, 0.78) for h in ('#b98a34', '#d3a844', '#e8c05e', '#f4d67e')]
    twine = mb.mat('#8a6a30', 0.85)
    rng = random.Random(41)
    # Lying round bale: cylinder along X with domed caps + twine rings.
    add_cylinder(mb, (-0.34, 0, 0.30), (0.34, 0, 0.30), 0.30, 0.30, straws[1], segs=28)
    for sx in (-1, 1):
        add_ellipsoid(mb, (sx * 0.34, 0, 0.30), (0.05, 0.30, 0.30), straws[2], segs=20, rings=12)
    for bx in (-0.20, 0.0, 0.20):
        add_torus(mb, (bx, 0, 0.30), 0.305, 0.012, twine, axis='X', segs=30, rings=7)
    # Loose straw puffs on top.
    for _ in range(10):
        a = rng.uniform(-0.3, 0.3)
        add_ellipsoid(mb, (rng.uniform(-0.3, 0.3), rng.uniform(-0.18, 0.18), 0.56 + rng.uniform(0, 0.05)),
                      (rng.uniform(0.05, 0.10), 0.035, 0.030), straws[rng.randrange(4)],
                      segs=10, rings=6, rot_z=a)
    add_ellipsoid(mb, (0.18, -0.30, 0.03), (0.16, 0.10, 0.035), straws[0], segs=14, rings=8, noise=0.18, rng=rng)


def prop_crate(mb, p, variant):
    woods = _wood(mb)
    # Slatted crate: corner posts + horizontal planks with gaps.
    for sx in (-1, 1):
        for sy in (-1, 1):
            add_box(mb, (sx * 0.26, sy * 0.26, 0.26), (0.055, 0.055, 0.52), woods[3])
    for i in range(3):
        z = 0.10 + i * 0.16
        for sy in (-1, 1):
            add_box(mb, (0, sy * 0.265, z), (0.56, 0.030, 0.11), woods[i % 4])
        for sx in (-1, 1):
            add_box(mb, (sx * 0.265, 0, z), (0.030, 0.56, 0.11), woods[(i + 1) % 4])
    add_box(mb, (0, 0, 0.52), (0.56, 0.56, 0.035), woods[2])
    # Diagonal brace on the front.
    add_box(mb, (0, -0.285, 0.26), (0.62, 0.025, 0.07), woods[3], rot=(0, 0, 0.62))


def prop_barrel(mb, p, variant):
    woods = _wood(mb)
    iron = mb.mat('#3d3a36', 0.42, metallic=0.85)
    prof = [(0.001, 0.0), (0.24, 0.01), (0.30, 0.10), (0.325, 0.28), (0.30, 0.46), (0.24, 0.55), (0.001, 0.56)]
    def face_mat(fx, fy, fz):
        ang = math.atan2(fy, fx)
        stave = 0.5 + 0.5 * math.cos(14 * ang)
        return woods[1] if stave > 0.55 else woods[0]
    add_lathe(mb, prof, face_mat, segs=44, center=(0, 0, 0))
    for (z, r) in ((0.12, 0.315), (0.38, 0.325)):
        add_torus(mb, (0, 0, z), r, 0.014, iron, segs=36, rings=8)


def prop_scarecrow(mb, p, variant):
    woods = _wood(mb)
    straws = [mb.mat(h, 0.8) for h in ('#c39a3e', '#dcb556', '#eed084')]
    cloth = [mb.mat(h, 0.8) for h in ('#7a4a26', '#96603a')]
    burlap = mb.mat('#b08c58', 0.9)
    add_cylinder(mb, (0, 0, -0.02), (0, 0, 1.05), 0.035, 0.028, woods[1], segs=12)
    add_cylinder(mb, (-0.42, 0, 0.82), (0.42, 0, 0.86), 0.022, 0.022, woods[2], segs=10)
    # Shirt body: flared lathe from shoulders to waist, arms as sleeves.
    prof = [(0.02, 0.0), (0.20, 0.0), (0.17, 0.10), (0.13, 0.34), (0.20, 0.52), (0.16, 0.62), (0.02, 0.64)]
    add_lathe(mb, prof, cloth[0], segs=24, center=(0, 0, 0.30))
    for sx in (-1, 1):
        lathe_path(mb, [(sx * 0.08, 0, 0.86), (sx * 0.30, 0, 0.85), (sx * 0.44, 0, 0.84)],
                   [0.055, 0.045, 0.030], cloth[1], segs=12)
        # Straw hands bursting from the cuffs.
        for k in range(5):
            a = k * TAU / 5 + sx
            add_blade(mb, (sx * 0.44, 0, 0.84), 0.10, 0.05, 0.014, a, 0.8, 0.5,
                      straws[k % 3], segs=4, fold=0.3)
    # Head + hat.
    add_ellipsoid(mb, (0, 0, 1.06), (0.13, 0.12, 0.14), burlap, segs=18, rings=12, noise=0.05,
                  rng=random.Random(7))
    add_cylinder(mb, (0, 0, 1.17), (0, 0, 1.20), 0.24, 0.24, straws[1], segs=22)
    add_lathe(mb, [(0.001, 0.0), (0.13, 0.01), (0.115, 0.10), (0.07, 0.17), (0.001, 0.19)],
              straws[2], segs=22, center=(0, 0, 1.18))
    # Straw spilling at the waist and neck.
    for k in range(8):
        a = k * TAU / 8
        add_blade(mb, (math.cos(a) * 0.15, math.sin(a) * 0.15, 0.34), 0.16, 0.06, 0.016,
                  a + math.pi / 2, 0.7, 0.4, straws[k % 3], segs=4, fold=0.3)


def prop_well(mb, p, variant):
    woods = _wood(mb)
    stone = [mb.mat(h, 0.85) for h in ('#6e6a63', '#87837a', '#9d998e')]
    dark = mb.mat('#141a18', 0.6)
    # Stone ring wall (lathe with bumped profile).
    prof = [(0.30, 0.0), (0.33, 0.05), (0.315, 0.18), (0.335, 0.30), (0.32, 0.42), (0.30, 0.46)]
    add_lathe(mb, prof, stone[1], segs=26, center=(0, 0, 0), wobble=0.03, rng=random.Random(5))
    add_cylinder(mb, (0, 0, 0.30), (0, 0, 0.44), 0.26, 0.26, dark, segs=26)
    # Posts, crank roller and little pitched roof.
    for sx in (-1, 1):
        add_box(mb, (sx * 0.30, 0, 0.74), (0.05, 0.05, 0.60), woods[1])
    add_cylinder(mb, (-0.34, 0, 0.80), (0.34, 0, 0.80), 0.035, 0.035, woods[2], segs=12)
    add_cylinder(mb, (0.34, 0, 0.80), (0.44, 0, 0.80), 0.016, 0.016, woods[3], segs=8)
    add_box(mb, (0.47, 0, 0.74), (0.025, 0.025, 0.12), woods[3])
    roof = mb.mat('#7a4a30', 0.7)
    for sy in (-1, 1):
        add_box(mb, (0, sy * 0.17, 1.06), (0.80, 0.40, 0.035), roof, rot=(-sy * 0.85, 0, 0))
    # Rope + bucket.
    add_cylinder(mb, (0, 0, 0.80), (0, 0, 0.52), 0.008, 0.008, mb.mat('#9a7c4c', 0.85), segs=6)
    add_lathe(mb, [(0.001, 0.0), (0.075, 0.005), (0.09, 0.10), (0.085, 0.13)], woods[2], segs=18,
              center=(0, 0, 0.38))


def prop_cart(mb, p, variant):
    woods = _wood(mb)
    iron = mb.mat('#3d3a36', 0.42, metallic=0.85)
    straws = [mb.mat(h, 0.8) for h in ('#c39a3e', '#dcb556', '#eed084')]
    rng = random.Random(23)
    # Bed of planks with side rails.
    for i in range(4):
        add_box(mb, (-0.27 + i * 0.18, 0, 0.42), (0.15, 0.62, 0.035), woods[i % 4])
    for sy in (-1, 1):
        add_box(mb, (0, sy * 0.30, 0.52), (0.76, 0.035, 0.16), woods[2])
        add_box(mb, (0, sy * 0.30, 0.72), (0.76, 0.030, 0.045), woods[3])
    for sx in (-1, 1):
        add_box(mb, (sx * 0.36, 0, 0.55), (0.035, 0.62, 0.22), woods[1])
        for sy in (-1, 1):
            add_box(mb, (sx * 0.36, sy * 0.30, 0.60), (0.04, 0.04, 0.38), woods[3])
    # Wheels: tyre torus, hub and spokes, both sides.
    for sy in (-1, 1):
        cy = sy * 0.36
        add_torus(mb, (0, cy, 0.34), 0.30, 0.035, woods[0], axis='Y', segs=30, rings=9)
        add_cylinder(mb, (0, cy - 0.05, 0.34), (0, cy + 0.05, 0.34), 0.055, 0.055, woods[2], segs=12)
        for k in range(6):
            a = TAU * k / 6
            add_cylinder(mb, (0, cy, 0.34), (math.cos(a) * 0.29, cy, 0.34 + math.sin(a) * 0.29),
                         0.016, 0.013, woods[3], segs=7)
    # Axle + shafts resting forward.
    add_cylinder(mb, (0, -0.38, 0.34), (0, 0.38, 0.34), 0.028, 0.028, iron, segs=10)
    for sy in (-1, 1):
        lathe_path(mb, [(0.30, sy * 0.22, 0.42), (0.55, sy * 0.26, 0.30), (0.78, sy * 0.28, 0.16)],
                   [0.026, 0.022, 0.018], woods[1], segs=10)
    # Hay load.
    add_ellipsoid(mb, (0, 0, 0.62), (0.34, 0.26, 0.20), straws[1], segs=20, rings=12,
                  noise=0.14, rng=rng)
    for _ in range(14):
        add_blade(mb, (rng.uniform(-0.3, 0.3), rng.uniform(-0.2, 0.2), 0.78), 0.12, 0.08, 0.016,
                  rng.uniform(0, TAU), 0.7, 0.4, straws[rng.randrange(3)], segs=4, fold=0.3)


def prop_trough(mb, p, variant):
    woods = _wood(mb)
    add_box(mb, (0, 0, 0.16), (0.72, 0.34, 0.05), woods[0])
    for sy in (-1, 1):
        add_box(mb, (0, sy * 0.15, 0.26), (0.72, 0.035, 0.24), woods[1 + (1 if sy > 0 else 0)])
    for sx in (-1, 1):
        add_box(mb, (sx * 0.34, 0, 0.26), (0.035, 0.34, 0.24), woods[2])
        add_box(mb, (sx * 0.28, 0, 0.07), (0.06, 0.26, 0.14), woods[3])
    water = mb.mat('#3d6f8e', 0.12)
    add_box(mb, (0, 0, 0.36), (0.64, 0.26, 0.015), water)


def prop_beehive(mb, p, variant):
    straws = [mb.mat(h, 0.78) for h in ('#b98a34', '#d3a844', '#e8c05e')]
    # Skep: stacked shrinking rings (lathe with ring profile).
    prof = []
    for i in range(9):
        t = i / 8.0
        z = 0.02 + t * 0.46
        r = 0.30 * math.sin(math.pi * (0.12 + 0.78 * t) * 0.62) + 0.004
        r *= 1.0 + 0.05 * math.sin(t * 40.0)
        prof.append((max(0.02, r), z))
    prof.append((0.001, 0.52))
    add_lathe(mb, prof, straws[1], segs=30, center=(0, 0, 0))
    add_ellipsoid(mb, (0, -0.24, 0.10), (0.055, 0.030, 0.040), mb.mat('#2a1a0c', 0.7), segs=12, rings=8)
    add_box(mb, (0, 0, 0.015), (0.62, 0.52, 0.03), _wood(mb)[1])


def prop_signpost(mb, p, variant):
    woods = _wood(mb)
    add_cylinder(mb, (0, 0, -0.02), (0.015, 0, 0.78), 0.038, 0.030, woods[1], segs=12)
    add_ellipsoid(mb, (0.015, 0, 0.80), (0.045,) * 3, woods[2], segs=12, rings=8, noise=0.2,
                  rng=random.Random(3))
    # Two arrow boards with pointed ends.
    def board(z, yaw, length, mat):
        fwd = Vector((math.sin(yaw), -math.cos(yaw), 0))
        c = Vector((0.01, 0, z)) + fwd * (length * 0.36)
        add_box(mb, tuple(c), (length, 0.035, 0.11), mat, rot=(0, 0, yaw - math.pi / 2))
        tip = Vector((0.01, 0, z)) + fwd * (length * 0.36 + length * 0.50)
        add_cylinder(mb, tuple(tip - fwd * 0.03), tuple(tip + fwd * 0.06), 0.055, 0.001, mat, segs=4)
    board(0.68, 0.7, 0.52, woods[2])
    board(0.50, 0.7 + math.pi, 0.44, woods[3])


def prop_flowers(mb, p, variant):
    rng = random.Random(61 + variant)
    greens = [mb.mat(h, 0.68) for h in GREENS_LEAF]
    cols = [mb.mat(h, 0.45) for h in ('#f2f0e4', '#f7c948', '#f2a0b5', '#c9b8f0', '#f28c4a')]
    add_ellipsoid(mb, (0, 0, 0.03), (0.30, 0.24, 0.07), mb.mat('#3d5c1a', 0.75), segs=18, rings=10,
                  noise=0.12, rng=rng)
    for _ in range(26):
        a = rng.uniform(0, TAU)
        r = rng.uniform(0.02, 0.26)
        bx, by = math.cos(a) * r, math.sin(a) * r * 0.8
        h = rng.uniform(0.10, 0.24)
        add_blade(mb, (bx, by, 0.02), h, 0.07, 0.020, rng.uniform(0, TAU), 0.5, 0.3,
                  greens[rng.randrange(len(greens))], segs=5, fold=0.3)
        if rng.random() < 0.55:
            add_ellipsoid(mb, (bx, by - 0.02, h + 0.03), (0.030, 0.030, 0.024),
                          cols[rng.randrange(len(cols))], segs=10, rings=7)


def prop_mushrooms(mb, p, variant):
    stem = mb.mat('#e8dcc4', 0.7)
    caps = [mb.mat(h, 0.45) for h in ('#b8452a', '#d4633a', '#8f6b4a')]
    spots = mb.mat('#f4ead2', 0.6)
    rng = random.Random(71)
    for (cx, cy, s) in ((0.0, 0.0, 1.0), (0.16, -0.08, 0.62), (-0.14, -0.05, 0.45)):
        H = 0.26 * s
        lathe_path(mb, [(cx, cy, 0.0), (cx + 0.01, cy, H * 0.6), (cx + 0.02, cy, H)],
                   [0.045 * s + 0.008, 0.038 * s + 0.006, 0.055 * s + 0.006], stem, segs=14)
        prof = [(0.001, 0.0), (0.10 * s + 0.01, 0.015), (0.16 * s + 0.01, 0.07 * s), (0.10 * s, 0.13 * s), (0.001, 0.15 * s)]
        add_lathe(mb, prof, caps[rng.randrange(len(caps))], segs=24, center=(cx + 0.02, cy, H))
        for k in range(4):
            a = rng.uniform(0, TAU)
            add_ellipsoid(mb, (cx + 0.02 + math.cos(a) * 0.09 * s, cy + math.sin(a) * 0.09 * s, H + 0.10 * s),
                          (0.018 * s + 0.004,) * 3, spots, segs=8, rings=5)


def prop_rocks(mb, p, variant):
    stones = [mb.mat(h, 0.85) for h in ('#75716a', '#8d897f', '#a19b8f', '#66625b')]
    rng = random.Random(83)
    for (cx, cy, cz, rx, ry, rz) in ((-0.12, 0.02, 0.10, 0.20, 0.15, 0.13), (0.16, -0.08, 0.07, 0.14, 0.11, 0.09),
                                     (0.02, 0.14, 0.05, 0.10, 0.08, 0.06)):
        add_ellipsoid(mb, (cx, cy, cz), (rx, ry, rz), stones[rng.randrange(len(stones))],
                      segs=15, rings=10, noise=0.26, rng=random.Random(rng.randrange(999)))
    for _ in range(7):
        add_ellipsoid(mb, (rng.uniform(-0.3, 0.3), rng.uniform(-0.2, 0.2), 0.03),
                      (rng.uniform(0.03, 0.06),) * 3, stones[rng.randrange(len(stones))],
                      segs=10, rings=7, noise=0.2, rng=rng)


def prop_pumpkins(mb, p, variant):
    mats = _gourd_mats(mb)
    greens = [mb.mat(h, 0.64) for h in GREENS_LEAF]
    for (cx, cy, s, ph) in ((-0.14, 0.02, 0.85, 0.3), (0.12, -0.06, 1.0, 1.1), (0.02, 0.16, 0.62, 2.0)):
        rs, hs = 0.17 * s, 0.24 * s
        def radial(th, z, r, ph=ph, hs=hs):
            return 1.0 + 0.10 * math.cos(10 * th + ph) * (0.45 + 0.55 * math.sin(math.pi * min(1.0, z / max(hs, 1e-4) * 0.95 + 0.03)))
        prof = [(r * rs, z * hs) for r, z in
                [(0.03, 0.01), (0.55, 0.04), (0.92, 0.18), (1.0, 0.34), (0.86, 0.52), (0.45, 0.62), (0.05, 0.65)]]
        add_lathe(mb, prof, mats[2], segs=44, center=(cx, cy, 0.01), radial=radial, cap=True)
        lathe_path(mb, [(cx, cy, hs * 0.60), (cx + 0.03 * s, cy, hs * 0.72)],
                   [0.030 * s, 0.018 * s], mb.mat('#66591f', 0.78), segs=12, ribs=5, rib_amp=0.2)
    for _ in range(10):
        a = random.Random(_).uniform(0, TAU)
        add_blade(mb, (math.cos(a) * 0.24, math.sin(a) * 0.20, 0.01), 0.09, 0.14, 0.05, a, 0.8, 0.4,
                  greens[1], segs=5, fold=0.3)


def prop_fence(mb, p, variant):
    woods = _wood(mb)
    for i in range(3):
        x = -0.34 + i * 0.34
        add_box(mb, (x, 0, 0.26), (0.07, 0.045, 0.56), woods[i % 4], rot=(0, 0.03 * (i - 1), 0))
        add_lathe(mb, [(0.001, 0.0), (0.05, 0.01), (0.035, 0.07), (0.001, 0.10)], woods[3],
                  segs=12, center=(x, 0, 0.52))
    for z in (0.18, 0.40):
        add_box(mb, (0, -0.035, z), (0.86, 0.030, 0.075), woods[2])
        add_box(mb, (0, 0.035, z + 0.02), (0.86, 0.030, 0.075), woods[1])


def prop_sack(mb, p, variant):
    burlap = [mb.mat(h, 0.85) for h in ('#a8845a', '#bfa06e', '#cdb183')]
    prof = [(0.001, 0.0), (0.20, 0.01), (0.27, 0.10), (0.29, 0.24), (0.24, 0.40), (0.13, 0.52), (0.16, 0.58),
            (0.10, 0.66), (0.05, 0.70), (0.001, 0.72)]
    add_lathe(mb, prof, burlap[1], segs=26, center=(0, 0, 0), wobble=0.03, rng=random.Random(9))
    add_torus(mb, (0, 0, 0.585), 0.135, 0.014, burlap[0], segs=24, rings=8)
    lathe_path(mb, [(0.05, 0.02, 0.62), (0.10, 0.06, 0.70), (0.13, 0.10, 0.64)],
               [0.016, 0.013, 0.008], burlap[2], segs=8)


def prop_pebbles(mb, p, variant):
    stones = [mb.mat(h, 0.85) for h in ('#8d897f', '#a19b8f', '#75716a')]
    rng = random.Random(97)
    for _ in range(16):
        a = rng.uniform(0, TAU)
        r = rng.uniform(0.03, 0.30)
        s = rng.uniform(0.025, 0.065)
        add_ellipsoid(mb, (math.cos(a) * r, math.sin(a) * r * 0.8, s * 0.5), (s, s * 0.8, s * 0.55),
                      stones[rng.randrange(len(stones))], segs=12, rings=8, noise=0.18, rng=rng,
                      rot_z=rng.uniform(0, TAU))


PROP_BUILDERS = [
    ('haybale', prop_haybale), ('crate', prop_crate), ('barrel', prop_barrel),
    ('scarecrow', prop_scarecrow), ('well', prop_well), ('cart', prop_cart),
    ('trough', prop_trough), ('beehive', prop_beehive), ('signpost', prop_signpost),
    ('flowers', prop_flowers), ('mushrooms', prop_mushrooms), ('rocks', prop_rocks),
    ('pumpkins', prop_pumpkins), ('fence', prop_fence), ('sack', prop_sack),
    ('pebbles', prop_pebbles),
]
