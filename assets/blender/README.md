# Garden collection

Original geometry for The Farm Two, MIT license (repository LICENSE).

- `ruby-beet.blend`: purple root and green foliage.
- `moon-squash.blend`: pale lobed squash, curved stalk and vine.
- `blue-flax.blend`: slender stems, blue flowers and golden centers.
- `clover.blend`: low ground-cover clusters.

Each file includes its materials, camera and lighting. Units are metres, +Z up, forward -Y. The game uses the rendered atlas images, not a live Blender process. Mature specimens have five rendered growth stages and two seeded variants.

Rebuild from the repository root:

```sh
blender -b -noaudio -t 4 --python-exit-code 1 --python tools/blender/render_garden_collection.py
```

Intermediate renders are cached in `/tmp/farm-garden-collection`; remove the relevant generated PNGs there when changing model geometry, lighting or materials. Serialized crop IDs remain `carrot`, `pumpkin` and `sunflower` for old saves; public Rust aliases are `Entity::Beet`, `Entity::Squash` and `Entity::Flax`.

`quiet-soil.blend` is the cultivated ground specimen. Rebuild its four seasonal
2×2 atlases with `blender --background -noaudio --python tools/blender/render_quiet_ground.py`.
It uses shallow modelled furrows and sparse earth granules, without crop-like weeds.
