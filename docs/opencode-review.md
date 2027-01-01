# Independent compatibility review

Reviewed statically with `opencode/deepseek-v4.1-flash-free`.

## Findings

### High — Debug output in the `if-let-option` lesson can never match its grader

- `web/src/data/academyLessons3.ts:424` and `:439` expect stdout `crop: Beet` for the carrot tile (spec at `:434`).
- `runtime/src/types.rs:148-161` derives `Debug` for `Entity`, and `:652` defines `Entity::Beet` as an associated const equal to `Entity::Carrot`; there is no custom `Debug` impl.
- Rust therefore formats `Entity::Beet` / `Entity::Carrot` as `crop: Carrot`, not `crop: Beet`. The bundled solution itself prints `crop: Grass`, `crop: Carrot`, `crop: Tree`, so the lesson fails its output check and hint at `web/src/data/academyLessons3.ts:421` is wrong.
- Fix by expecting `crop: Carrot` (consistent with keeping the old discriminant/debug identity), or add an explicit display-debug mapping and update every dependent expectation, including this lesson.

### Medium — Grading predicate rejects the equivalent legacy source spelling

- `web/src/data/academyLessons2.ts:380` now requires `Some(Entity::Beet)` in the source.
- `Entity::Carrot` remains a supported alias (`runtime/src/types.rs:652`, documented by `docs/restoration.md:8`) and compiles/runs identically, but a previously valid solution using `Some(Entity::Carrot)` now fails the concept check in `match-entity`.
- Accept both spellings, for example `Some\s*\(\s*Entity::(?:Beet|Carrot)\s*\)`.

### Low — `desktop.sh` header comment no longer matches the launcher it starts

- `desktop.sh:4-5` says the server uses a free port by default and gives `PORT=8787` as the example.
- `desktop/src/main.rs` defaults to the fixed port `8788` (documented in `README.md`), so the comment is stale.

### Low — Native launcher preflight does not match the sandbox binary requirements

- `native-desktop.sh:7` only checks `command -v bwrap`; the embedded server sandbox requires `/usr/bin/bwrap` and `/usr/bin/prlimit` (`server/src/sandbox.rs`). On a nonstandard install the launcher can pass its preflight and then fail when player code compiles/runs.

## Checked clean

- All new public Rust names used by the UI/data exist as public associated consts on `Entity`, `Item`, and `Unlock`: `Beet`, `Squash`, `Flax`, `DeadSquash`; `Item::Beet`, `Item::Squash`; `Unlock::Beets`, `Unlock::Squashes`, `Unlock::Flax` (`runtime/src/types.rs:649-667`). Every `Entity::`, `Item::`, and `Unlock::` token referenced in `web/src` resolves.
- Serialized/wire IDs remain the original snake_case values (`carrot`, `pumpkin`, `sunflower`, `dead_pumpkin`, `carrots`, `pumpkins`, `sunflowers`); the added compatibility test asserts the key mappings and `Item::Beet.id() == Item::Carrot.id()`.
- Lesson, trial, template, and achievement IDs are unchanged; no `id:` lines were added/removed in the changed `web/src/data/*.ts` files.
- Changed state-based trial predicates and specs still use the original wire IDs (`carrot`, `pumpkin`, `sunflowers`, etc.), which the aliases preserve.
- `web/src/game/format.ts` keeps all existing wire-key maps intact and only changes display labels; `Sidebar.tsx` keeps existing tech keys while updating text/snippets to names that exist.
- `desktop.sh` otherwise matches the restoration baseline launcher and builds/executes `farm_desktop`; `native-desktop.sh` is executable and builds/executes the existing `farm_native` package. Both scripts reference existing workspace packages.

## Untested limits

No cargo build/test, npm build/typecheck, rustc execution, Blender, desktop/webview launch, lesson/trial execution, save round-trip, layout, or playtesting was performed. This review did not inspect unrelated assets, generated bundle contents, pre-existing `Cargo.lock` changes, or runtime behavior beyond static source inspection.

## Resolution

All four findings were addressed after this review: legacy Debug expectations restored, both crop spellings accepted, launcher comment corrected, and native sandbox preflight aligned.

## Dashboard design assistance

A separate bounded design brief (selectors and visual requirements only) was
sent to `opencode/muse-ember-1.1-free`. It produced the dashboard stylesheet and
a short rationale. Integration corrected selectors against the actual UI,
removed nested resource frames, tuned spacing, and retained the movable-window
layout. An earlier free DeepSeek styling attempt was stopped after stalling.
No paid model was used for either OpenCode task.
