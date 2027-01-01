# Native Rust client — Steam migration candidate

Run from the repository root on Linux with a matching Rust toolchain, a C linker, desktop OpenGL 3.3,
X11 keyboard support (`libxkbcommon-x11-0` on Ubuntu),
bubblewrap (with user namespaces enabled) and util-linux:

```sh
cargo build --locked --release -p farm -p farm_native
./target/release/farm_native
```

The native client renders original low-poly meshes with Rust, egui and OpenGL.
The simulation and the code written by the player use Rust. No Node, WebView, browser, or listening HTTP socket is used by this client.
The legacy desktop/web code remains available while the native renderer and editor are verified.

## Try the 3D field

Drag to pan, right-drag to orbit and use the wheel to zoom. Double-click or use **Fit** to reset.
The square grid follows the world when the view turns. Hover a tile to check its coordinates,
moisture and growth. Select **Settings → Use the classic 2.5D field** to use the baked renderer.
The 3D renderer generates 18 meshes once per GL context and reuses them via instanced draws.
Its Rust models live in `src/models.rs`. Camera projection, picking, GLSL shaders and GL resource
management are in `src/scene.rs`. The native window requests a 24-bit depth buffer.

## Learn Rust by watching a movement

Open **Learn**, finish the greeting, then open **First Move**. Start the provided code with F6
and compare its highlighted line and coordinates. Use F7 to go back to the start, then F6 to
repeat the move. Choose **Finish**, change `Direction::North` to `Direction::East`, and try again.
The new destination should be (1, 0). The training plot is separate from your main farm.

Steps follow timed farm calls in an already computed trace. Calls finishing together share a
step. Free getters, local variable assignments and printing have no timed steps. Back reconstructs
the displayed field from the initial snapshot and event log. Output, grades and the final result
are for the full program. Finish commits the full result even if you have stepped backward.

## Included
- Two-pane workbench: rotatable 3D field and a resizable Rust editor. Research, lesson library,
  reference, templates, trophies and settings are on-demand windows.
- Original ground, wall, plant and drone atlases; depth ordering, moisture shading, contact shadows,
  crop growth stages, drag/zoom/grid and tile inspection.
- Continuous trace-based movement (including wrapped edges), eight directional drone sprite views,
  animated rotors, activity feedback, source-line highlight and API-boundary stepping.
- Native lexical Rust highlighting, line numbers, diagnostics and a collapsible output console.
- F5 / Ctrl+Enter runs, F6 steps forward, F7 goes back; 0.5×–32× replay speed.
- All 35 Academy and 32 Trials seeds, hints, solutions, deterministic training plots and translated
  grading rules; progression, XP, medals and all 24 trophy conditions. Each Academy lesson has a
  concept explanation, before/after goal checklist, progressive hints, worked solution and
  per-exercise autosaved source draft; the next unlocked exercise is selected automatically.
- Native autosave (atomic file replacement) with exact RNG, and manual JSON import of existing main-farm
  saves. User data path: `$XDG_DATA_HOME/the-farm-two/save.json` (or `~/.local/share`, Windows
  LocalAppData, macOS Application Support). Override with `FARM_SAVE_DIR`.
- Local runner shares a fail-closed Linux namespace sandbox with the legacy HTTP server.

## Before Steam shipping — not a production release
- Run the CI checks and manual UI/playthrough tests; compare all solutions, grade outcomes, animation
  timings and 32×32 performance against the web version. The editor has lexical coloring but no
  rust-analyzer completion or semantic diagnostics beyond real compiler messages. Sound and
  the original guided farm tutorial coach remain to be ported. Old Academy/Trials progress stored separately in browser storage is
  not imported automatically. Main save import is manual.
- Compiler and runtime are isolated using bubblewrap namespaces plus inherited per-process limits.
  This is defense in depth, not a formal security audit. Aggregate cgroup quotas and dedicated
  seccomp policy remain release work. The compile cache was disabled to avoid reusing stale
  executables; measurements may justify a private bounded cache later. Never add an unsafe
  fallback. Windows/macOS player-code execution fails closed until an equivalent sandbox exists.
- A packaged game must include a compatible Rust sysroot, linker, `libfarm.rlib` and its dependency
  rlibs; configure `FARM_RUST_SYSROOT` and `FARM_RLIB` relative to the installation with a launcher
  and keep saves/cache outside the install. This branch does not bundle or redistribute them.
- Verify Steam Deck/Steam Linux Runtime compatibility (user namespaces can be denied in containers),
  controller input, Windows support, cloud-save mapping, Steam SDK/achievement integration and
  distribution licensing. Benchmark startup, RAM, frame time, compile time and package size; a Rust
  UI is not itself proof of performance.

## UI verification
The CI job captures actual native windows under Xvfb using three deterministic, non-persistent
views (two angles of an 8×8 farm and a training lesson), published as the `native-ui-preview` artifact.
The screenshot fixture never writes into player saves. The native unit tests cover atlas
stage selection, camera projection, motion interpolation/wrapping, source preservation,
lesson note coverage and backward-compatible drafts. A Linux integration test runs and grades both the starter and solution of First Move.
