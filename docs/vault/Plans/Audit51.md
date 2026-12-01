# Audit of the 51 partly-done gap lines (2026-12-01)

Method: code search across `src/`, `assets/`, `engine-patch/`, `tools/`, plus reading the main hits. Nothing was run for this audit. "Found" means the code exists, not that it was tested. "Not found" means my searches missed it, so it may exist under another name. Numbers follow the order of `- [~]` lines in [[Gaps]] on 2026-12-01.

Lines 2, 7, 10, 25 and 51 were closed on 2026-12-01 (owner order). Numbers below still follow the old list of 51.

## Already there (3)
- 2 Windows engine CI job: `.github/workflows/release.yml` `engine-windows` (never run).
- 7 Project settings: settings page with Advanced, plugins tab, `inspect/presets_ed.rs`, `inspect/import_ed.rs`, pad and mouse events in `inspect/projset.rs`.
- 25 Level and animation: terrain sets (`_api_tileset_edit`, `tile_ed.rs`), `_api_make_bones`, lightmap bake (`tile_ed.rs`), `stage/gm_paint.rs`, 3D collision and CSG handles (`_handle_list`).

## Only hand testing left (2)
- 10 Code editor hand test.
- 51 Floating pages: the detector now has a layer-aware form (`ui/theme/textcheck.rs` `uncovered`).

## Nearly done (9)
- 3 Left: rumble. Clipboard, composed text, mouse capture found.
- 4 Left: Android signing. Icons and preset options in `presets_ed.rs`.
- 5 Left: re-parent by dragging in the view. Drop at cursor: `stage/stage_drop.rs`; re-parent in the tree exists.
- 6 Left: SpriteFrames from separate pictures, frame reorder. Terrains, atlas and scene sources, tile collision, polygon editing, particles, navigation bake, bones found.
- 9 Engine banner filtered (`debug/console.rs`), own transport icons, gauge found. Wording and polish not checked.
- 26 Left: progress indicators. UI scale, accent, class docs found.
- 30 Request ids, idle capture, buffer reuse, resize wait, redesign, screenshot and overlap tests found. Left: small game pane; full module exercise not checked.
- 47 Pipeline monitor, graphics presets, slim template script found. Undo is shared only inside the Engine (`undo_any`).
- 49 Panels audited and Library rebuilt 2026-12-01. Left: owner's taste.

## Partly there (23)
| # | Found | Not found |
|---|---|---|
| 8 | helpers for lights, cameras, shapes, particles, skeletons; drag handles for paths, CSG, shapes, lights | joint helpers, navigation drawing, bone drag |
| 11 | is/as narrowing (`ember/types.rs` `narrow`) | unions, lambda inference, generics; engine method argument checks not confirmed |
| 12 | completion comes from the engine when it runs (may cover node types, enums, members; not checked) | extra snippets, fuzzy auto-import |
| 13 | folding, multi-caret, minimap (`script/code_extras.rs`), wrap, tab and font size, blame and diff (`git_dock.rs`), references, rename incl. scene connections (`project/refs.rs`), C# quick fixes | split editors, spell check, syntax themes, drag text, undo grouping, extract/move method, call hierarchy, implementations |
| 14 | watches, break on errors toggle, pause, script hot reload, profiler and monitors | data and function breakpoints, hover values, edit or expand variables, engine stepping, threads, exported-game debugging |
| 16 | KilnPath, KilnNPC, tile painting and collision in the Engine, y-sort as an engine property | animated kit player, side-view mode |
| 17 | textures (`pose/glbfig.rs`), collision names, LOD on import, VRM expressions in Model's writer | FBX export, current-pose export, more export bones, bake-to-Model button; easing not checked |
| 19 | websockets (`server/live.rs`), TLS (`server/tls.rs`), admin page | anti-cheat, rate limiting, saved rooms |
| 20 | scene and script text (`project/pot.rs`), Story lines | gender rules, font picker |
| 22 | game view and modules pop out | engine panels as OS windows |
| 23 | material slots through resource menus | bone positions (rotation only); remote tree icons still the Godot atlas |
| 27 | deprecated warnings, project version warning | the other extras |
| 32 | voice room (`assets/kit/music_room.gd`) | character pages, free camera, editor; thumbnails not checked |
| 35 | variable explorer and search (`core/flags.rs`), unreachable-moment check | text editor, coverage, gender tables |
| 36 | story map (`build_flow`) | command edges, branch coverage |
| 37 | scene player uses lip sync; VRM writer has vowel shape names | vowels from audio, Hub mouth field, rig export mouth shapes |
| 39 | Rig2D bone physics with Hair / tail preset (`rig2d/runtime/phys.rs`), KilnJiggle, Model cloth | spring collision spheres, hair bones in the 3D character export, Pose preview jiggle |
| 42 | lossy and Basis/ASTC as import settings | async loading in the kit, atlas padding; progress bar not checked |
| 43 | PWA switch, local preview server | PWA on site templates, cache busting, compression, WebGL1, bundled font |
| 44 | dependency tracking, save branch as scene | history restore, search and previews, .kasset sharing; others not confirmed |
| 45 | `tools/slim_templates.sh` | faster Play checks and startup, smaller app |
| 46 | class member filter, kit doc comments added once (`tools/add_kit_docs.py`) | full kit coverage, C# doc comments, click test not checked |
| 48 | GPU cost bar, graphics presets | faster charts, scene cost estimate, preset preview, measured tuning |

## Mostly missing (14)
1 template bundling (download exists) · 15 debug adapter, test and task runners, metrics, snippet manager · 18 visual novel extras · 21 Windows installer (`install.ps1` script only) · 24 story card extras · 28 installer and website Engine page · 29 Android signing · 31 battle extras (boss conditions `turn_min`, `state_missing` exist) · 33 inventory extras · 34 time and relationship UI · 38 cutscene editor (the Engine's animation timeline is a separate format) · 40 mod extras · 41 translation extras · 50 two old website pictures

## Lines that count the same thing twice
- 21 and 28: installer.
- 4 and 29: Android signing.

## Also found
- Two VRM writers: `modules/pose/glbfig.rs` (older) and `formats/export/vrm.rs` (added this session). They should share one.
