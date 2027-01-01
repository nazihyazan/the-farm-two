# Restoration verification — 2027-01-01

- Frontend: TypeScript and Vite production build passed. Existing bundle-size warning remains.
- Desktop and server: final merged release builds passed.
- Runtime: all 3 unit tests passed, including new cultivar aliases and unchanged serialized IDs.
- Real isolated Rust execution: initial harvest produced 26 hay; planting research purchase succeeded; Ruby Beet program compiled and ran.
- Corrected lessons: `match-entity` and `if-let-option` reference solutions passed every real grader check; the match grader also accepts the legacy `Entity::Carrot` spelling.
- Browser play: the same program completed 10 API calls, increased Ruby Beet inventory from 40 to 42, and showed no browser console errors.
- Research tree and 35-lesson Academy opened; compiler window could be moved.
- Layout inspected at 1440×900 and 390×844; narrow document width equals viewport width (no horizontal overflow).
- Blender: four original mature editable models, 40 crop cells across five stages/two variants, inventory icons, and four seasonal grass atlases. All crop cells have visible, unclipped alpha bounds (garden-art-validation.json).
- Independent static review used only OpenCode's `opencode/deepseek-v4.1-flash-free`; four findings fixed. See opencode-review.md.
- Test fixture was imported only into a separate localhost:8790 preview. Existing localhost:8787 save was not changed.
- Cargo.lock was byte-identical to the latest upstream branch before integration and remains unchanged in content.

## Limits

No Steam integration, packaging certification, sustained FPS benchmark, full 35-lesson playthrough, or gameplay video has been completed. Desktop window interaction is not covered by the browser checks. The image below is a screenshot of the running browser game, not a design mockup.

![Restored floating workbench and original crops](restored-farm.png)

## Follow-up design validation

The simplified map and Muse-assisted dashboard passed a fresh production build.
The new ground was rendered in local Blender (16 seasonal tiles, plus an editable
soil scene). The updated camera rotated 90 degrees and reset correctly. At
390×844 the page stayed within 390px, with the editor below the field. Dismissing
the hint panel remained effective after reloading. The screenshot above now shows
this revised design. Rust gameplay/economy behavior was not changed by this pass.

## Unobstructed map and color correction

Removed the tile hover card and its refresh timer; pointer movement and scrolling
no longer place a black information box over the field. The lightweight tile
outline and camera controls remain. Browser click/scroll verification found zero
`.tile-tooltip` elements and no console errors. A fresh production build passed.

Dashboard surfaces, compact controls, snippet selector, idle status and speed
wrapper now share slate colors, with sage reserved for active actions. Text
`#eef2f4` has contrast ratios of 7.72:1 on regular controls, 5.31:1 on the Run
surface and 11.82:1 on panels. The updated screenshot preserves the current
player camera and Spring season. Existing bundle-size warning remains.
