# Workflow

- Build + install (by hand): `./install.sh` in kiln-rs (release build, installs `kiln-native`). A running Kiln keeps old code: reopen it.
- While working: compile only (`tools/check.sh`, `tools/gdcheck.sh` after engine/host/*.gd and engine/tools/*.gd, `tools/kitcheck.sh` after engine/kit/*.gd or the dialogue addon). One `tools/test.sh full` (unit tests plus the engine e2e tests, about 25 minutes, logs in target/test-logs) when all feature work is done; a single test with the commands under "One test" below. Screenshots count as test runs.
- NEVER launch the GUI or `--auto-shot` unless the user allows it.
- Windowless screenshots: `screenshot_every_module` with `KILN_SHOTS=dir`, optional `KILN_SHOT_TABS=a,b` and `KILN_SHOT_SIZE=1920x1080`; engine screens `e2e_forge_review_screens`. Look at the PNGs.
- Git: work on a branch, open a pull request to master, CI and the code review agent must pass, then the user decides when to merge and release (CLAUDE.md, Git workflow). Releases: see Release below.
- Website: every release also updates `../kiln-site/build.py` (VERSION, CHANGES top entry) and runs `./deploy.sh fractal` for https://kiln.genofrac.com. The site folder is not a git repository.
- Parallel builds: the Windows cross build can run next to the Linux build in a second target dir (`target-win`, reflink-copied from `target/x86_64-pc-windows-gnullvm`).

## One test
- With the engine: `env -u WAYLAND_DISPLAY -u DISPLAY HOME=target/testhome/one KILN_GODOT=../godot-src/bin/godot.linuxbsd.editor.x86_64 KILN_AUDIO=off cargo test --profile quick --lib <name> -- --include-ignored`.
- Screens: `screenshot_every_module` (KILN_SHOTS=dir, KILN_SHOT_TABS=a,b, KILN_SHOT_SIZE=1920x1080), `e2e_forge_review_screens`, `e2e_import_pane_screens` (needs the engine).

- Windowless checks: `cargo test --release`; screenshots with `KILN_AUDIO=off KILN_SHOTS=dir cargo test --release ui_shots -- --ignored`; the `monkey` crash test and `panel_overflow` the same way.
- One module's screen: `kiln-rs --tab <id> --auto-shot out.png` (add `KILN_SCENARIO=1` for the tab's scripted session; Rig 2D needs a file argument). Also `kiln-rs --probe file` and `kiln-rs --shot in out.png`.

- Panels: `cargo test --release panel_overflow -- --ignored --nocapture` draws every workspace with no window at 1600x900 and 1280x720 and lists panels and text that do not fit. Scrollable grids and timelines appear in its CUT lines by design.
- Godot export check: `KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`. Writes real exports with every feature, imports them in a headless Godot, loads every script, shader, scene and resource, checks the nodes, runs the scenes, plays a clip's sound and a dialogue. No window.

- Engine: `tools/e2e.sh` (about 10 minutes) and `tools/parity.sh 2d|3d` (pixel comparison with plain Godot).

## Godot docs at build time
`build.rs` generates Godot's API lists and class reference (`OUT_DIR/godot_api/`) from Godot 4.7's doc XML, the Godot settings table for Model and World's "All Godot settings" panels (`OUT_DIR/godot_props_table.rs`), and Forge's node icon atlas (`OUT_DIR/godot_icons/`, 32 px cells, 32 per row) from Godot's editor icon SVGs (resvg). It also writes the credits shown in About (`OUT_DIR/third_party.txt.gz`): `assets/licenses/credits.txt`, Godot's `AUTHORS.md`, the licence texts in `assets/licenses/`, and every shipped crate for the build target with its licence files (`cargo metadata`). It looks in `KILN_GODOT_SRC`, else `../godot-src`, else `target/godot-docs` (fill it with `tools/fetch_godot_docs.sh`). It warns if the docs are not 4.7.

## Release
1. `./release.sh X.Y.Z "what changed, for users"` (repo root). Checks the tree is clean, `gh` is signed in and the tag is new; sets the version in Cargo.toml and Cargo.lock; builds Linux (`dist` profile), Windows (llvm-mingw cross build, `tools/build_windows.sh`) and the Blender scripts zip; rebuilds both engines only if `engine/patches` changed since the last tag (`--engine` / `--no-engine` to force); writes SHA256SUMS.txt. Then it asks; on y it commits "Version X.Y.Z", tags vX.Y.Z with the notes, pushes, uploads to a draft on FractalStella/kiln-releases, checks every upload against GitHub's sha256 and publishes it as latest. On n nothing is committed (undo with `git checkout -- Cargo.toml Cargo.lock`).
2. Still by hand: the website (`../kiln-site`: VERSION + CHANGES in build.py, then `./deploy.sh fractal`) and the C# pack (`tools/package_csharp.sh`, needs ../godot-mono-src).
3. Every release must carry `kiln-blender-scripts.zip`: the updater and the Windows setup download it by that name. Kiln finds the engine in the last 12 kiln-releases releases, so rebuild the engines at least every 12 releases.
4. Later, CI: `.github/workflows/release.yml` does the same on GitHub's machines (Windows built natively). It only runs by hand for now (Actions, release, Run workflow, pick the tag) and needs the `KILN_RELEASES_TOKEN` secret: a fine-grained token with Contents read and write on FractalStella/kiln-releases only. To switch over: add the secret, set its trigger back to `push: tags: ["v*"]`, and make release.sh stop after pushing the tag.

## CI (GitHub Actions)
- `check.yml`: every push, Linux: `cargo check` with and without the engine.
- `tests.yml`: when a pull request to master is marked ready for review, or by hand (`gh workflow run tests.yml --ref <branch>`): unit tests on Linux and Windows.
- `release.yml`: the whole release on GitHub, started by hand only for now (see Release above).
