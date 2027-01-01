# The Farmer Was Rewritten — Rust Edition

> **Native Rust migration (experimental):** the default `./desktop.sh` now launches the Rust-only
> egui client without Node or WebView. See [native/README.md](native/README.md) for goals,
> supported features, security requirements, and pending release checks. The original browser
> interface is retained as a compatibility reference. Linux must have bubblewrap and user namespaces
> for player-code execution; other platforms reject execution until a sandbox is implemented.


The native window combines a rotatable 3D farm and a Rust editor. Start it on Linux with
`./desktop.sh`. Right-drag the map to orbit, scroll to zoom, and double-click to reset the view.
Press F6 to step through timed calls and F7 to revisit the previous one. See the
[native guide](native/README.md) for system requirements and a first movement exercise.

## Legacy browser and WebView features

A complete desktop farm-automation game inspired by *The Farmer Was Replaced*, rebuilt around **real Rust compilation**. You write a Rust program in the in-game editor, the embedded local Axum server compiles it with `rustc` and links it against the `farm` runtime, and your program runs for one 60-second simulated shift. It runs as a native desktop window (GTK/WebKit shell) and is also served in any browser.

The farm is a **rotatable realistic 3D diorama on a muted slate stage**: golden sunlight from the top-left, a thick studded soil slab set in a meadow apron, furrowed orange-brown soil, vivid green grassland, modelled props (scarecrow, well, hay cart, beehive and more), leaf-by-leaf trees and deep-ribbed pumpkins (including giant fused square mega-pumpkins) and a glossy black tricopter drone with spinning tri-blade rotors and a glowing red belly sensor. The interface is built from floating charcoal windows with taupe title bars, olive-green window buttons, orange-red action controls and gold-bordered research cards. Four cosmetic **seasons** (spring, summer, autumn, winter) reskin the island, and the drone answers mistakes with playful speech bubbles.

Learning is graded from easy to hard: a guided **7-step academy** teaches you to move objects first, then to create them with your own Rust code, the **Rust Trail Academy** takes you from `println!` to closures and drone fleets across 35 real-Rust lessons, and **Harvest Trials** turns everything you learned into 32 single-shift challenges across four leagues — each graded Bronze, Silver or Gold on how few actions your program needs.

## Quick start

The native Linux desktop needs a Rust toolchain, a C linker, OpenGL 3.3, X11 keyboard support, bubblewrap and util-linux. The legacy frontend uses Node.js 22+ and npm, with GTK3/WebKitGTK for its WebView shell.

### Desktop game (recommended)

```bash
./desktop.sh
```

`desktop.sh` builds the release versions of the runtime and native client, then launches the game.
The native client compiles player programs locally with no HTTP listener.

### Browser mode

```bash
./start.sh
```

Open <http://127.0.0.1:8787>. The script builds the Vite frontend, builds the `farm` runtime + `farm_server` release binary, and starts the server. Use `PORT=9000 ./start.sh` to choose another port.

If the Rust dependencies are not already in your local Cargo cache, drop `--offline` from the `cargo build` lines in `start.sh` / `desktop.sh` for the first build.

### Manual run

```bash
# terminal 1 — build & run the server
cargo build --release -p farm
cargo build --release -p farm_server
./target/release/farm_server

# terminal 2 — rebuild the UI after frontend edits
cd web
npm run build
```

The server serves the built UI from `web/dist` and falls back to `index.html` for SPA routes. Useful environment variables:

| Variable | Default | Purpose |
| --- | --- | --- |
| `PORT` | `8787` | Local HTTP port (binds `127.0.0.1`). |
| `FARM_RLIB` | `target/release/libfarm.rlib` (or debug) | Runtime library linked into your program. |
| `FARM_CACHE_DIR` | `.farm-cache` | Private per-run job directories (removed after completion). |
| `FARM_WEB_DIST` | `web/dist` | Built frontend directory. |

## Guided academy: learn to move, then create

A coach bar sits directly above the farm board and tracks your **committed** farm state across shifts. Every step has a goal, live progress, and buttons to **Load code** or **Load & run shift** — you can always edit the loaded Rust yourself.

