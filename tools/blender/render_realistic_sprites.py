#!/usr/bin/env python3
"""Bake realistic plant + drone sprites with Blender (Cycles, CPU).

Successor to ``render_sprite_sheets.py``: same atlas layout, cell sizes,
camera and anchors (so the Canvas 2D game renderer keeps working), but the
plants come from ``realistic_models.py`` — real modelled geometry (leaf
cards by the hundred, bark-ribbed trunks, ribbed gourds, seed spirals,
areole bumps, plank-and-iron chest) instead of stylised low-poly shapes,
and every material gains procedural PBR variation (noise-driven base
colour, roughness and bump) plus a touch of subsurface scattering.
Cycles runs at 48 samples (adaptive) instead of 22. The sixteen
decorative props are modelled the same way into ``props.webp``.

The drone is no longer procedural: it is the provided
``blackbird_mk2.glb`` triplecopter (glossy black swept pods, triangular
under-pod truss, white headlamps and blade tips, red belly sensor),
imported, re-materialled as dark gunmetal with a glowing red underside
sensor, and baked at 8 headings x 4 rotor-spin phases, with the new
rotor anchor points written into ``sprite_meta.json``.

Usage (Blender 4.x with Pillow + numpy in its Python):
  blender -b --python tools/blender/render_realistic_sprites.py -- \
      --out web/src/assets/field3d

Flags mirror render_sprite_sheets.py: --only grass,carrot,drone etc.
"""

import argparse
import json
import math
import os
import random
import sys

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import render_sprite_sheets as base  # noqa: E402
import realistic_models as rmodels  # noqa: E402
import sprite_models as models  # noqa: E402

PLANT_DEFS = rmodels.PLANT_DEFS

PLANT_CELL = base.PLANT_CELL
PLANT_COLS = base.PLANT_COLS
PLANT_STAGES = base.PLANT_STAGES
DRONE_CELL = base.DRONE_CELL
DRONE_COLS = base.DRONE_COLS
DRONE_ROWS = base.DRONE_ROWS
DRONE_ELEV = base.DRONE_ELEV
DRONE_ORTHO = 5.6
DRONE_TARGET = (0.0, 0.0, 0.05)
SAMPLES_PLANT = 48
SAMPLES_DRONE = 64


TAU = math.tau


# ---------------------------------------------------------------------------
# Realistic material enrichment
# ---------------------------------------------------------------------------

def enrich_material(mat, seed_scale=7.0):
    """Add procedural colour/roughness/bump variation to a Principled mat."""
    if not mat or not mat.use_nodes:
        return
    nt = mat.node_tree
    bsdf = nt.nodes.get('Principled BSDF')
    if bsdf is None:
        return
    base_col = tuple(bsdf.inputs['Base Color'].default_value)[:3]
    base_rough = bsdf.inputs['Roughness'].default_value
    metallic = bsdf.inputs['Metallic'].default_value

    tex = nt.nodes.new('ShaderNodeTexCoord')
    noise = nt.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = seed_scale
    noise.inputs['Detail'].default_value = 5.0
    noise.inputs['Roughness'].default_value = 0.78
    noise2 = nt.nodes.new('ShaderNodeTexNoise')
    noise2.inputs['Scale'].default_value = seed_scale * 4.5
    noise2.inputs['Detail'].default_value = 4.0
    noise2.inputs['Roughness'].default_value = 0.65

    ramp = nt.nodes.new('ShaderNodeValToRGB')
    dark = tuple(max(0.0, c * 0.55) for c in base_col)
    light = tuple(min(1.0, c * 1.18 + 0.015) for c in base_col)
    ramp.color_ramp.elements[0].position = 0.30
    ramp.color_ramp.elements[0].color = (*dark, 1.0)
    ramp.color_ramp.elements[1].position = 0.70
    ramp.color_ramp.elements[1].color = (*light, 1.0)

    bump = nt.nodes.new('ShaderNodeBump')
    bump.inputs['Strength'].default_value = 0.30
    bump.inputs['Distance'].default_value = 0.010

    rough_map = nt.nodes.new('ShaderNodeMapRange')
    rough_map.inputs['From Min'].default_value = 0.0
    rough_map.inputs['From Max'].default_value = 1.0
    rough_map.inputs['To Min'].default_value = max(0.08, base_rough - 0.22)
    rough_map.inputs['To Max'].default_value = min(1.0, base_rough + 0.14)

    nt.links.new(tex.outputs['Object'], noise.inputs['Vector'])
    nt.links.new(tex.outputs['Object'], noise2.inputs['Vector'])
    nt.links.new(noise.outputs['Fac'], ramp.inputs['Fac'])
    nt.links.new(ramp.outputs['Color'], bsdf.inputs['Base Color'])
    nt.links.new(noise2.outputs['Fac'], bump.inputs['Height'])
    nt.links.new(bump.outputs['Normal'], bsdf.inputs['Normal'])
    nt.links.new(noise.outputs['Fac'], rough_map.inputs['Value'])
    nt.links.new(rough_map.outputs['Result'], bsdf.inputs['Roughness'])

    if metallic < 0.05 and 'Subsurface Weight' in bsdf.inputs:
        bsdf.inputs['Subsurface Weight'].default_value = 0.06
        if 'Subsurface Radius' in bsdf.inputs:
            bsdf.inputs['Subsurface Radius'].default_value = (0.25, 0.18, 0.10)


