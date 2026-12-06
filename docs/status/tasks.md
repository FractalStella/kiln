# Tasks: what to do next, in order

Overwrite, never append history (history is git log). Keep it short; finished items are deleted here.
Do not run tests until task 4 (test split) is done; compile only.

## Big
1. Architecture review (owner order 2026-12-05): merge code that does the same job, split src by what it does. Map, merge list and order in docs/vault/Architecture.md. Review done, `Language` trait designed (build Output + Runners, generic tree, tree-sitter, Ember C#-style read by Roslyn + our GDScript writer), nothing moved yet. Folder-by-folder cleanup in progress on branch architecture-review: done .github, engine/, assets/; now docs/ (going through CLAUDE.md rules one by one). Each finished folder gets an entry in docs/vault/Folders.md.
2. Web export pages (owner 2026-12-06): `kiln-loader.js` + fullscreen/framed/embed/landing, readable code; plan in docs/vault/Architecture.md (Web export pages). Open points in questions.md.
3. Forge feedback 2026-12-05: done on branch tasks-forge-feedback (log 2026-12-05), compiled and unit-tested. Left: drag a node out of the scene view onto an `@export` field (see questions.md).
4. Tests (owner 2026-12-05): split unit tests so only the relevant ones run for a change, instead of the whole suite. Make tests/unit/ mirror src/ (e.g. tests/unit/gfx/gfx3d for src/gfx/gfx3d) so a change maps to its tests. Then running a module's tests must be one command (add it to docs/tools.md); CI already runs everything on pull requests to master.
5. Unify (owner order 2026-12-03), folds into task 1:
   - IDE: `lang::ide` is the one core (docs/vault/Modules/Ide.md). Left: LSP servers and the GDScript/Ember checks behind a provider trait (only `Checker` exists), one shared open-file registry, Forge Play with C# breakpoints.
   - 2D: `ui::canvas2d` (docs/vault/Modules/Canvas2D.md); Pixel, Tiles, Photo, Vector, Patterns, Rig2d, Particles, Font are on `View2D`. Left: Paint (own wgpu canvas `paint/canvas.rs`), Refboard, desk/mind onto `View2D`; lift the GPU layer compositor (`gfx/gpu/layer.wgsl`, Paint `GpuDoc`); give rulers/guides/marquee and the `Tool`/`UndoHook` traits real clients (Vector snap grid and Tiles pen grid can use `unit_grid`). Check Space+drag pan against tools that use Space (Rig2d play/stop).
   - 3D: `gfx3d` (docs/vault/Modules/Gfx3d.md) holds Cam, Pinhole, gizmo, offscreen target. Left, in order: (1) grid, view cube (scene3d + Forge `viewcube.rs`), picking (`scene3d/picker.rs`, `bvh.rs`) and mesh upload into gfx3d; (2) Pose (`pose.rs` ~760-1010) and Rooms (`rooms.rs` ~1979-2008) orbit/pan/zoom input through Cam (Rooms convention: eye = c + (sin y cos p, sin p, -cos y cos p) * r, mirrored basis); (3) their painter grid and gizmo drawing into `gfx3d::gizmo`; (4) shader preview (`shaders/preview.rs`) and texgen cube (`gfx/texgen/cube.rs`, ray march) still own their pipelines; (5) screenshots `screenshot_every_module` with KILN_SHOTS=dir KILN_SHOT_TABS=model,level,pose,rooms,shaders before and after.

## Small
- Ember help (owner 2026-12-06): docs/user/ember.txt is empty on purpose, to be rewritten when Ember is redone. Until then hovering a keyword or annotation in the code editor shows no page (Ember and .gd alike); classes, methods and Kit commands still do.
- Popups (owner 2026-12-06): find every popup that is not settings or a tooltip and turn it into a dock or screen (rule in docs/vault/Plans/Design.md, principle 1).
- Module notes (owner 2026-12-06): design one template for docs/vault/Modules/<Name>.md (stable facts only: purpose, reference app, layout, traps; no file-by-file code map), then rewrite the notes to it.
- Code module: (1) no inlay hints (egui TextEdit cannot hold virtual text without breaking caret positions); (2) the Godot GDScript debugger is not wrapped as a `DebugSession`, and C# breakpoints in Godot games only work from the Code module (F5 in a folder with project.godot + .csproj), not from Forge's Play; (3) no stdin file while debugging; (4) Python, TypeScript and Go language servers are only found on PATH, not downloaded (rust-analyzer is downloaded); (5) no shared open-file registry (Code reloads files changed on disk instead); (6) one key map for all modules; (7) a Home card picture for Code.
- KLN-362: no screen-by-screen density pass (only Compact / Comfortable / Large presets); do it from a screenshot run.
- Model and Level toolbars still stack two rows with six similar dropdowns (design critique 2026-12-03): group snapping and pivot/orientation into popovers.
- Missing test: an e2e test for retexture (reimport a sprite with unsaved node edits, nodes stay).
- PureRef import (Ref): drawings (strokes), note text colours, backgrounds and fonts, animated GIF playback state and PureRef 1.x boards are not imported (drawings and missing pictures are reported).
- Trail kind (`Trail3D`, Godot 4.8 only) was removed from the Forge catalog; add it back when Kiln moves to Godot 4.8.