| Step | Phase | What you learn | Goal | Rust idea |
| --- | --- | --- | --- | --- |
| 1 | Learn to move | Move the drone | Move 1 tile | `move_dir(Direction::East)` |
| 2 | Learn to move | Walk a square | Make 5 moves | Chaining four directions in a loop |
| 3 | Learn to create | Harvest wild grass | Harvest 1 crop | `can_harvest()` + `harvest()` |
| 4 | Learn to create | Till the ground | Till 1 tile | `till()`, `get_entity_type()`, `get_ground_type()` |
| 5 | Learn to create | Unlock planting | Planting research level 1 | Spend 8 Hay in **Research** to unlock `plant()` |
| 6 | Learn to create | Create a plant | Plant 1 crop | `plant(Entity::Grass)` on empty Soil |
| 7 | Learn to create | Close the loop | Plant 5 crops | Harvest, replant and `move_dir` in one loop |

A fresh 1×1 farm starts with wild grass on grassland. The tutorial sequence works without leaving that field: moves wrap around the single tile, early harvests fund Planting, and replanting your own grass completes the create loop. Progress is computed from cumulative state (`stats.moves`, `stats.tills`, harvests, plantings, research), so it survives reloads and resets when you start a new farm or Rewrite.

## Rust Trail Academy: Rust step by step, easy to hard

Click **Rust Trail** in the header to open the Academy: a full-screen trail of **35 lessons / 5,470 XP** across six chapters, with eight ranks from **Seedling** to **Rust Farmer Legend** (thresholds 0, 400, 900, 1500, 2300, 3200, 4300, 5000 XP). Every lesson compiles and runs your code with the real server on an isolated training plot, so the Academy never touches your main farm save or committed farm state.

| Chapter | Focus | Example lessons |
| --- | --- | --- |
| 1. Getting Started | `println!`, moves, comments, wrap-around | Hello, Farm! · First Move · Order & Comments |
| 2. Loops | `for`, `..`, `..=`, `while`, nested loops | For Range · Mutable Counter · Nested Tiles |
| 3. Branching & Sensing | `if`, `else`, `&&`, comparisons, `get_pos_*` | If It's Ripe · Ground Truth · And Logic |
| 4. Types & Functions | `let mut`, tuples, arrays, `fn`, `usize`/`u32` | Type Shift · Tuple Return · Function Farm |
| 5. Collections & Iterators | `Vec`, `Option`, structs, `Result`, iterators | Grow the Vec · Some or None · Struct Season |
| 6. Advanced & Automation | ownership, generics, recursion, closures, drones | Recursive Triangular · Closures Leaderboard · Capstone |

Each lesson opens on the training plot itself: the farm fills the whole screen with no card or frame around it, the task brief floats as a small chip over the map, and the compiler is a floating window you can drag by its header anywhere in the scene (its position persists under `rewritten-academy-compiler-pos-v1`), holding the starter code, a live checklist of goals, up to three progressive hints, an optional reference solution, and a real compiler/runtime output panel with Rust error codes (for example `E0384`, `E0277`, `E0599`) as gold badges. Pressing **Run lesson** plays the real execution trace on the plot through a slim floating transport pill: Play/Pause, Step, Skip, Restart, 1×–8× speed, a progress bar, clock, current API readout and live execution-line highlighting in the editor. The stage reuses the same baked realistic 3D farm renderer as the main field. Progress is saved separately under `rewritten-academy-progress-v1`; a two-click **Reset progress** clears only the Academy.

The Academy uses the same slate farm-scene shell as the main map: a compact top HUD shows your rank and XP, and the lesson tree lives behind a single **Trail map** button — click it and the tree window slides in over the farm with all six chapters and 35 waypoints on a visible progression path (done/current/locked markers, a **NEXT** tag and an auto-scrolling **You are here** indicator); the **×** inside the tree (or picking a lesson, or Esc) closes it and the button returns. On narrow screens the tree is a slide-in drawer over a dimmed scene, the compiler docks along the bottom, and mobile/tablet layouts are verified for zero horizontal overflow.

## Harvest Trials: 32 trials, 4 leagues, bronze → gold

Click **Harvest Trials** in the header to open a second, separate campaign layered on top of the farm. Every trial is a curated single-shift puzzle that runs on its own deterministic plot built from the catalog's initial state — it never touches your main farm save or your Academy progress. Trials unlock strictly in order (trial N opens once trial N−1 has any medal), so the difficulty ramp is always one clear idea at a time.

