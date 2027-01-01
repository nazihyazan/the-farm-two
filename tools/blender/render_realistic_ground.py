#!/usr/bin/env python3
"""Re-bake the field ground textures with dense real geometry.

Successor to ``render_field_textures.py`` for the grass and soil tiles:
instead of a mottled texture plane with a few dozen tufts, each 512px
tile render now scatters ~2,400 individual modelled grass blades (plus
tuft clusters, clover, flowers and pebbles) over the ground, and the
soil tiles get deeper furrows, more clods and grass tufts creeping in
from the tile edges. Seasonal palettes, tile layout (2x2 atlas of four
512px renders), camera and output filenames are unchanged, so the
Canvas 2D renderer and the seasonal pixel contract keep working.
Rim and wall tiles are delegated to ``render_field_textures``.

Usage (Blender 4.x with Pillow in its Python):
  blender -b --python tools/blender/render_realistic_ground.py -- \
      --out web/src/assets/field3d
"""

import argparse
import math
import os
import random
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import render_field_textures as base  # noqa: E402

SEASONS = base.SEASONS
SEASON_ORDER = base.SEASON_ORDER


# ---------------------------------------------------------------------------
# Grass tiles: dense modelled blades over the mottled ground
# ---------------------------------------------------------------------------

def build_grass(season_name, variant, render_path, samples):
    pal = SEASONS[season_name]
    seed = 1000 + variant * 131 + SEASON_ORDER.index(season_name) * 37
    rng = random.Random(seed)
    base.reset_scene(512, 512, samples)
    base.add_ortho_camera((0, 0, 8), (0, 0, 0), 4.0, 512, 512)
    base.add_sun((0.48, -0.5, -0.82), energy=pal['sun_energy'], angle_deg=4.0, color=pal['sun'])

    gh = base.grass_height(seed)
    ground_mat = base.make_mottled(
        'GrassGround', pal['grass_ground'], scale=1.15, detail=5.0, bump=0.38, roughness=0.95,
    )
    base.grid_object('GrassGround', -2.0, 2.0, -2.0, 2.0, 30, 30, gh, ground_mat)

    blade_mats = [base.make_matte(f'Blade{i}', c, 0.82) for i, c in enumerate(pal['grass_blades'])]
    blades = base.Accum()
    winter = season_name == 'winter'
    templates = [base.BLADE_TALL, base.BLADE_MID, base.BLADE_MID, base.BLADE_LOW]

    def add_blade(cx, cy, tpl, sc_lo=0.45, sc_hi=1.05):
        sc = rng.uniform(sc_lo, sc_hi)
        m = base.transform(
            (cx, cy, gh(cx, cy) - 0.004),
            (rng.uniform(-0.34, 0.34), rng.uniform(-0.52, 0.24), rng.uniform(0, math.tau)),
            (sc, sc, sc),
        )
        blades.add(tpl, m, rng.randrange(len(blade_mats)))

    if winter:
        # Sparse dry stalks poking through the snow ground.
        for _ in range(620):
            add_blade(rng.uniform(-1.92, 1.92), rng.uniform(-1.92, 1.92), base.BLADE_STALK, 0.5, 1.0)
    else:
        # Dense individual blades carpeting the tile.
        for _ in range(2400):
            add_blade(rng.uniform(-1.95, 1.95), rng.uniform(-1.95, 1.95),
                      templates[rng.randrange(len(templates))])
        # Taller tuft clusters for clumping variation.
        for _ in range(54):
            cx = rng.uniform(-1.8, 1.8)
            cy = rng.uniform(-1.8, 1.8)
            for _k in range(rng.randint(5, 8)):
                add_blade(cx + rng.uniform(-0.09, 0.09), cy + rng.uniform(-0.09, 0.09),
                          templates[rng.randrange(len(templates))], 0.7, 1.15)
    blades.build('GrassBlades', blade_mats)

    # Clover patches (skipped in winter).
    if pal['clover']:
        clover = base.Accum()
        clover_mats = [base.make_matte(f'Clover{i}', c, 0.86) for i, c in enumerate(pal['clover'])]
        clusters = 8 if season_name in ('spring', 'summer') else 5
        for _ in range(clusters):
            cx = rng.uniform(-1.65, 1.65)
            cy = rng.uniform(-1.65, 1.65)
            for _k in range(rng.randint(4, 6)):
                px = cx + rng.uniform(-0.36, 0.36)
                py = cy + rng.uniform(-0.36, 0.36)
                base_rot = rng.uniform(0, math.tau)
                size = rng.uniform(0.085, 0.13)
                for i in range(3):
                    a = base_rot + i * math.tau / 3
                    lx = px + math.cos(a) * size * 0.72
                    ly = py + math.sin(a) * size * 0.72
                    m = base.transform(
                        (lx, ly, gh(lx, ly) + 0.012),
                        (rng.uniform(-0.1, 0.1), rng.uniform(-0.14, -0.03), a + math.pi / 2),
                        (size, size * 0.88, size * 0.95),
                    )
                    clover.add(base.DISC_FINE, m, rng.randrange(len(clover_mats)))
        clover.build('Clover', clover_mats)

    # Flowers.
    if pal['flowers']:
        flowers = base.Accum()
        flower_mats = []
        for pi, group in enumerate(pal['flowers']):
            for ci, col in enumerate(group):
                flower_mats.append(base.make_matte(f'Petal{pi}_{ci}', col, 0.78))
        center_mat = base.make_matte('FlowerCenter', pal['flower_center'], 0.75)
        flower_mats.append(center_mat)
        center_index = len(flower_mats) - 1
        count = 9 if season_name in ('spring', 'summer') else 4
        for _ in range(count):
            px = rng.uniform(-1.62, 1.62)
            py = rng.uniform(-1.62, 1.62)
            group_i = rng.randrange(len(pal['flowers']))
            group_size = 3
            group_base = group_i * group_size
            size = rng.uniform(0.10, 0.145)
            base_rot = rng.uniform(0, math.tau)
            z = gh(px, py) + 0.02
            for i in range(5):
                a = base_rot + i * math.tau / 5
                fx = px + math.cos(a) * size * 0.64
                fy = py + math.sin(a) * size * 0.64
                petal_mat = group_base + (0 if i % 2 == 0 else 1)
                m = base.transform(
                    (fx, fy, z + (0.012 if i % 2 == 0 else 0.0)),
                    (0.1, rng.uniform(-0.2, -0.05), a + math.pi / 2),
                    (size * 0.64, size * 0.44, size * 0.58),
                )
                flowers.add(base.DISC_FINE, m, petal_mat)
            m = base.transform((px, py, z + 0.03), (0, 0, base_rot), (size * 0.29, size * 0.29, size * 0.45))
            flowers.add(base.DISC_FINE, m, center_index)
        flowers.build('Flowers', flower_mats)

    # Pebbles.
    rocks = base.Accum()
    rock_mats = [base.make_matte(f'Rock{i}', c, 0.9) for i, c in enumerate(pal['stones'])]
    for _ in range(rng.randint(5, 8)):
        px = rng.uniform(-1.7, 1.7)
        py = rng.uniform(-1.7, 1.7)
        sc = rng.uniform(0.07, 0.13)
        m = base.transform(
            (px, py, gh(px, py) + sc * 0.25),
            (rng.uniform(0, 3), rng.uniform(0, 3), rng.uniform(0, 3)),
            (sc * rng.uniform(0.8, 1.25), sc * rng.uniform(0.75, 1.15), sc * rng.uniform(0.45, 0.72)),
        )
        rocks.add(base.ICO, m, rng.randrange(len(rock_mats)))
    rocks.build('Pebbles', rock_mats)

    # Autumn fallen leaves.
    if pal['leaves']:
        leaves = base.Accum()
        leaf_mats = [base.make_matte(f'Leaf{i}', c, 0.82) for i, c in enumerate(pal['leaves'])]
        for _ in range(rng.randint(22, 30)):
            px = rng.uniform(-1.82, 1.82)
            py = rng.uniform(-1.82, 1.82)
            size = rng.uniform(0.09, 0.15)
            m = base.transform(
                (px, py, gh(px, py) + 0.014),
                (rng.uniform(-0.08, 0.08), rng.uniform(-0.08, 0.08), rng.uniform(0, math.tau)),
                (size, size * 0.58, size * 0.55),
            )
            leaves.add(base.DISC, m, rng.randrange(len(leaf_mats)))
        leaves.build('FallenLeaves', leaf_mats)

    # Winter snow drifts.
    if pal['snow']:
        snow = base.Accum()
        snow_mats = [base.make_matte(f'Snow{i}', c, 0.92) for i, c in enumerate(pal['snow'])]
        for _ in range(11):
            px = rng.uniform(-1.75, 1.75)
            py = rng.uniform(-1.75, 1.75)
            sx = rng.uniform(0.26, 0.5)
            sy = rng.uniform(0.2, 0.38)
            m = base.transform(
                (px, py, gh(px, py) + 0.01),
                (0, 0, rng.uniform(0, math.tau)),
                (sx, sy, rng.uniform(0.05, 0.085)),
            )
            snow.add(base.DISC, m, rng.randrange(len(snow_mats)))
        snow.build('SnowDrifts', snow_mats)

    base.render_to(render_path)


