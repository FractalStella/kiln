# Testing

CI runs every test on each pull request to release or master; locally, run only the tests for what you changed.

## By part: tools/test.sh
tests/unit mirrors src, and a test's name is its path (src/gfx/rig2d → `gfx::rig2d::`), so a part is a name prefix.
- `tools/test.sh` (same as `--changed`): the parts changed since origin/release. Docs and tools only: nothing. A module: that module. godot/ or an engine script: `engine`. Anything else (shared code, Cargo.*, build/, tests/unit/support): `all`.
- `tools/test.sh <module>` (rig, paint, ...): src/modules/<module> plus the shared engines it imports (`crate::gfx::*`, `audio`, `formats`, `lang`, `services`).
- `tools/test.sh engine`: Forge, every `e2e_*` test and tools/*_test.sh. Needs the patched engine (`KILN_GODOT`).
- `tools/test.sh shared`: everything outside src/modules. `window`: the slow whole-app checks. `all`: everything.
- `tools/test.sh src/gfx/rig2d` (or a tests/unit path): that folder or file.
- Window checks and `e2e_*` tests of the chosen part run too; engine tests are skipped with a note when there is no engine.
- Ignored tests say why: `needs ...` (an engine, a variable, a program), `slow` (run by `window`), `screenshots`, or `dev tool` (run by hand).

## One test
- Engine tests need the patched Godot binary: `KILN_GODOT=<path>`.
- A test file in tests/unit/ is hooked into its module with `#[cfg(test)] #[path = "..."] mod name;`.
- `cargo test --profile quick --lib <name>`.
- With the engine: `env -u WAYLAND_DISPLAY -u DISPLAY HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off cargo test --profile quick --lib <name> -- --include-ignored`.
- The CI tests on a branch, by hand: `gh workflow run tests.yml --ref <branch>`.

## Screens (no window)
- Every module: `KILN_SHOTS=dir cargo test --release screenshot_every_module -- --ignored` (optional KILN_SHOT_TABS=a,b and KILN_SHOT_SIZE=1920x1080). Look at the PNGs.
- Engine screens: `e2e_forge_review_screens`, `e2e_import_pane_screens` (need the engine).
- Panels: `cargo test --release panel_overflow -- --ignored --nocapture` draws every workspace at 1600x900 and 1280x720 and lists panels and text that do not fit. Scrollable grids and timelines appear in its CUT lines by design.

- Crash test: `cargo test --release monkey -- --ignored` (random input on every module).

## Godot exports
- `KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`. Writes real exports with every feature, imports them in a headless Godot, loads every script, shader, scene and resource, checks the nodes, runs the scenes, plays a clip's sound and a dialogue.

## Engine
- `tools/e2e.sh` (about 10 minutes) and `tools/parity.sh 2d|3d` (pixel comparison with plain Godot).

## With a window (only when the user asks)
- One module: `kiln-rs --tab <id> --auto-shot out.png` (KILN_SCENARIO=1 runs the module's scripted session; Rig 2D needs a file argument). Scripted clicks: KILN_INPUT (docs/tools.md). Also `kiln-rs --probe file` and `kiln-rs --shot in out.png`.