| League | Trials | Focus | Examples |
| --- | --- | --- | --- |
| 1. Sprout Circuit | 1–8 | Movement, loops, sensing, first crops | First Cut · Till & Sow · Ripen Check · Square Dance |
| 2. Market League | 9–16 | Crops, tools, companions, first expansion | Timber Line · Watered Clock · Pumpkin Square · Royal Petals |
| 3. Engineer League | 17–24 | Machines, tactics, 8×8 frontier | Cactus Chain · Drone Squad · Maze Runner · Rotation Run |
| 4. Mastery League | 25–32 | Full-field guilds, fleets, 16×16 finale | Cactus Crown · Guild Harvest · Double Rotation · Solar Guild |

- **Checklist first, then medal.** Each trial lists its goals (plus a "compiles and runs" check), up to three progressive hints and an optional reference solution. Clearing every goal earns a medal; loading the solution never runs or clears anything by itself.
- **Deterministic medals.** Medals depend only on `meta.actions` for a passing run: at or under the Gold target → Gold, at or under the Silver target → Silver, otherwise Bronze. Gold is 3 circuit points, Silver 2 and Bronze 1 (96 points in total); re-running a trial only replaces your medal when you beat it.
- **Six ranks.** Rookie 0 · Trial Hand 12 · Circuit Ace 30 · League Contender 52 · Harvest Master 72 · Harvest Legend 96. The header button shows your cleared count and current rank, and the campaign ends with a "Campaign complete" pass card after Solar Guild.
- **Replay on trial plots.** Running a trial compiles and runs real Rust on its own deterministic plot, then plays the trace in the same **Farm replay** card with Play/Pause, Step, Skip, Restart, 1×–8× speed and synchronized execution-line highlighting while the pass card and medal update independently.
- **Saving.** Medals live under their own key, `rewritten-trials-progress-v1` (`{ "medals": { "<trial-id>": "bronze" | "silver" | "gold" } }`). A two-click **Reset medals** clears only the Trials progress.

## Trophies, settings and backup

- **Trophies (24).** The medal button in the header opens the Hall of Fame: 13 farm milestones (first harvest, 100 plantings, 10 shifts, 8×8 / 16×16 / 32×32 farms, all 66 research levels, pumpkin fusion, 16-cactus chains, hedge maze, 100 rotated harvests, The Leaderboard, a Legacy rewrite), 4 Academy trophies and 7 Trials trophies (first clear, 10 Golds, each league champion, all 32 Gold). Trophies are derived from the three save stores, so they update automatically and never drift out of sync. Each newly earned trophy also raises a one-time "Trophy unlocked — …" toast; announced ids live under `rewritten-trophies-seen-v1`, and existing saves seed that list silently on first load so old unlocks do not flood the screen.
- **Settings.** The gear button opens Settings: sound effects on/off (persisted as `rewritten-sound-v1`), default replay speed (1× / 2× / 4× / 8×), **Reduce motion** (disables overlay, toast and interface animations), editor text size (Small 12 px / Medium 13 px / Large 15 px, applied to the farm editor, Rust Trail and Harvest Trials) and **Export / Import save file**. Preferences persist under `rewritten-settings-v1` (`{ "defaultSpeed": 4, "reduceMotion": false, "editorFont": "medium" }`). The cosmetic season is not a setting: it cycles from the compact chip in the farm header (or `?season=spring|summer|autumn|winter`) and is stored separately under `rewritten-season-v1`.
- **Save backup.** *Export save file* downloads `farmer-rewritten-save.json`, one JSON file containing the farm save, Academy progress, Trials medals, settings, sound preference, intro flag, season and trophy-toast seen list. *Import save file* validates the file, asks for confirmation, restores only recognized keys and reloads the app; invalid files show a readable error and change nothing.

## How the game works