def enrich_object(obj):
    seen = set()
    for mat in obj.data.materials:
        if mat and mat.name not in seen:
            seen.add(mat.name)
            enrich_material(mat)


# ---------------------------------------------------------------------------
# Plant cells
# ---------------------------------------------------------------------------

def render_plant_cell(kind, builder, variant, stage, path):
    p = PLANT_STAGES[stage]
    base.reset_scene(PLANT_CELL, True, SAMPLES_PLANT)
    bpy.context.scene.cycles.adaptive_threshold = 0.028
    base.add_camera(base.PLANT_TARGET, base.PLANT_ELEV, base.PLANT_ORTHO)
    base.add_sun(energy=4.6)
    base.add_fill_light(base.PLANT_TARGET)
    mb = models.MeshBuilder()
    builder(mb, p, variant)
    obj = mb.build(f'plant_{kind}_{variant}_{stage}')
    enrich_object(obj)
    sc = base.PLANT_SCALE.get(kind, 1.0)
    obj.scale = (sc, sc, sc)
    base.render_png(path)


# ---------------------------------------------------------------------------
# Drone cells: the provided GLB triplecopter
# ---------------------------------------------------------------------------

DRONE_HUBS = [(0.0, 1.92, 0.44), (-1.66, -0.96, 0.44), (1.66, -0.96, 0.44)]


def _drone_material_tweaks():
    # Both provided GLBs are supported; only materials that exist get tweaked.
    tweaks = {
        # Untitled.glb "Butterfly"
        'Triple drone | smoked titanium': ((0.045, 0.048, 0.055), 0.88, 0.34),
        'Triple drone | black titanium truss': ((0.020, 0.021, 0.024), 0.85, 0.46),
        'Triple drone | satin silver edges': ((0.42, 0.45, 0.49), 1.0, 0.27),
        'Triple drone | carbon propellers': ((0.014, 0.015, 0.017), 0.35, 0.36),
        'Triple drone | dark sensor housing': ((0.030, 0.032, 0.036), 0.65, 0.48),
        # blackbird_mk2.glb (the chosen drone)
        'body': ((0.028, 0.030, 0.036), 0.78, 0.30),
        'black': ((0.016, 0.017, 0.020), 0.45, 0.42),
        'frame': ((0.035, 0.037, 0.042), 0.85, 0.46),
        'chrome': ((0.55, 0.58, 0.62), 1.0, 0.16),
        'white': ((0.72, 0.74, 0.76), 0.15, 0.42),
    }
    for name, (col, metal, rough) in tweaks.items():
        mat = bpy.data.materials.get(name)
        if not mat:
            continue
        mat.use_nodes = True
        b = mat.node_tree.nodes.get('Principled BSDF')
        if b:
            b.inputs['Base Color'].default_value = (*col, 1.0)
            b.inputs['Metallic'].default_value = metal
            b.inputs['Roughness'].default_value = rough
    for red_name in ('Triple drone | red belly sensor', 'red_lens'):
        red = bpy.data.materials.get(red_name)
        if red:
            red.use_nodes = True
            b = red.node_tree.nodes.get('Principled BSDF')
            if b:
                b.inputs['Base Color'].default_value = (0.10, 0.008, 0.006, 1.0)
                b.inputs['Roughness'].default_value = 0.25
                if 'Emission Color' in b.inputs:
                    b.inputs['Emission Color'].default_value = (1.0, 0.03, 0.02, 1.0)
                if 'Emission Strength' in b.inputs:
                    b.inputs['Emission Strength'].default_value = 3.2
    for lamp_name in ('Triple drone | headlamp glass', 'lamp'):
        lamp = bpy.data.materials.get(lamp_name)
        if lamp:
            lamp.use_nodes = True
            b = lamp.node_tree.nodes.get('Principled BSDF')
            if b:
                b.inputs['Base Color'].default_value = (0.62, 0.72, 0.85, 1.0)
                b.inputs['Roughness'].default_value = 0.08
                b.inputs['Metallic'].default_value = 0.1
                if 'Emission Color' in b.inputs:
                    b.inputs['Emission Color'].default_value = (0.75, 0.85, 1.0, 1.0)
                if 'Emission Strength' in b.inputs:
                    b.inputs['Emission Strength'].default_value = 1.4


