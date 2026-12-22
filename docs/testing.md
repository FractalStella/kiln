# Testing

CI runs only on request (owner, 2026-12-12): `gh workflow run tests.yml --ref <branch>` (Linux, Windows and the engine group) or a beta dry run; only the compile check (check.yml) runs on every push. Locally, run only the tests for what you changed.

## By part: tools/test.sh
tests/unit mirrors src, and a test's name is its path (src/gfx/rig2d → `gfx::rig2d::`), so a part is a name prefix. Forge's files skip their folder in the name (forge.rs pulls them in with `#[path]`): src/modules/forge/tabs/forge/debug/console.rs → `modules::forge::tabs::forge::console::`; tools/test.sh knows this. A path that matches no test fails.
- `tools/test.sh` (same as `--changed`): the parts changed since origin/release. Docs and tools only: nothing. A module: that module. godot/ or an engine script: `engine`. Anything else (shared code, Cargo.*, build/, tests/unit/support): `all`.
- `tools/test.sh <module>` (rig, paint, ...): src/modules/<module> plus the shared engines it imports (`crate::gfx::*`, `audio`, `formats`, `lang`, `services`).
- `tools/test.sh engine`: Forge, every `e2e_*` test and tools/*_test.sh. Needs the patched engine (`KILN_GODOT`). Some also need: a sound server (PulseAudio or PipeWire; without one the engine prints ALSA errors that fail the test), libEGL (the OpenGL game test), a Linux debug export template (installed, or `KILN_TEST_TEMPLATES=<folder named after the engine version, e.g. 4.8.stable>`), and C# in target/csdata (`KILN_CSHARP_DATA=target/csdata KILN_CSHARP_PACK=<pack> cargo test --profile quick --lib install_csharp_for_the_engine_tests -- --ignored`). On GitHub, .github/workflows/engine_tests.yml sets all of these up, with an engine built there (Bliss-built engines need a newer glibc); beta.yml and tests.yml both use it.
- `tools/test.sh shared`: everything outside src/modules. `window`: the slow whole-app checks. `all`: everything.
- `tools/test.sh src/gfx/rig2d` (or a tests/unit path): that folder or file.
- Window checks and `e2e_*` tests of the chosen part run too. Without an engine they are skipped with a note, except in the `engine` group, which then fails.
- Every test marked `slow` must be in the window list of tools/test.sh; the script stops if one is missing.
- Ignored tests say why: `needs ...` (an engine, a variable, a program, a controller), `slow` (run by `window`), `screenshots`, `renders ...` and `dev tool` (run by hand), `reads a real ...` (a file on your computer), or a known bug in docs/status/broken.md.

## One test
- Engine tests need the patched Godot binary: `KILN_GODOT=<path>`.
- A test file in tests/unit/ is hooked into its module with `#[cfg(test)] #[path = "..."] mod name;`.
- `cargo test --profile quick --lib <name>`.
- Shared UI pieces: `cargo test --profile quick --lib ui::pieces` counts what they replace, per file (tests/unit/ui/pieces_baseline.txt). After removing or moving some, run it with `KILN_LOWER_BASELINE=1` to write the new counts; it refuses if a job's total went up.
- With the engine: `env -u WAYLAND_DISPLAY -u DISPLAY HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off cargo test --profile quick --lib <name> -- --include-ignored`.
- The CI tests on a branch, by hand: `gh workflow run tests.yml --ref <branch>`. Inputs: `-f filter=gfx::` runs only tests whose name holds that text, `-f repeat=10` runs them 10 times after one build and stops at the first failure (to catch rare crashes).

## Screens (no window)
- Every module: `KILN_SHOTS=dir cargo test --release screenshot_every_module -- --ignored` (optional KILN_SHOT_TABS=a,b, which also takes the Home shots wall, wall_project and guide, paint_new for Paint's New texture window alone, prefs for the Preferences window over the wall, colour_wheel for the colour wheel alone in both shapes, and paint_gradient for Paint's gradient presets and preview strip (three shots), and KILN_SHOT_SIZE=1920x1080). Look at the PNGs.
- Every module: `KILN_SHOTS=dir cargo test --release screenshot_every_module -- --ignored` (optional KILN_SHOT_TABS=a,b, which also takes the Home shots wall, wall_project and guide, paint_new for Paint's New canvas window alone (paint_new, paint_new_a4, paint_new_landscape), colour_wheel for the colour wheel alone in both shapes, and paint_gradient for Paint's gradient presets and preview strip (three shots), and KILN_SHOT_SIZE=1920x1080). Look at the PNGs.
- Engine screens: `e2e_forge_review_screens`, `e2e_import_pane_screens` (need the engine).
- Panels: `cargo test --release panel_overflow -- --ignored --nocapture` draws every workspace at 1600x900 and 1280x720 and lists panels and text that do not fit. Scrollable grids and timelines appear in its CUT lines by design.
- Brushes settings: `every_settings_section_fits_its_panel` (in `tools/test.sh window`) opens every section and the search with Kiln's theme, for a fresh brush and for brushes with every setting changed, and fails on a row too wide for the panel (the panel check sees only the first section, unthemed).

- Paint brush edges: `KILN_SHOTS=dir cargo test --release --lib brush_strokes_png -- --ignored` writes brush_strokes.png (hard round strokes from 2 to 130 px, then every ready-made brush).
- Crash test: `cargo test --release monkey -- --ignored` (random input on every module).

## Godot exports
- `KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`. Writes real exports with every feature, imports them in a headless Godot, loads every script, shader, scene and resource, checks the nodes, runs the scenes, plays a clip's sound and a dialogue.

## Engine
- `tools/e2e.sh` (about 10 minutes) and `tools/parity.sh 2d|3d` (pixel comparison with plain Godot).

## With a window (only when the user asks)
- One module: `kiln-rs --tab <id> --auto-shot out.png` (KILN_SCENARIO=1 runs the module's scripted session; Rig 2D needs a file argument). Scripted clicks: KILN_INPUT (docs/tools.md). Also `kiln-rs --probe file` and `kiln-rs --shot in out.png`.
