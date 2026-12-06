# Untested: only compiled, or only tested headless

Never claim these work. Add a line the same turn something is skipped, stubbed or not checked; delete it once checked and say how in the commit message.

## Never used in a real window (headless tests only)
- Forge toolbar buttons and tool rail, the centred pill, list-select popup, force-3D screen on flat scenes, scene-view resize smoothness.
- Forge feedback 2026-12-05 (branch tasks-forge-feedback).
- Files previews for real media; PureRef .pur import in the app; the Game chip.
- Console run of a real C# program (e2e passes against real dotnet).
- The five newly shipped examples (Pose, Rooms, Rig, Model, Assets).

## Never run on real Windows
- The Windows build (cross-built with llvm-mingw). Engine and C# packs are separate downloads, still 0.30.0.
- The exe icon (ICO with PNG entries, generated from `assets/icons/kiln.svg`), pixel-checked only.

## Written, never run
- CI (2026-12-06): ci.yml ran on PR #4 (Linux compile both editions and unit tests). It is now split into check.yml (compile on every push) and tests.yml (tests on ready for review or by hand, Linux and Windows); the split and the Windows test job never ran. GPU tests on the Windows runner have no GPU and may fail.
- `install.sh` engine lookup (2026-12-06): finds the engine in KILN_GODOT_BUILD, then ../godot-src, then ../kiln-godot-linux-src (where build_engine_linux.sh builds). Syntax-checked only.
- `./release.sh` (2026-12-06): tested only in a throwaway clone with fake cargo/gh/build tools (flow, undo, checksums). `--engine` cross-builds the Windows engine with `use_mingw=yes use_llvm=yes`, never tried.
- `release.yml`: manual-only, YAML-checked. Unknown: `dist` build time and memory on GitHub runners, the native Windows build, the `KILN_RELEASES_TOKEN` secret, `tools/build_engine_linux.sh` on a runner.

## Tests changed, not run
- unwrap_grid on faces with tied longest edges (2026-12-06): picks the most horizontal edge, pointing right. Compiled; the failing CI test every_flat_layout_shows_the_picture_the_right_way_up should pass on the next CI run. Lightmap packing (same function) gets the same orientation change.
- Forge Stage help without the Guide tab (2026-12-06): the help window e2e test now loops over 2 tabs. Compiled, not run.
- Emptying ember.txt (2026-12-06): docs test, e2e reference-pages test and the shots list now use `cmd:battle` instead of `guide:*`/`kw:*` pages. Compiled (`cargo check --tests`), not run.

## Agents
- `.claude/agents/` (2026-12-06): code-reviewer, design-reviewer, explorer and architect are written, never run.

## Compiled, tests not run (no tests until the test split)
- Godot API at build time (2026-12-05): `build.rs` output checked against the old files (lists identical or same lines, docs identical to Godot 4.7; `classes` now Godot 4.7's documented classes). Unit tests not run.
- Examples on the fly (2026-12-05): `shell::audit::every_example_opens_with_its_work` not run.