# ---------------------------------------------------------------------------
# Soil tiles: deeper furrows, more clods, grass creeping in from the edges
# ---------------------------------------------------------------------------

def build_soil(season_name, variant, render_path, samples):
    pal = SEASONS[season_name]
    seed = 2000 + variant * 149 + SEASON_ORDER.index(season_name) * 41
    rng = random.Random(seed)
    base.reset_scene(512, 512, samples)
    base.add_ortho_camera((0, 0, 8), (0, 0, 0), 4.0, 512, 512)
    base.add_sun((0.48, -0.5, -0.82), energy=pal['sun_energy'], angle_deg=4.0, color=pal['sun'])

    ridges = 5
    amplitude = 0.19
    cols = 25
    phases = [rng.uniform(0, math.tau) for _ in range(ridges * 4 + 1)]
    rows = []
    for k in range(ridges):
        for r in range(4):
            frac = base.RIDGE_ROWS[r]
            row = []
            for ci in range(cols):
                x = -2.0 + 4.0 * ci / (cols - 1)
                base_y = -2.0 + (k + frac) * 4.0 / ridges
                meander = 0.035 * math.sin(x * 1.45 + phases[k * 4 + r]) if not (k == 0 and r == 0) else 0.0
                y = max(-2.0, min(2.0, base_y + meander))
                z = amplitude * base.RIDGE_PROFILE[r] * (0.9 + 0.18 * math.sin(x * 0.9 + phases[k * 4 + r] * 1.7))
                z += (rng.random() - 0.5) * 0.018
                row.append((x, y, z))
            rows.append(row)
    last_row = []
    for ci in range(cols):
        x = -2.0 + 4.0 * ci / (cols - 1)
        last_row.append((x, 2.0, (rng.random() - 0.5) * 0.012))
    rows.append(last_row)

    soil_mats = [base.make_matte(f'Soil{i}', c, 0.93) for i, c in enumerate(pal['soil'])]
    verts = [pt for row in rows for pt in row]
    faces = []
    face_mats = []
    for ri in range(len(rows) - 1):
        r_in_ridge = ri % 4
        for ci in range(cols - 1):
            a = ri * cols + ci
            b = a + 1
            c = a + cols
            d = c + 1
            faces.append((a, b, d, c))
            if r_in_ridge == 0:
                mi = 1 if rng.random() < 0.55 else 0
            elif r_in_ridge == 1:
                mi = 3 if rng.random() < 0.45 else 2
            elif r_in_ridge == 2:
                mi = 4 if rng.random() < 0.45 else 3
            else:
                mi = 1 if rng.random() < 0.6 else 0
            face_mats.append(min(mi, len(soil_mats) - 1))
    surf = base.link_mesh('SoilSurface', verts, faces, soil_mats, face_mats)
    for pol in surf.data.polygons:
        pol.use_smooth = True

    # Clods and embedded stones.
    clod = base.Accum()
    clod_mats = [base.make_matte(f'Clod{i}', c, 0.9) for i, c in enumerate(pal['soil_clods'])]
    stone_mats = [base.make_matte(f'SoilStone{i}', c, 0.88) for i, c in enumerate(pal['soil_stones'])]
    for _ in range(44):
        px = rng.uniform(-1.88, 1.88)
        py = rng.uniform(-1.88, 1.88)
        z = base.ridge_height_at(py, ridges, amplitude) * rng.uniform(0.82, 1.02)
        sc = rng.uniform(0.045, 0.105)
        if rng.random() < 0.22:
            m = base.transform(
                (px, py, z + sc * 0.16),
                (rng.uniform(0, 3), rng.uniform(0, 3), rng.uniform(0, 3)),
                (sc * 1.05, sc * 0.9, sc * 0.55),
            )
            clod.add(base.ICO, m, len(clod_mats) + rng.randrange(len(stone_mats)))
        else:
            m = base.transform(
                (px, py, z + sc * 0.2),
                (rng.uniform(0, 3), rng.uniform(0, 3), rng.uniform(0, 3)),
                (sc * rng.uniform(0.9, 1.35), sc * rng.uniform(0.75, 1.1), sc * rng.uniform(0.5, 0.8)),
            )
            clod.add(base.ICO, m, rng.randrange(len(clod_mats)))
    clod.build('SoilClods', clod_mats + stone_mats)

    # Grass tufts creeping in from the tile edges (dry stalks in winter).
    tufts = base.Accum()
    tuft_mats = [base.make_matte(f'EdgeGrass{i}', c, 0.82) for i, c in enumerate(pal['grass_blades'])]
    winter = season_name == 'winter'
    n_edge = 70 if winter else 130
    tpl_choices = [base.BLADE_STALK] if winter else [base.BLADE_MID, base.BLADE_LOW, base.BLADE_MID]
    for _ in range(n_edge):
        side = rng.randrange(4)
        t = rng.uniform(-1.85, 1.85)
        inset = rng.uniform(0.0, 0.30)
        if side == 0:
            px, py = t, -1.92 + inset
        elif side == 1:
            px, py = t, 1.92 - inset
        elif side == 2:
            px, py = -1.92 + inset, t
        else:
            px, py = 1.92 - inset, t
        z = base.ridge_height_at(py, ridges, amplitude) * 0.92
        sc = rng.uniform(0.5, 0.95)
        m = base.transform(
            (px, py, z),
            (rng.uniform(-0.3, 0.3), rng.uniform(-0.4, 0.2), rng.uniform(0, math.tau)),
            (sc, sc, sc),
        )
        tufts.add(tpl_choices[rng.randrange(len(tpl_choices))], m, rng.randrange(len(tuft_mats)))
    tufts.build('EdgeGrass', tuft_mats)

    # Interior grass patches sitting in the furrows (sandy-soil-with-grass look).
    patches = base.Accum()
    for _ in range(9):
        cx = rng.uniform(-1.7, 1.7)
        cy = rng.uniform(-1.7, 1.7)
        for _k in range(rng.randint(7, 11)):
            px = cx + rng.uniform(-0.30, 0.30)
            py = cy + rng.uniform(-0.22, 0.22)
            if abs(px) > 1.92 or abs(py) > 1.92:
                continue
            z = base.ridge_height_at(py, ridges, amplitude) * 0.9
            sc = rng.uniform(0.45, 0.85)
            m = base.transform(
                (px, py, z),
                (rng.uniform(-0.3, 0.3), rng.uniform(-0.4, 0.2), rng.uniform(0, math.tau)),
                (sc, sc, sc),
            )
            patches.add(tpl_choices[rng.randrange(len(tpl_choices))], m, rng.randrange(len(tuft_mats)))
    patches.build('SoilGrassPatches', tuft_mats)

    # Seasonal dressing (same as the original soil builder).
    if pal['leaves']:
        leaves = base.Accum()
        leaf_mats = [base.make_matte(f'SoilLeaf{i}', c, 0.82) for i, c in enumerate(pal['leaves'])]
        for _ in range(rng.randint(18, 26)):
            px = rng.uniform(-1.82, 1.82)
            py = rng.uniform(-1.82, 1.82)
            z = base.ridge_height_at(py, ridges, amplitude) + 0.02
            size = rng.uniform(0.085, 0.13)
            m = base.transform(
                (px, py, z),
                (rng.uniform(-0.15, 0.15), rng.uniform(-0.22, -0.04), rng.uniform(0, math.tau)),
                (size, size * 0.58, size * 0.5),
            )
            leaves.add(base.DISC, m, rng.randrange(len(leaf_mats)))
        leaves.build('SoilLeaves', leaf_mats)

    if pal['sprout']:
        sprouts = base.Accum()
        sprout_mats = [base.make_matte(f'Sprout{i}', c, 0.82) for i, c in enumerate(pal['sprout'])]
        for _ in range(rng.randint(14, 20)):
            px = rng.uniform(-1.8, 1.8)
            py = rng.uniform(-1.8, 1.8)
            z = base.ridge_height_at(py, ridges, amplitude) - 0.005
            sc = rng.uniform(0.32, 0.52)
            for k in range(2):
                m = base.transform(
                    (px + rng.uniform(-0.03, 0.03), py + rng.uniform(-0.03, 0.03), z),
                    (rng.uniform(-0.15, 0.15), rng.uniform(-0.3, 0.1), rng.uniform(0, math.tau)),
                    (sc, sc, sc),
                )
                sprouts.add(base.BLADE_MID if k == 0 else base.BLADE_LOW, m, rng.randrange(len(sprout_mats)))
        sprouts.build('SoilSprouts', sprout_mats)

    if pal['snow']:
        snow = base.Accum()
        snow_mats = [base.make_matte(f'SoilSnow{i}', c, 0.93) for i, c in enumerate(pal['snow'])]
        for k in range(ridges + 1):
            groove_y = -2.0 + k * 4.0 / ridges
            if k == ridges:
                groove_y = 1.94
            if k == 0:
                groove_y = -1.94
            for _ in range(rng.randint(2, 3)):
                px = rng.uniform(-1.7, 1.7)
                py = max(-1.9, min(1.9, groove_y + rng.uniform(-0.055, 0.055)))
                m = base.transform(
                    (px, py, 0.013),
                    (0, 0, rng.uniform(-0.18, 0.18)),
                    (rng.uniform(0.24, 0.46), rng.uniform(0.075, 0.12), rng.uniform(0.045, 0.07)),
                )
                snow.add(base.DISC, m, rng.randrange(len(snow_mats)))
        for _ in range(7):
            px = rng.uniform(-1.75, 1.75)
            py = rng.uniform(-1.8, 1.8)
            z = base.ridge_height_at(py, ridges, amplitude) * 0.94
            m = base.transform(
                (px, py, z),
                (0, 0, rng.uniform(0, math.tau)),
                (rng.uniform(0.14, 0.26), rng.uniform(0.09, 0.15), rng.uniform(0.03, 0.05)),
            )
            snow.add(base.DISC, m, rng.randrange(len(snow_mats)))
        snow.build('SoilSnow', snow_mats)

    base.render_to(render_path)


