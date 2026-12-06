# Now (2026-12-05) - the only handover. Read this, then [[Tokens]]. Overwrite, never append history (history is Brain/Log and git).

## Rules from the owner
- Compile only while working (`tools/check.sh`; `tools/gdcheck.sh` after engine/host/*.gd and engine/tools/*.gd; `tools/kitcheck.sh` after engine/kit/*.gd or the dialogue addon). ONE unthrottled `tools/test.sh full` when all feature work is done; screenshots count as test runs. No agents. Never launch the GUI.
- Commit locally after each finished piece that compiles. Push, publish and release ONLY when the owner asks. Never git checkout/reset/stash/clean without asking.
- UI: icons and colour over text lists (`theme::btn`, `btn_any`, `icon_text_button`, `tinted_icon_button`, `chip_toggle` for on/off, one filled orange action per screen). Type scale 11/12/13/22/28 only. Wallpaper dims behind panels (`wallpaper::dim`), never removed.
- One engine per kind of work (owner): one IDE (Code and Forge), one 3D, one 2D canvas. New work goes into the shared module, not a copy.
- Owner dropped for good: iOS, macOS engine/installers, notarisation, code signing, DRM, Steam Workshop, legal review, machine translation, password reset email, AI assistant, live share, extensions, Live2D, Spine. Keep: Windows installer. Never call the 3D module "Blender".

## State
- Released 0.31.3 (2026-12-03): GitHub release v0.31.3 on FractalStella/kiln-releases, site deployed, installed locally. Earlier: 0.31.2 (2026-12-02), 0.31.0/0.31.1. Branches master and engine pushed.
- 2026-12-05: docs pass (PR #1) and Create new node fix (PR #2) merged. Unity export removed 2026-12-06 (owner): Godot only.engine`).
- Windows build is cross-built (llvm-mingw); never run on a real Windows PC. Engine and C# packs are separate downloads (still 0.30.0).
- Last full run (2026-12-03, `tools/test.sh full`, 616 s): unit tests 1497 pass; every e2e test passes; the one failure (panel_overflow, Studio Record left panel 16 px too wide after icon buttons) was fixed and re-checked alone. A unit test run once hung (texgen and embed tests, 4 threads) and passed on re-run: watch for GPU-contention flakiness.

## Current tasks (nothing else is open; Plans/Gaps.md holds the small leftovers)
1. Owner feedback 2026-12-05: DONE on branch tasks-forge-feedback (log 2026-12-05), compiled and unit-tested, NOT hand-tested in a window. Left: drag a node out of the scene view onto an `@export` field (scene-tree drag already works); needs an owner decision on the gesture, since dragging in the view moves objects and clicking selects.
2. Architecture review (owner order 2026-12-05): merge code that does the same job, split src by what it does. Map, merge list and order in [[Architecture]]. Review done, `Language` trait designed (build Output + Runners, generic tree, tree-sitter decided, Ember C#-style read by Roslyn + our GDScript writer), nothing moved yet; waiting for the owner to approve the target tree. Steps 3D/2D below fold into it.
3. Web export pages (owner 2026-12-06): `kiln-loader.js` + fullscreen/framed/embed/landing, readable code; plan in [[Architecture]] (Web export pages). Open: names OK? include send/on in v1?
4. Tests (owner 2026-12-05): split unit tests so only the relevant ones run for a change, instead of the whole suite. Do not run tests until then.
5. Unify (owner order 2026-12-03):
   - IDE: DONE. `lang::ide` is the one core ([[Modules/Ide]]). Open: LSP servers and the GDScript/Ember checks behind a provider trait (only `Checker` exists), one shared open-file registry, Forge Play with C# breakpoints.
   - 2D: `ui::canvas2d` exists ([[Modules/Canvas2D]]); Pixel, Tiles, Photo, Vector, Patterns, Rig2d, Particles, Font are on `View2D`. Left: Paint (own wgpu canvas `paint/canvas.rs`), Refboard, desk/mind move onto `View2D`; lift the GPU layer compositor (`gfx/gpu/layer.wgsl`, Paint `GpuDoc`); give rulers/guides/marquee and the `Tool`/`UndoHook` traits real clients (Vector snap grid and Tiles pen grid can use `unit_grid`). Check Space+drag pan against tools that use Space (Rig2d play/stop).
   - 3D: `gfx3d` ([[Modules/Gfx3d]]) holds Cam, Pinhole, gizmo, offscreen target; Pose, Rooms, shader preview, texgen cube and Forge stage use the shared camera. Left, in order: (1) move grid, view cube (scene3d + Forge `viewcube.rs`), picking (`scene3d/picker.rs`, `bvh.rs`) and mesh upload into gfx3d; (2) Pose (`pose.rs` ~760-1010) and Rooms (`rooms.rs` ~1979-2008) orbit/pan/zoom input must call Cam (Rooms convention: eye = c + (sin y cos p, sin p, -cos y cos p) * r, mirrored basis); (3) their painter grid and gizmo drawing go to `gfx3d::gizmo`; (4) shader preview (`shaders/preview.rs`) and texgen cube (`gfx/texgen/cube.rs`, ray march) still own their pipelines; (5) screenshots: `screenshot_every_module` with KILN_SHOTS=dir KILN_SHOT_TABS=model,level,pose,rooms,shaders, compare before and after.
6. Owner decision pending: Q35, exported games' default icon (project icon or no Kiln icon).
7. Not hand-tested (headless only): toolbar buttons and tool rail in a real window, list-select popup, force-3D screen on flat scenes, Files previews for real media, console run of a real C# program, PureRef import in the app, scene-view resize smoothness.

## Release recipe (done for 0.31.0 to 0.31.3)
Tests first. Bump `Cargo.toml` (+ `Cargo.lock`) and `../kiln-site/build.py` VERSION + CHANGES entry; `./install.sh`; `cargo build --profile dist -j 24` and copy `target/dist/kiln-rs` to `dist/kiln-linux-x86_64`; Windows with the gnullvm env of `tools/build_windows.sh` (a second target dir `target-win` lets it run next to the Linux build) and copy the exe to `dist/kiln-windows-x86_64.exe` and `dist/kiln-setup-windows-x86_64.exe`; `dist/kiln-blender-scripts.zip` from `tools/blender`; `git push origin master`; `gh release create vX --repo FractalStella/kiln-releases` with the four files (every release must carry the zip: the updater and Windows setup download it by that name); download into a fresh folder and compare sha256; `cd ../kiln-site && ./deploy.sh fractal`; check the live site shows the version.

## Handy
- One test with the engine: `cargo test --profile quick --lib <name> -- --include-ignored` with `env -u WAYLAND_DISPLAY -u DISPLAY HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off`.
- Screens: `screenshot_every_module` (KILN_SHOTS=dir, KILN_SHOT_TABS=a,b, KILN_SHOT_SIZE=1920x1080), `e2e_forge_review_screens`, `e2e_import_pane_screens` (needs the engine).
- Search with `tools/s.sh PATTERN [path]`. Never give `add_sized` a width smaller than the label. Tests live in tests/unit, never inline.
- Reasons for odd code: Brain/Gotchas, Why, Decisions. Module notes: docs/vault/Modules/<Name>.md (update them in the same commit as the code).
