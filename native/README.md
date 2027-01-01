# Native Rust client — Steam migration candidate

Run from the repository root on Linux with a matching Rust toolchain, a C linker, GPU drivers,
bubblewrap (with user namespaces enabled) and util-linux:

```sh
cargo build --release -p farm -p farm_native
./target/release/farm_native
```

The client uses egui/OpenGL, the original baked crop and ground artwork, and the existing Rust
farm simulation. No Node, WebView, browser, or listening HTTP socket is used by this client.
The legacy desktop/web code remains available while the native renderer and editor are verified.

## Included
- Farm code editor, real Rust shifts, research, resources, four season visual themes, replay/pause/step/skip.
- All 35 Academy and 32 Trials seeds, hints, solutions, deterministic training plots and translated
  grading rules; progression, XP, medals and all 24 trophy conditions.
- Native autosave (atomic file replacement) with exact RNG, and manual JSON import of existing main-farm
  saves. User data path: `$XDG_DATA_HOME/the-farm-two/save.json` (or `~/.local/share`, Windows
  LocalAppData, macOS Application Support). Override with `FARM_SAVE_DIR`.
- Local runner shares a fail-closed Linux namespace sandbox with the legacy HTTP server.

## Before Steam shipping — not a production release
- Run the CI checks and manual UI/playthrough tests; compare all solutions, grade outcomes, animation
  timings and 32×32 performance against the web version. Native renderer is top-down sprite-based,
  not the old perspective scene. The native editor is basic, without CodeMirror's completion and
  semantic highlighting; the tutorial coach, sound, fine-grained drone interpolation and all web
  settings are not yet ported. Old Academy/Trials progress stored separately in browser storage is
  not imported automatically. Main save import is manual.
- Compiler and runtime are isolated using bubblewrap namespaces plus inherited per-process limits.
  This is defense in depth, not a formal security audit. Aggregate cgroup quotas and dedicated
  seccomp policy remain release work. The compile cache was disabled to avoid reusing stale
  executables; measurements may justify a private bounded cache later. Never add an unsafe
  fallback. Windows/macOS player-code execution fails closed until an equivalent sandbox exists.
- A packaged game must include a compatible Rust sysroot, linker, `libfarm.rlib` and its dependency
  rlibs; configure `FARM_RUST_SYSROOT` and `FARM_RLIB` relative to the installation with a launcher
  and keep saves/cache outside the install. This branch does not bundle or redistribute them.
- Regenerate and commit Cargo.lock on a machine with crates.io access, then enforce `--locked`.
  New native dependencies could not be resolved in the restricted editing environment.
- Verify Steam Deck/Steam Linux Runtime compatibility (user namespaces can be denied in containers),
  controller input, Windows support, cloud-save mapping, Steam SDK/achievement integration and
  distribution licensing. Benchmark startup, RAM, frame time, compile time and package size; a Rust
  UI is not itself proof of performance.
