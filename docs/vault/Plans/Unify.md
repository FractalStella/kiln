# Unify: one engine per kind of work (owner, 2026-12-03)

Rule from the owner: Code and Forge share one IDE engine; all 3D shares one engine; all 2D art shares one engine; everything generic so improving it once improves every module.

## State today (audited 2026-12-03)

### IDE (Code and Forge script editor)
- Shared: the editor widget (`ui::code::widget::code_view` with the `Surround` hook), find bar (`ui::code::find`), highlighting, themes, `Lang`, and now `services::csharp::server::{completion_fit, apply_extra}` (completion answer check, extra edits keeping the caret) plus semantic token colouring in Forge.
- DONE 2026-12-03: the C# glue is now `src/lang/ide/` (`Ide` state + `Host` trait + replies + popups). Code (`modules/code/cs.rs`) and Forge (`modules/engine/script/ide_host.rs`) are hosts. Remaining: the stretch below. (Old audit text follows.)
- WAS NOT shared: the C# glue. `modules/code/cs.rs` (687 lines) and `modules/engine/script/csharp_ui.rs` (734 lines) are two copies of the same job on the same `Server`: reply handling, completion popup, hover, signature, definition, references, format, quick fixes, rename.
- Forge lacks what Code has: peek definition, project symbol picker (`Reply::Symbols`), callers / implementations (`Reply::Places`), rename preview, format-then-save.
- Language servers: Code uses `lang::servers` (generic LSP: rust, python, ...); Forge uses the engine's own GDScript checks and the Ember compiler. Diagnostics, completion and hover for those never go through one interface.
- Target: one `ide` core (a session per language with documents, diagnostics, completion, hover, definition, references, rename, format, fixes, tokens) behind a small host trait (open file at, apply edits to a document, show list, say). Code and Forge are two hosts of it. GDScript and Ember become providers like C# and the LSP ones.

### 3D
- `modules/scene3d` (about 57k lines) is the only wgpu 3D engine: Model and Level share it.
- `pose.rs` and `rooms.rs` do their own painter-based projection and their own orbit camera; `shaders/preview.rs` and `gfx/texgen/cube.rs` each build their own render pipelines; `world/preview.rs` has its own preview.
- Forge's scene view is the Godot engine on purpose (it must match the game).
- Target: one `gfx3d` crate-level module owning camera (orbit/fly, ortho), grid and gizmos, mesh upload, picking, view cube, offscreen render-to-texture. Pose, Rooms, shader preview, texgen cube and world preview become clients of it. Forge keeps Godot for the game view but uses the same camera maths and gizmo drawing for its overlays.

### 2D art
- `ui/view2d.rs` is 9 lines and used by 6 modules (refboard, photo, tiles, vector, paint, mind). Pixel, patterns, rig2d, particles, animate, font, brushes, texmix keep their own pan, zoom and canvas code.
- Paint has its own wgpu canvas (`paint/canvas.rs`), the rest paint on the CPU or with egui shapes.
- Target: one `canvas2d` module: pan/zoom/fit, rulers and guides, grid, pixel-snapping, checkerboard, selection and marquee, undo hooks, tool trait, layer stack and a GPU layer compositor (`gfx/gpu/layer.wgsl` already exists). Paint, Pixel, Tiles, Photo, Vector, Patterns, Rig2d, Particles, Font become clients.

## Order of work (each is its own session; commit after each module moves)
1. IDE core: extract the C# glue into `ide` and move Code onto it, then Forge; add the missing Forge features by getting them for free; then bring GDScript/Ember/LSP in as providers.
2. canvas2d: write it from view2d plus Paint's canvas; move Pixel and Tiles first (closest to Paint), then Photo, Vector, Patterns, Brushes, TexMix, Rig2d, Particles, Font.
3. gfx3d (STARTED 2026-12-03, see Modules/Gfx3d.md: camera, Pinhole, gizmo, target done; Rooms/Pose/shader preview/cube/Forge overlays use the shared camera; grid, view cube, picking, mesh upload, pipelines still open): lift camera, grid, gizmo, picking and render-to-texture out of scene3d; move Pose, Rooms, then the previews; keep Model and Level working throughout.

Rules while moving: habit test and identity test from Instructions.md; no module loses a feature; tests move with the code into tests/unit; log each step.

## 2D progress (2026-12-03)
`src/ui/canvas2d/` exists (View2D, draw helpers, Tool/UndoHook, tests in tests/unit/ui/canvas2d). Migrated: Pixel, Tiles, Photo, Vector, Patterns, Rig2d, Particles, Font. Open: Paint, Refboard, mind, GPU layers (see Gaps.md 'canvas2d leftovers').
