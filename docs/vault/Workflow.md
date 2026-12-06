# Workflow

- Build + install: `./install.sh` in kiln-rs (release build, installs `kiln-native`). A running Kiln keeps old code: reopen it.
- While working: compile only (`tools/check.sh`, `tools/gdcheck.sh` after engine/host/*.gd and engine/tools/*.gd, `tools/kitcheck.sh` after engine/kit/*.gd or the dialogue addon). One `tools/test.sh full` (unit tests plus the engine e2e tests, about 25 minutes, logs in target/test-logs) when all feature work is done; a single test with the commands in Brain/Now.md "Handy". Screenshots count as test runs.
- NEVER launch the GUI or `--auto-shot` unless the owner allows it.
- Windowless screenshots: `screenshot_every_module` with `KILN_SHOTS=dir`, optional `KILN_SHOT_TABS=a,b` and `KILN_SHOT_SIZE=1920x1080`; engine screens `e2e_forge_review_screens`. Look at the PNGs.
- Master only; local commit after each compiling piece. Push, publish or release only when the owner asks. The release recipe (versions, dist builds for Linux and Windows, GitHub release, site) is in Brain/Now.md.
- Website: every release also updates `../kiln-site/build.py` (VERSION, CHANGES top entry) and runs `./deploy.sh fractal` for https://kiln.genofrac.com. The site folder is not a git repository.
- Parallel builds: the Windows cross build can run next to the Linux build in a second target dir (`target-win`, reflink-copied from `target/x86_64-pc-windows-gnullvm`).

## Godot docs at build time
`build.rs` generates Godot's API lists and class reference (`OUT_DIR/godot_api/`) from Godot 4.7's doc XML, and Forge's node icon atlas (`OUT_DIR/godot_icons/`, 32 px cells, 32 per row) from Godot's editor icon SVGs (resvg). It also writes the credits shown in About (`OUT_DIR/third_party.txt.gz`): `assets/licenses/credits.txt`, Godot's `AUTHORS.md`, the licence texts in `assets/licenses/`, and every shipped crate for the build target with its licence files (`cargo metadata`). It looks in `KILN_GODOT_SRC`, else `../godot-src`, else `target/godot-docs` (fill it with `tools/fetch_godot_docs.sh`). It warns if the docs are not 4.7.

## Release
1. `tools/release.sh X.Y.Z "what changed, for users"`: checks the tree is clean, sets the version in Cargo.toml and Cargo.lock, commits "Version X.Y.Z", makes the annotated tag vX.Y.Z with the notes, asks before pushing.
2. The tag runs `.github/workflows/release.yml`: checks the tag matches Cargo.toml, makes a draft release on FractalStella/kiln-releases with the notes, runs the unit tests, builds Linux and Windows (`dist` profile, Windows natively on a Windows runner) plus the Blender scripts zip, rebuilds the engines only if `engine/patches` changed since the last tag, uploads everything to the draft, checks every file against GitHub's sha256, adds SHA256SUMS.txt and publishes.
3. Needs the `KILN_RELEASES_TOKEN` secret in this repo: a fine-grained token with Contents read and write on FractalStella/kiln-releases only.
4. Still by hand: the website (`../kiln-site`: VERSION + CHANGES in build.py, then `./deploy.sh fractal`) and the C# pack (`tools/package_csharp.sh`, needs ../godot-mono-src).
5. Every release must carry `kiln-blender-scripts.zip`: the updater and the Windows setup download it by that name. Kiln finds the engine in the last 12 kiln-releases releases, so rebuild the engines at least every 12 releases.

## CI (GitHub Actions)
- `ci.yml`: every push to master, Linux: `cargo check` with and without the engine (`--no-default-features --features kiln`), then unit tests (`--profile quick --lib`, no window tests). Software Vulkan from mesa for GPU tests.
- `release.yml`: on a `v*` tag only, the whole release (see Release above).