- **Real Rust, not a toy interpreter.** Your editor source is wrapped with a small entry shim and sent to the local server. `rustc` compiles it to a native binary linked with `farm::run_program`. Compiler errors come back as structured diagnostics with line/column positions; runtime panics come back as readable errors. Builds are isolated and use private, short-lived job directories; stale executable caching is disabled.
- **A shift is 60 simulated seconds.** Actions cost 0.25 s (use-item actions cost `0.25 × 0.72`), sensors cost 0.05 s, both scaled by `0.88^Overclock`. Time advances when your program calls an action or sensor. State carries over from shift to shift.
- **Async drones.** `spawn_drone(task)` starts child drones on OS threads with their own positions and task functions; `join()` waits for children. The shift ends for every drone at the bell. A safety budget stops runaway programs.
- **Replay synced to your code.** For every call that advances the clock, the runtime records an execution-trace step (`line`, `col`, `api`, `kind`, simulated `t0`/`t1`, drone id, start and end tile) alongside the authoritative final state and event log. The frontend replays both on one simulated clock at 1× / 2× / 4× / 8×: the editor highlights the active statement, sweeps a tinted band and a moving gold caret through it as the call runs (with `D0` / `D1`… badges when several drones run together), while every drone glides, dips and pulses on those same tiles and chamfered outlines frame the active tiles. Helper drones fly in from off-field after `spawn_drone` and leave after finishing their task. Each drone banks along curved arcs with its nose turned into the direction of travel (the 45° baked heading snapped to the flight tangent), lifts over the board, dips into plantings, harvests and tills, and hovers with a gentle idle bob. Floating resource popups, per-tile growth interpolation, a shift log and a live output console follow the same timeline. **Skip** jumps to the bell and commits the final state.
- **Baked realistic 3D renderer.** The board is a fully 3D meadow apron and extruded field slab seen through a software perspective camera, drawn entirely on Canvas 2D (`web/src/game/lowpoly.ts`, `web/src/game/draw.ts`, `web/src/game/fieldArt.ts`, `web/src/game/spriteArt.ts`). The camera can be orbited with a drag (yaw and tilt), zoomed with the +/- buttons, reset, or turned in quarter-turns with the rotate button; depth-sorted billboards keep crops, props and drones in correct order from every angle. The ground, crops and drone are modelled and Cycles-baked **offline in Blender** (`tools/blender/`) into compact WebP/JPEG atlases under `web/src/assets/field3d/` — no WebGL, three.js or runtime 3D engine ships. Ground sets (grassland with wild flowers, furrowed soil, embossed studded front wall and field rim) exist per season and are painted with a soft island shadow. Grass tiles are carpeted with ~2,400 individually modelled blades per tile (plus clover, flowers and pebbles), and soil tiles carry smooth furrow geometry with clods and grass tufts creeping in from the edges and furrows (`tools/blender/render_realistic_ground.py`); the apron repeats the same dense grass texture at a finer scale on a 1024px world canvas. Plants have a 5-stage growth sheet per kind (two seed variants for grass, carrot, pumpkin, sunflower, bush, tree and cactus; one for hedge, treasure and dead pumpkin), plus a projected soft-shadow sheet. Every crop is modelled in real geometry (`tools/blender/realistic_models.py`): hundreds of individual leaf blades for canopies, bark-ribbed trunks, a phyllotaxis seed spiral with separate petals on the sunflower, areole bumps on the cactus, a shrivelled ribbed husk for the dead pumpkin, and a plank-and-iron treasure chest — each material then gains procedural colour/roughness/bump variation. The sixteen decorative props (haybale, scarecrow, well, cart, beehive, trough and more) are likewise modelled and baked into `props.webp`. The drone is the provided `blackbird_mk2.glb` tricopter — glossy black swept pods, triangular under-pod truss, white headlamps and blade tips, red belly sensor — baked offline from 8 headings × 4 rotor-spin phases (`tools/blender/render_realistic_sprites.py`); at runtime the renderer cycles the spin phases while the drone flies and adds blurred rotor-disc overlays, altitude-aware ground shadow, scan beam/ring while sensing, a numbered badge and drifting chaff. Small fields (up to 4×4) blit straight from the atlases with gentle wind sway and live sparkles/glints; dense 8×8–32×32 farms cache each crop + shadow + overlay once per kind/stage/variant into padded canvases (`cachedBox`) and blit them, so huge fields stay smooth. Ripe pumpkins still fuse into giant mega-pumpkins spanning their cluster. Simple vector primitives remain only as the first-paint / load-failure fallback and for chamfered UI chips and outlines.
- **Reference visual theme.** `web/src/styles/ref-theme.css` is imported last and re-skins the entire UI on top of the layout partials: a warm Harvest Almanac palette on a deep slate backdrop (`#2a5361`), gold-framed `#1d1b16` floating windows with olive title bars, tiny green corner buttons, orange-red primary actions, golden-yellow code tinting in CodeMirror, and gold-bordered research lesson cards linked by pale-gold rails. The Research tree and Academy share the same slate scene and window language as the main farm.
- **Playful drone quips.** When a real compile or runtime error stops a shift — for example `E0384`, `E0425`, `E0277`, `E0599`, `E0061`, `E0433`, `E0268`, `E0601`, `E0428`, an index panic, the budget guard or a timeout — the drone floats a cream speech bubble with a plain-English quip pointing at the mistake (`web/src/game/messages.ts` + `drawSpeechBubble` in `draw.ts`). A successful run clears the bubble; the real compiler diagnostics in the Output tab remain authoritative.
- **Cosmetic seasons.** A compact chip in the farm header cycles **Spring → Summer → Autumn → Winter**; **Summer** is the default identity look. Each season has its own baked 3D grassland, soil, wall and rim textures and lightweight drifting particles (petals, amber leaves, snow) drawn on the same canvas; `?season=spring|summer|autumn|winter` forces a season for screenshots and overrides the stored choice. Seasons only change colours and ambient decoration — crops, yields, saves and rules are identical.
- **Ported touches from the Electron edition.** The playful quip wording, four seasonal palettes, trophy-unlock toasts (with an Electron-style "seen" list), and `Alt + ← / →` lesson/trial stepping are adapted from the Electron + three.js edition of this project into the Rust-only renderer. Its look is now matched by offline-baked 3D art rather than a runtime 3D scene: the Electron interpreter, runtime WebGL/three.js scene graph, cosmetic drone hat accessories and live-compile-as-you-type preview are intentionally **not** used — every run still compiles real Rust through the local server, and explicit **Run shift** keeps RAM and CPU smooth while editing.