def render_drone_cells(cells_dir, force):
    glb_path = os.path.abspath(os.path.join(HERE, '..', '..', 'blackbird_mk2.glb'))
    base.reset_scene(DRONE_CELL, True, SAMPLES_DRONE)
    scene = bpy.context.scene
    scene.cycles.adaptive_threshold = 0.025
    # Brighter studio world so the metals read as smoked titanium.
    bg = scene.world.node_tree.nodes['Background']
    bg.inputs['Color'].default_value = (0.42, 0.48, 0.56, 1.0)
    bg.inputs['Strength'].default_value = 1.15

    bpy.ops.import_scene.gltf(filepath=glb_path)
    bpy.context.view_layer.update()
    # The GLB nests the drone under rotated root empties (glTF Y-up ->
    # Z-up). Bake every drone mesh into world space and drop the hierarchy
    # so heading/phase rotations are simple world Z rotations about the hub.
    dg = bpy.context.evaluated_depsgraph_get()
    baked = []
    for o in list(scene.objects):
        if o.type != 'MESH':
            continue
        mats = [m.name if m else '' for m in o.data.materials]
        if not (any(m.startswith('Triple drone') for m in mats)
                or set(mats) & {'body', 'black', 'red_lens', 'frame', 'chrome', 'lamp', 'white'}):
            continue
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        me.transform(ev.matrix_world)
        me.update()
        me = me.copy()  # evaluated data lives in the depsgraph; take ownership
        ev.to_mesh_clear()
        new_o = bpy.data.objects.new(o.name, me)
        scene.collection.objects.link(new_o)
        baked.append(new_o)
    for o in list(scene.objects):
        if o not in baked:
            bpy.data.objects.remove(o, do_unlink=True)
    drone_objs = baked
    bpy.context.view_layer.update()
    print(f'[drone] baked {len(drone_objs)} triplecopter objects', flush=True)
    _drone_material_tweaks()

    # Frame from the baked bounds: hub centroid + full span incl. blades.
    all_corners = [Vector(c) for o in drone_objs for c in o.bound_box]
    bmin = Vector((min(c.x for c in all_corners), min(c.y for c in all_corners), min(c.z for c in all_corners)))
    bmax = Vector((max(c.x for c in all_corners), max(c.y for c in all_corners), max(c.z for c in all_corners)))
    center = (bmin + bmax) / 2
    span = max(bmax.x - bmin.x, bmax.y - bmin.y)
    ortho = span * 1.12
    target = (center.x, center.y, center.z)
    hubs = []
    hub_objs = {}
    for o in drone_objs:
        if o.name.startswith('Rotor hub base') or '_rotorhub' in o.name:
            cs = [Vector(c) for c in o.bound_box]
            ctr = tuple(sum(cs, Vector()) / len(cs))
            hubs.append(ctr)
            hub_objs[o.name] = ctr
    hubs.sort()
    print(f'[drone] bbox {tuple(round(v,2) for v in bmin)}..{tuple(round(v,2) for v in bmax)} '
          f'ortho={ortho:.2f} hubs={[(round(h[0],2), round(h[1],2), round(h[2],2)) for h in hubs]}', flush=True)

    base.add_camera(target, DRONE_ELEV, ortho)
    base.add_sun(energy=4.8, angle_deg=4.0)
    base.add_fill_light(target)
    # Big soft key area light (upper left front) for realistic metal streaks.
    for name, loc, rot, energy, size in (
        ('Key', (-3.2, -3.4, 4.6), (55, 0, -38), 700, 5.0),
        ('Rim', (3.4, 3.0, 3.2), (62, 0, 128), 500, 4.0),
    ):
        d = bpy.data.lights.new(name, 'AREA')
        d.energy = energy
        d.size = size
        o = bpy.data.objects.new(name, d)
        scene.collection.objects.link(o)
        o.location = loc
        o.rotation_euler = tuple(math.radians(a) for a in rot)

    bpy.context.view_layer.update()
    # Baked objects sit at identity; assign spinning parts to their hub.
    # Untitled.glb: one "Twin propeller N" object per rotor.
    # blackbird_mk2.glb: armNNN_blade0..2 / bladetip* / grip* per rotor.
    orig = {o.name: o.matrix_world.copy() for o in drone_objs}
    props = []
    group_radius = {}
    for o in drone_objs:
        hub = None
        if o.name.startswith('Twin propeller'):
            corners = [Vector(c) for c in o.bound_box]
            ctr = sum(corners, Vector()) / len(corners)
            hub = min(hubs, key=lambda h: (Vector(h) - ctr).length)
        elif '_blade' in o.name or '_bladetip' in o.name or '_grip' in o.name:
            arm = o.name.split('_')[0]
            match = [h for name, h in hub_objs.items() if name.startswith(f'{arm}_rotorhub')]
            hub = match[0] if match else None
        if hub is None:
            continue
        corners = [Vector(c) for c in o.bound_box]
        radius = max(math.hypot(c.x - hub[0], c.y - hub[1]) for c in corners)
        group_radius[hub] = max(group_radius.get(hub, 0.0), radius)
        props.append((o, hub, radius))
    print(f'[drone] spinning parts: {len(props)} hubs={[(tuple(round(v,2) for v in h), round(r,2)) for h, r in group_radius.items()]}', flush=True)
    blade_radius = sum(group_radius.values()) / max(1, len(group_radius))

    for phase in range(DRONE_ROWS):
        spin = math.radians(90.0 * phase / DRONE_ROWS)
        for heading in range(DRONE_COLS):
            path = os.path.join(cells_dir, f'd_{phase}_{heading}.png')
            if os.path.exists(path) and not force:
                continue
            th = math.tau * heading / DRONE_COLS
            rot_z = Matrix.Rotation(th, 4, 'Z')
            phase_mats = {}
            for o, hub, _r in props:
                hv = Vector(hub)
                phase_mats[o.name] = (
                    Matrix.Translation(hv) @ Matrix.Rotation(spin, 4, 'Z') @ Matrix.Translation(-hv)
                )
            for o in drone_objs:
                m = rot_z
                if o.name in phase_mats:
                    m = rot_z @ phase_mats[o.name]
                o.matrix_world = m @ orig[o.name]
            bpy.context.view_layer.update()
            print(f'[render] drone phase{phase} heading{heading}', flush=True)
            base.render_png(path)

    # Meta anchors from the same projection the renderer uses.
    centers, rotors = [], []
    for heading in range(DRONE_COLS):
        th = math.tau * heading / DRONE_COLS
        ct, st = math.cos(th), math.sin(th)

        def rot(x, y, z, ct=ct, st=st):
            return (x * ct - y * st, x * st + y * ct, z)

        centers.append(base.project_point(rot(center.x, center.y, center.z + 0.15), target, DRONE_ELEV, ortho, DRONE_CELL))
        row = [base.project_point(rot(hx, hy, hz), target, DRONE_ELEV, ortho, DRONE_CELL)
               for (hx, hy, hz) in hubs]
        rotors.append(row)
    meta_drone = {
        'colorways': [f'rotor{i}' for i in range(DRONE_ROWS)],
        'cell': DRONE_CELL,
        'cols': DRONE_COLS,
        'rows': DRONE_ROWS,
        'center': centers,
        'rotors': rotors,
        'rotorRadius': round(blade_radius / ortho, 5),
    }
    with open(os.path.join(cells_dir, 'drone_meta.json'), 'w') as fh:
        json.dump(meta_drone, fh)
    return meta_drone