# ---------------------------------------------------------------------------

def main():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default='web/src/assets/field3d')
    ap.add_argument('--tmp', default='/tmp/opencode/real_ground/renders')
    ap.add_argument('--seasons', default=','.join(SEASON_ORDER))
    ap.add_argument('--kinds', default='grass,soil,rim,wall')
    ap.add_argument('--variants', type=int, default=4)
    ap.add_argument('--samples', type=int, default=40)
    ap.add_argument('--quality', type=int, default=90)
    args = ap.parse_args(argv)
    base.SAMPLES = args.samples

    out_dir = os.path.abspath(args.out)
    tmp_dir = os.path.abspath(args.tmp)
    os.makedirs(out_dir, exist_ok=True)
    os.makedirs(tmp_dir, exist_ok=True)
    seasons = [s.strip() for s in args.seasons.split(',') if s.strip()]
    kinds = [k.strip() for k in args.kinds.split(',') if k.strip()]

    for season in seasons:
        for kind in kinds:
            if kind in ('grass', 'soil'):
                tiles = []
                for variant in range(args.variants):
                    path = os.path.join(tmp_dir, f'{kind}_{season}_{variant}.png')
                    if kind == 'grass':
                        build_grass(season, variant, path, args.samples)
                    else:
                        build_soil(season, variant, path, args.samples)
                    tiles.append(path)
                    print(f'rendered {kind}_{season}_{variant}', flush=True)
                base.compose_atlas(tiles, os.path.join(out_dir, f'{kind}_{season}.jpg'), quality=args.quality)
                print(f'wrote {kind}_{season}.jpg', flush=True)
            elif kind == 'rim':
                path = os.path.join(tmp_dir, f'rim_{season}.png')
                base.build_rim(season, 0, path)
                base.save_png(path, os.path.join(out_dir, f'rim_{season}.jpg'), mirror=True, quality=args.quality)
                print(f'wrote rim_{season}.jpg', flush=True)
            elif kind == 'wall':
                path = os.path.join(tmp_dir, f'wall_{season}.png')
                base.build_wall(season, 0, path)
                base.save_png(path, os.path.join(out_dir, f'wall_{season}.jpg'), quality=args.quality)
                print(f'wrote wall_{season}.jpg', flush=True)


if __name__ == '__main__':
    main()