### Progression and systems

- **16 research topics / 66 levels** bought with harvested goods: Planting, Land Expansion (field grows 1×1 → 32×32), Overclock, Hay Cultivar, Trees, Carrots, Watering, Fertilizer, Pumpkins, Sunflowers, Megafarm, Cactus, Polyculture, Hedge Mazes, Crop Rotation and The Leaderboard.
- **Crops and entities:** grass, bush, tree, carrot, pumpkin (with fusion clusters and doomed rots → `DeadPumpkin`), sunflower (7–15 petals, Power, ×5 max-petal bonus), cactus (size 1–10, chain harvests), hedge and treasure.
- **Field mechanics:** Grassland ↔ Soil tilling, wild grass regrowth, water and evaporation, fertilizer boosts and Weird Substance, companion planting bonuses (Polyculture), multi-drone fleets, hedge-maze generation and treasure solving, crop rotation memory that pays a bonus when a tile grows a different crop than its previous harvest, and other systems modeled on the original game.
- **New Game+:** buying **The Leaderboard** completes a run. **Rewrite** resets the research, resources and field to the initial farm state with Legacy ×(N+1), keeps your Rust program in the editor, and starts the climb again.
- **Guide and reference:** the **Field Guide** button opens a floating, draggable window showing one of 14 goal-based chapters at a time with loadable starter programs; the right sidebar holds the full-screen **Research** progression trail (16 topics as lesson cards with steps, Rust examples, rewards and a **NEXT** marker) and a searchable **Rust API** reference covering all 27 public functions plus enums and mechanics rules.
- **Saving:** the farm (`state` + editor code) autosaves to `localStorage` under `rewritten-farm-save-v1`; the intro-seen flag is `rewritten-intro-seen-v1`; Academy progress lives separately under `rewritten-academy-progress-v1` (`{ completedIds: string[] }`); Trials medals live under `rewritten-trials-progress-v1` (`{ medals: Record<trialId, 'bronze' | 'silver' | 'gold'> }`); preferences live under `rewritten-settings-v1`, the sound mute flag under `rewritten-sound-v1`, the cosmetic season under `rewritten-season-v1` and announced trophies under `rewritten-trophies-seen-v1`. Lessons and trials never mutate the farm save. Older saves are normalized with defaults for newer stats fields.

### Controls