def compose_drone(cells_dir, out_dir, meta):
    atlas = base.Image.new('RGBA', (DRONE_CELL * DRONE_COLS, DRONE_CELL * DRONE_ROWS), (0, 0, 0, 0))
    for row in range(DRONE_ROWS):
        for h in range(DRONE_COLS):
            path = os.path.join(cells_dir, f'd_{row}_{h}.png')
            if not os.path.exists(path):
                print(f'[compose] skip drone row {row} col {h}: missing {path}')
                return None
            im = base.Image.open(path).convert('RGBA')
            if im.size != (DRONE_CELL, DRONE_CELL):
                im = im.resize((DRONE_CELL, DRONE_CELL), base.Image.LANCZOS)
            atlas.paste(base.bleed_edges(im), (h * DRONE_CELL, row * DRONE_CELL))
    mb = base.save_webp(atlas, os.path.join(out_dir, 'drone.webp'))
    print(f'[compose] drone.webp {atlas.size[0]}x{atlas.size[1]} {mb // 1024}KB')
    return mb


# ---------------------------------------------------------------------------
# Decorative prop cells (drawn by drawProp3D)
# ---------------------------------------------------------------------------

PROP_CELL = 256
PROP_COLS = 4
PROP_ORTHO = 1.7
PROP_TARGET = (0.0, 0.0, 0.32)


