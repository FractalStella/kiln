# Testing

CI runs every test on each pull request to release or master; locally, run only the tests for what you changed.

## One test
- Engine tests need the patched Godot binary: `KILN_GODOT=<path>`.
- A test file in tests/unit/ is hooked into its module with `#[cfg(test)] #[path = "..."] mod name;`.
- `cargo test --profile quick --lib <name>`.
- With the engine: `env -u WAYLAND_DISPLAY -u DISPLAY HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off cargo test --profile quick --lib <name> -- --include-ignored`.
- The CI tests on a branch, by hand: `gh workflow run tests.yml --ref <branch>`.

## Screens (no window)
- Every module: `KILN_SHOTS=dir cargo test --release screenshot_every_module -- --ignored` (optional KILN_SHOT_TABS=a,b, which also takes paint_new for Paint's New texture window alone, and KILN_SHOT_SIZE=1920x1080). Look at the PNGs.
- Every module: `KILN_SHOTS=dir cargo test --release screenshot_every_module -- --ignored` (optional KILN_SHOT_TABS=a,b, which also takes colour_wheel for the colour wheel alone in both shapes, and paint_gradient for Paint's gradient presets and preview strip (three shots), and KILN_SHOT_SIZE=1920x1080). Look at the PNGs.
- Engine screens: `e2e_forge_review_screens`, `e2e_import_pane_screens` (need the engine).
- Panels: `cargo test --release panel_overflow -- --ignored --nocapture` draws every workspace at 1600x900 and 1280x720 and lists panels and text that do not fit. Scrollable grids and timelines appear in its CUT lines by design.

- Paint brush edges: `KILN_SHOTS=dir cargo test --release --lib brush_strokes_png -- --ignored` writes brush_strokes.png (hard round strokes from 2 to 130 px, then every ready-made brush).
- Crash test: `cargo test --release monkey -- --ignored` (random input on every module).

## Godot exports
- `KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`. Writes real exports with every feature, imports them in a headless Godot, loads every script, shader, scene and resource, checks the nodes, runs the scenes, plays a clip's sound and a dialogue.

## Engine
- `tools/e2e.sh` (about 10 minutes) and `tools/parity.sh 2d|3d` (pixel comparison with plain Godot).

## With a window (only when the user asks)
- One module: `kiln-rs --tab <id> --auto-shot out.png` (KILN_SCENARIO=1 runs the module's scripted session; Rig 2D needs a file argument). Scripted clicks: KILN_INPUT (docs/tools.md). Also `kiln-rs --probe file` and `kiln-rs --shot in out.png`.