- **Run shift:** toolbar button, `Ctrl/Cmd + Enter`, or a tutorial step's **Load & run shift**.
- **Step mode:** the green square Step button beside **Run shift** starts the shift paused at 00:00; each click on the orange bar's Step button advances one API call (all drones step together on the shared clock). **Resume** switches to continuous playback and **Stop** jumps to the bell, commits the result and unlocks the editor.
- **Replay:** choose 1× / 2× / 4× / 8× and pause/resume or skip from the farm footer at any time; the board, clocks, editor highlight and popups all follow the replay. Editing is locked while a shift is live and restored once it ends.
- **Season chip:** click the season badge in the farm header to cycle Spring → Summer → Autumn → Winter; the choice is stored separately from settings, and `?season=` in the URL forces one for a visit.
- **`Alt + ← / →` in lessons and trials:** step to the previous or next **unlocked** Rust Trail lesson or Harvest Trials trial while the Academy or Trials overlay is open (at a locked boundary it stays put); plain arrow keys continue to move the editor caret.
- **Hover a tile:** inspect its ground, crop, growth, water, yield and companion hints.
- **Snippets:** load one of 12 starter programs from the editor toolbar — the basics (grass, grid, carrot, watering, pumpkin, sunflower, cactus, drones) plus **Sunflower guild** (checkerboard companions), **Hedge maze solver** (recursive DFS over a `u64` visited set) and **Crop rotation** (`till` + alternating Carrot → Grass).
- **3D map view:** drag the field to orbit and tilt the camera, use the +/- buttons to zoom, the reset button to restore the default view, or the rotate button for an exact quarter-turn; the view persists under `rewritten-map-view-v1` and `rewritten-map-rotation-v1`.
- **Sidebar tabs:** Research and Rust API; the Field Guide opens in its own draggable window (position saved under `rewritten-guide-pos-v1`).
- **Header:** Rust Trail (Academy), Harvest Trials, Trophies counter, How to play, New game, Settings, and Rewrite once The Leaderboard is owned; the resource strip below shows your silo, field size and research total.

## Project layout

```text
.
├── Cargo.toml                 # workspace: runtime + server + desktop
├── start.sh                   # build UI + Rust release + launch browser server
├── desktop.sh                 # build UI if stale + Rust release + open native desktop window
├── runtime/                   # `farm` crate: simulation, economy, Rust API, thread runtime
│   └── src/{lib,types,economy,sim}.rs
├── server/                    # `farm_server`: Axum API, rustc wrapper, compile cache, static UI
│   └── src/{main,lib}.rs      # binary entry + library (routes, compile diagnostics with error codes)
├── desktop/                   # `farm_desktop`: tao + wry native window with embedded server
│   ├── src/main.rs
│   └── farm-rewritten.desktop # optional Linux launcher entry
├── tools/blender/             # offline Blender 4 (Cycles CPU) art bake scripts, not shipped to the browser
│   ├── render_field_textures.py  # seasonal grassland/soil/wall/rim ground textures
│   ├── sprite_models.py          # procedural crop, shadow and quadcopter models/materials
│   └── render_sprite_sheets.py   # plant/shadow/drone WebP atlas + sprite_meta.json bake
└── web/                       # Vite + React + TypeScript UI
    ├── src/App.tsx            # application state, replay wiring, tutorial, Academy/Trials/settings state
    ├── src/assets/field3d/    # baked ground JPEGs, plant/shadow/drone WebP atlases, sprite_meta.json
    ├── src/components/        # editor, farm board, sidebar, tutorial coach, overlays, Academy, Trials, Settings, Achievements
    ├── src/game/              # replay engine, canvas primitives, canvas renderer, fieldArt/spriteArt loaders, save helpers, settings/sound, quips & seasons
    ├── src/data/              # tutorial steps, guide chapters, templates, API docs, academy lessons, trials, achievements
    └── src/styles/            # layout partials + ref-theme.css (slate sky, charcoal windows, gold cards, trials/settings)
```

## Runtime API (27 functions)

Start every program with `use farm::*;` and `fn main() { ... }`.

- **Movement:** `move_dir(Direction)`, `get_pos_x()`, `get_pos_y()`, `get_world_size()`, `swap(Direction)`, `can_move(Direction)`
- **Farming:** `till()`, `plant(Entity)`, `can_harvest()`, `harvest()`, `use_item(Item)`, `use_item_n(Item, amount)`
- **Sensing:** `get_entity_type()`, `get_ground_type()`, `get_water()`, `measure()`, `get_companion()`, `locate_treasure()`
- **Drones:** `spawn_drone(task)`, `join()`, `max_drones()`
- **Meta / progress:** `get_time()`, `get_cost(Unlock)`, `unlock(Unlock)`, `num_unlocked(Unlock)`, `num_items(Item)`