def render_prop_cell(kind, builder, path):
    base.reset_scene(PROP_CELL, True, SAMPLES_PLANT)
    bpy.context.scene.cycles.adaptive_threshold = 0.028
    base.add_camera(PROP_TARGET, base.PLANT_ELEV, PROP_ORTHO)
    base.add_sun(energy=4.6)
    base.add_fill_light(PROP_TARGET)
    mb = models.MeshBuilder()
    builder(mb, 1.0, 0)
    obj = mb.build(f'prop_{kind}')
    enrich_object(obj)
    base.render_png(path)


def compose_props(cells_dir, out_dir):
    kinds = [k for k, _b in rmodels.PROP_BUILDERS]
    atlas = base.Image.new('RGBA', (PROP_CELL * PROP_COLS, PROP_CELL * PROP_COLS), (0, 0, 0, 0))
    for idx, kind in enumerate(kinds):
        path = os.path.join(cells_dir, f'pr_{kind}.png')
        if not os.path.exists(path):
            print(f'[compose] skip props: missing {path}')
            return None
        im = base.Image.open(path).convert('RGBA')
        if im.size != (PROP_CELL, PROP_CELL):
            im = im.resize((PROP_CELL, PROP_CELL), base.Image.LANCZOS)
        atlas.paste(base.bleed_edges(im), ((idx % PROP_COLS) * PROP_CELL, (idx // PROP_COLS) * PROP_CELL))
    mb = base.save_webp(atlas, os.path.join(out_dir, 'props.webp'), quality=86)
    print(f'[compose] props.webp {mb // 1024}KB')
    return mb


# ---------------------------------------------------------------------------
# Compose plants + shadows (same layout as render_sprite_sheets)
# ---------------------------------------------------------------------------

def compose_plants(cells_dir, out_dir):
    plants_dir = os.path.join(out_dir, 'plants')
    os.makedirs(plants_dir, exist_ok=True)
    shadow_atlas = base.Image.new(
        'RGBA', (base.SHADOW_CELL_W * base.SHADOW_COLS, base.SHADOW_CELL_H * len(base.KIND_NAMES) * 2), (0, 0, 0, 0)
    )
    meta_plants = {}
    total = 0
    for k_idx, (kind, _builder, variants) in enumerate(PLANT_DEFS):
        cells = [[os.path.join(cells_dir, f'p_{kind}_{v}_{s}.png') for s in range(PLANT_COLS)]
                 for v in range(variants)]
        if not all(os.path.exists(c) for row in cells for c in row):
            print(f'[compose] skip {kind}: missing cells')
            continue
        atlas = base.Image.new('RGBA', (PLANT_CELL * PLANT_COLS, PLANT_CELL * variants), (0, 0, 0, 0))
        for v in range(variants):
            for s in range(PLANT_COLS):
                im = base.Image.open(cells[v][s]).convert('RGBA')
                if im.size != (PLANT_CELL, PLANT_CELL):
                    im = im.resize((PLANT_CELL, PLANT_CELL), base.Image.LANCZOS)
                im = base.bleed_edges(im)
                atlas.paste(im, (s * PLANT_CELL, v * PLANT_CELL))
                sh_row = k_idx * 2 + v
                shadow_atlas.paste(base.make_shadow_cell(im), (s * base.SHADOW_CELL_W, sh_row * base.SHADOW_CELL_H))
        mb = base.save_webp(atlas, os.path.join(plants_dir, f'{kind}.webp'), quality=88)
        total += mb
        meta_plants[kind] = {'variants': variants}
        print(f'[compose] plants/{kind}.webp {mb // 1024}KB')
    sh_bytes = base.save_webp(shadow_atlas, os.path.join(out_dir, 'shadows.webp'), quality=84)
    total += sh_bytes
    print(f'[compose] shadows.webp {sh_bytes // 1024}KB')
    return meta_plants, total


# ---------------------------------------------------------------------------

def main():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default='web/src/assets/field3d')
    ap.add_argument('--tmp', default='/tmp/opencode/real_bake')
    ap.add_argument('--force', action='store_true')
    ap.add_argument('--only', default='')
    ap.add_argument('--no-compose', action='store_true')
    ap.add_argument('--compose-only', action='store_true')
    args = ap.parse_args(argv)

    out_dir = os.path.abspath(args.out)
    cells_dir = os.path.join(os.path.abspath(args.tmp), 'cells')
    os.makedirs(cells_dir, exist_ok=True)
    os.makedirs(out_dir, exist_ok=True)
    only = set(x.strip() for x in args.only.split(',') if x.strip())
    want_plants = not only or bool(only & {k for k, _b, _v in PLANT_DEFS})
    want_drone = not only or 'drone' in only
    want_props = (not only or 'props' in only
                  or bool(only & {k for k, _b in rmodels.PROP_BUILDERS}))

    jobs = []
    if want_plants:
        for kind, builder, variants in PLANT_DEFS:
            if only and kind not in only:
                continue
            for v in range(variants):
                for s in range(PLANT_COLS):
                    jobs.append((kind, builder, v, s))

    if not args.compose_only:
        for n, (kind, builder, v, s) in enumerate(jobs):
            path = os.path.join(cells_dir, f'p_{kind}_{v}_{s}.png')
            if os.path.exists(path) and not args.force:
                continue
            print(f'[render] plant {kind} v{v} stage{s} ({n + 1}/{len(jobs)})', flush=True)
            render_plant_cell(kind, builder, v, s, path)
        if want_props:
            for kind, builder in rmodels.PROP_BUILDERS:
                if only and kind not in only and 'props' not in only:
                    continue
                path = os.path.join(cells_dir, f'pr_{kind}.png')
                if os.path.exists(path) and not args.force:
                    continue
                print(f'[render] prop {kind}', flush=True)
                render_prop_cell(kind, builder, path)

    meta_drone = None
    if want_drone and not args.compose_only:
        meta_drone = render_drone_cells(cells_dir, args.force)
    elif want_drone and args.compose_only:
        meta_path = os.path.join(cells_dir, 'drone_meta.json')
        if os.path.exists(meta_path):
            meta_drone = json.load(open(meta_path))

    if args.no_compose:
        print('[done] cells rendered (composition skipped)')
        return

    meta_plants, total = compose_plants(cells_dir, out_dir) if want_plants else ({}, 0)
    if want_props:
        prop_bytes = compose_props(cells_dir, out_dir)
        if prop_bytes:
            total += prop_bytes
    meta_path = os.path.join(out_dir, 'sprite_meta.json')
    old_meta = {}
    if os.path.exists(meta_path):
        try:
            old_meta = json.load(open(meta_path))
        except Exception:
            old_meta = {}
    if meta_drone:
        total_drone = compose_drone(cells_dir, out_dir, old_meta)
        if total_drone:
            total += total_drone
        else:
            meta_drone = old_meta.get('drone')
    elif want_drone:
        meta_drone = old_meta.get('drone')

    meta = {
        'plant': {
            'cell': PLANT_CELL,
            'cols': PLANT_COLS,
            'stages': PLANT_STAGES,
            'anchor': base.PLANT_ANCHOR,
            'kinds': {**old_meta.get('plant', {}).get('kinds', {}), **meta_plants},
        },
        'shadow': old_meta.get('shadow') or {
            'cellW': base.SHADOW_CELL_W,
            'cellH': base.SHADOW_CELL_H,
            'cols': base.SHADOW_COLS,
            'u0': base.SHADOW_U0,
            'v0': base.SHADOW_V0,
            'width': round(base.SHADOW_U1 - base.SHADOW_U0, 4),
            'height': round(base.SHADOW_V1 - base.SHADOW_V0, 4),
            'kinds': base.KIND_NAMES,
        },
        'drone': meta_drone or old_meta.get('drone'),
        'props': old_meta.get('props') or {
            'cell': PROP_CELL,
            'cols': PROP_COLS,
            'kinds': [k for k, _b in rmodels.PROP_BUILDERS],
        },
    }
    with open(meta_path, 'w') as fh:
        json.dump(meta, fh, separators=(',', ':'))
    print(f'[done] wrote {meta_path} ({total // 1024}KB this pass)')


if __name__ == '__main__':
    main()
