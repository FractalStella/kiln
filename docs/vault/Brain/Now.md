# Now (2026-12-03) - the only handover. Read this, then [[Tokens]]. Overwrite, never append history (history is Brain/Log and git).

## Rules from the owner
- Compile only while working (`tools/check.sh`; `tools/gdcheck.sh` after assets/engine/*.gd; `tools/kitcheck.sh` after assets/kit/*.gd or the dialogue addon). ONE unthrottled `tools/test.sh full` when all feature work is done; screenshots count as test runs. No agents. Never launch the GUI.
- Commit locally after each finished piece that compiles. Push, publish and release ONLY when the owner asks. Never git checkout/reset/stash/clean without asking.
- UI: icons and colour over text lists (`theme::btn`, `btn_any`, `icon_text_button`, `tinted_icon_button`, `chip_toggle` for on/off, one filled orange action per screen). Type scale 11/12/13/22/28 only. Wallpaper dims behind panels (`wallpaper::dim`), never removed.
- One engine per kind of work (owner): one IDE (Code and Forge), one 3D, one 2D canvas. New work goes into the shared module, not a copy.
- Owner dropped for good: iOS, macOS engine/installers, notarisation, code signing, DRM, Steam Workshop, legal review, machine translation, password reset email, AI assistant, live share, extensions, Live2D, Spine. Keep: Windows installer. Never call the 3D module "Blender".

## State
- Released 0.31.3 (2026-12-03): GitHub release v0.31.3 on FractalStella/kiln-releases, site deployed, installed locally. Earlier: 0.31.2 (2026-12-02), 0.31.0/0.31.1. Branches master and engine pushed.
- 2026-12-05: docs pass (PR #1) and Create new node fix (PR #2) merged. Open question for the owner: the Unity export target cannot be chosen any more (`tab_strip.rs` calls `unity::set_engine(0)` every frame, no UI sets `prefs.engine`).
- Windows build is cross-built (llvm-mingw); never run on a real Windows PC. Engine and C# packs are separate downloads (still 0.30.0).
- Last full run (2026-12-03, `tools/test.sh full`, 616 s): unit tests 1497 pass; every e2e test passes; the one failure (panel_overflow, Studio Record left panel 16 px too wide after icon buttons) was fixed and re-checked alone. A unit test run once hung (texgen and embed tests, 4 threads) and passed on re-run: watch for GPU-contention flakiness.

## Current tasks (nothing else is open; Plans/Gaps.md holds the small leftovers)
1. Owner feedback 2026-12-05 (Forge + Ember; do one group per session, owner-confirmed wording):
   - Ember compiler: (a) `new X()` must emit `X.new()` (now emits a call to `X()` on self: "Function RandomNumberGenerator() not found"); (b) Format must keep access modifiers (private became public); (c) script errors must point at the `.kn` file and line through the existing Ember source map, like TS .map files.
   - Completion: (a) context-aware: nothing where a new name is being written (`private float |`, parameters, method names); (b) Ember method suggestions in snake_case; (c) Esc closes the popup.
   - Editor: (a) undo after deleting a char puts the caret back, no selection; (b) Find highlights its matches; (c) outline button shows active while the outline is on; (d) script list on by default.
   - Files panel: (a) double-click a scene while in Code switches to Scene and opens it; (b) double-click a generated `.gd` opens a read-only GDScript view (brings back "see the GDScript equivalent"); (c) generated `.gd` fold under their `.kn` with an arrow, collapsed by default (like Unity sub-assets).
   - Inspector: drag a node (scene tree, scene view if practical) onto an `@export` field (e.g. `@export var label: Label`) to fill it.
   - Git: the pull toast (bottom right) shows the commit summary, "+N more" when several came in.
2. Unify (owner order 2026-12-03):
   - IDE: DONE. `lang::ide` is the one core ([[Modules/Ide]]). Open: LSP servers and the GDScript/Ember checks behind a provider trait (only `Checker` exists), one shared open-file registry, Forge Play with C# breakpoints.
   - 2D: `ui::canvas2d` exists ([[Modules/Canvas2D]]); Pixel, Tiles, Photo, Vector, Patterns, Rig2d, Particles, Font are on `View2D`. Left: Paint (own wgpu canvas `paint/canvas.rs`), Refboard, desk/mind move onto `View2D`; lift the GPU layer compositor (`gfx/gpu/layer.wgsl`, Paint `GpuDoc`); give rulers/guides/marquee and the `Tool`/`UndoHook` traits real clients (Vector snap grid and Tiles pen grid can use `unit_grid`). Check Space+drag pan against tools that use Space (Rig2d play/stop).
   - 3D: `gfx3d` ([[Modules/Gfx3d]]) holds Cam, Pinhole, gizmo, offscreen target; Pose, Rooms, shader preview, texgen cube and Forge stage use the shared camera. Left, in order: (1) move grid, view cube (scene3d + Forge `viewcube.rs`), picking (`scene3d/picker.rs`, `bvh.rs`) and mesh upload into gfx3d; (2) Pose (`pose.rs` ~760-1010) and Rooms (`rooms.rs` ~1979-2008) orbit/pan/zoom input must call Cam (Rooms convention: eye = c + (sin y cos p, sin p, -cos y cos p) * r, mirrored basis); (3) their painter grid and gizmo drawing go to `gfx3d::gizmo`; (4) shader preview (`shaders/preview.rs`) and texgen cube (`gfx/texgen/cube.rs`, ray march) still own their pipelines; (5) screenshots: `screenshot_every_module` with KILN_SHOTS=dir KILN_SHOT_TABS=model,level,pose,rooms,shaders, compare before and after.
3. Owner decision pending: Q35, exported games' default icon (project icon or no Kiln icon).
4. Not hand-tested (headless only): toolbar buttons and tool rail in a real window, list-select popup, force-3D screen on flat scenes, Files previews for real media, console run of a real C# program, PureRef import in the app, scene-view resize smoothness.

## Release recipe (done for 0.31.0 to 0.31.3)
Tests first. Bump `Cargo.toml` (+ `Cargo.lock`) and `../kiln-site/build.py` VERSION + CHANGES entry; `./install.sh`; `cargo build --profile dist -j 24` and copy `target/dist/kiln-rs` to `dist/kiln-linux-x86_64`; Windows with the gnullvm env of `tools/build_windows.sh` (a second target dir `target-win` lets it run next to the Linux build) and copy the exe to `dist/kiln-windows-x86_64.exe` and `dist/kiln-setup-windows-x86_64.exe`; `dist/kiln-blender-scripts.zip` from `tools/blender`; `git push origin master`; `gh release create vX --repo FractalStella/kiln-releases` with the four files (every release must carry the zip: the updater and Windows setup download it by that name); download into a fresh folder and compare sha256; `cd ../kiln-site && ./deploy.sh fractal`; check the live site shows the version.

## Handy
- One test with the engine: `cargo test --profile quick --lib <name> -- --include-ignored` with `env -u WAYLAND_DISPLAY -u DISPLAY HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off`.
- Screens: `screenshot_every_module` (KILN_SHOTS=dir, KILN_SHOT_TABS=a,b, KILN_SHOT_SIZE=1920x1080), `e2e_forge_review_screens`, `e2e_import_pane_screens` (needs the engine).
- Search with `tools/s.sh PATTERN [path]`. Never give `add_sized` a width smaller than the label. Tests live in tests/unit, never inline.
- Reasons for odd code: Brain/Gotchas, Why, Decisions. Module notes: docs/vault/Modules/<Name>.md (update them in the same commit as the code).