Enums are namespaced, e.g. `Direction::North`, `Entity::Grass`, `Item::Fertilizer`, `Ground::Soil`, `Unlock::Plant`, `Unlock::Rotation`. Free sensors (`get_time`, position, world size, `num_unlocked`, `num_items`, `get_cost`, `join`, `max_drones`) do not count toward the action/API budget; calls that advance the simulation do.

### HTTP API

| Route | Method | Purpose |
| --- | --- | --- |
| `/api/health` | `GET` | `{ "ok": true }` |
| `/api/catalog` | `GET` | Initial farm state, shift length, item and research definitions. |
| `/api/new-game` | `GET` | A fresh farm state. |
| `/api/unlock` | `POST` | `{ state, tech }` — validates and buys the next research level. |
| `/api/run` | `POST` | `{ code, state }` — compiles and runs one shift; returns final state, events and meta, or compile/runtime diagnostics. |

## Verification notes

Typical checks while developing:

```bash
cd web && npx tsc -b && npm run build
cargo build --release -p farm
cargo build --release -p farm_server
cargo build --release -p farm_desktop

# optional: re-bake the offline Blender art (Blender 4.x, Cycles CPU, no network)
blender -b --python tools/blender/render_field_textures.py -- --out web/src/assets/field3d
blender -b --python tools/blender/render_sprite_sheets.py -- --out web/src/assets/field3d --tmp /tmp/opencode/sprite_bake
#   sprite bake flags: --force, --only grass,drone, --shard I/N, --no-compose, --compose-only
```

The game has been exercised end-to-end with Playwright (desktop 1500×950, 1366×768 and mobile 390×844): the seven tutorial steps advance from real API runs, Planting is bought through the Research panel, realistic rendering, tutorial completion and new visual theme persist after reload, the Rust API panel lists all 27 entries, and no console errors occur. Live-replay checks confirm the editor highlight, sweep, gold caret and `D0`/`D1` badges stay in step with the simulated clock and concurrent helper drones, Step mode advances one API call per click while paused, Stop/Pause/Resume and Skip behave, the editor locks during a shift and unlocks afterwards, and no layout overflows at any breakpoint. The ported Electron touches are checked too: all four seasons recolour the canvas live and via `?season=` without touching `rewritten-settings-v1`, the season chip fits the 390 px mobile header, compile/runtime errors raise mapped speech bubbles on the canvas and a successful run clears them, newly earned trophies show a toast above overlays exactly once (with silent seeding for existing saves under `rewritten-trophies-seen-v1`), and `Alt + ← / →` steps only through unlocked lessons/trials at both ends while Escape still closes each overlay. The Academy suite verifies all 35 lessons (every starter fails, every reference solution passes, compile errors render error-code badges, XP/ranks accumulate to **Rust Farmer Legend · 5,470 XP**, progress survives reload and reset is two-click and leaves the main farm save untouched) plus mobile/tablet/1024 drawer layouts with zero horizontal overflow. The Harvest Trials suite validates all 32 trials at the runtime level (every starter fails its checklist, every reference solution passes and earns Gold within the action target) and in the browser: 32 nodes / 4 leagues with strict sequential unlocking, Bronze → Silver → Gold upgrades and points, "Best kept" on worse re-runs, medal persistence under `rewritten-trials-progress-v1` with the farm save untouched, two-click medal reset, next-trial flow, settings persistence (sound, replay speed, reduce motion, editor font), save export/import (including invalid-file errors), all 24 trophies, and zero overflow at 1500 / 1366 / 1024 / 390 with zero console errors. Baked-art checks cover 1×1–32×32 fields (live atlas path up to 4×4, cached sprite path above), every plant kind and growth stage, native DPR canvases, all four seasonal ground palettes (including the pixel assertions that autumn shifts green/red and winter is brighter than summer), and frame sequences of the drone's fly-in, curved travel, turns, harvest/sense effects and fly-out. The native desktop shell is smoke-tested under Xvfb. Server-side regression scripts cover action/sensor timing, every crop and tool formula, drones, mazes, crop rotation, compile diagnostics and runtime errors.

## License

MIT — see [LICENSE](LICENSE).

*The Farmer Was Rewritten is an original Rust-edition project inspired by the automation-farming genre; it is not affiliated with the creators of The Farmer Was Replaced.*
# the-farm-two
