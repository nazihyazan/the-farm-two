# Original scene restoration

Baseline: 5936aa8, the last web/desktop scene before the native migration.
The original React/Canvas scene remains intact; restore its desktop launcher and retain the later save validation and player-code sandbox fixes. The native experiment is available through `./native-desktop.sh`.

Visual target: a quiet blue-grey stage, compact resource counters, movable charcoal code/research windows with muted title bars, an unobstructed farm, readable crops at gameplay scale. Reference: https://store.steampowered.com/app/2060160/The_Farmer_Was_Replaced/ . No reference assets are imported.

Original crop set: Ruby Beet, Moon Squash, Blue Flax. These replace the visual crop varieties while retaining old serialized identifiers and economy for existing saves. New Rust aliases and old Rust names both work.

Blender source: tools/blender/render_garden_collection.py. Editable mature specimens are saved under assets/blender; five growth stages and two variants use the existing atlas/anchor contracts. Review assets and the restored interface in the game before declaring complete.

Checks: frontend build, Rust alias/save compatibility tests, desktop build, real run/harvest/research, lesson navigation, window drag, desktop and narrow layout, and crop gallery. Save data must not be reset to demonstrate the work.

## Map and dashboard refinement

The follow-up design removes the crowded apron decorations and hard blue water
triangles. The camera starts near overhead with mild perspective, a thin slab,
quiet meadow margin and soft shadow. Soil uses a new original Blender bake with
shallow furrows; moisture remains visible through earth darkening and its meters.
The compiler and controls use larger type and restrained surfaces. Existing
camera preferences remain valid; Reset camera applies the new composition.
