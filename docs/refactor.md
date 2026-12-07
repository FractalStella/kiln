# Refactor: mandatory tasks

Every task here must be done as part of the refactor (the architecture review). Each one is approved. When a task is finished, delete it here; the commit message says how.

The refactor ships as a breaking release. Kiln is in closed beta with no users yet, so anything may change: file names in releases, file formats, settings, ids, even generated art (noise, hash and random functions may be merged or replaced).

## Use the git program instead of git2

Kiln does git through git2 (libgit2, built with vendored OpenSSL and libssh2: three C libraries compiled into Kiln). Switch to the `git` program, like GitHub Desktop and VS Code.

Behaviour:
- **Linux:** the first time git is needed (Git Tracker, or a project with a `.git` folder), Kiln runs `git --version` in the background.
  - Found: everything works with the user's own git, SSH keys and saved logins.
  - Missing or too old: the git features show one card instead ("Git isn't installed. Install it, then press Check again."), with the install command for the distribution read from /etc/os-release (Ubuntu/Debian `sudo apt install git`, Fedora `sudo dnf install git`, Arch `sudo pacman -S git`, openSUSE `sudo zypper install git`), a Copy button and Check again. Kiln never installs it itself. The rest of Kiln keeps working.
- **Windows:** Kiln downloads MinGit (Git for Windows' minimal build made for apps to ship) on first use, like the engine: one pinned version checked against its SHA256, unpacked into Kiln's data folder, used only by Kiln. MinGit is GPLv2: credit it in assets/licenses and point to its source.
- Status checks run in the background, never every frame.
- Logins come from git itself (SSH keys, SSH agent, credential helpers). GitHub sign-in stays only for the GitHub API (issues, pull requests, repository list).
- Kiln's own file merging (src/modules/projects/kiln_merge.rs) runs as a git merge driver set up in the project (.gitattributes), so it works for any git merge.

Code to change:
- every git2 call (src/modules/projects/{core,vcs,history,net,cloud}.rs, src/modules/code/{history,files}.rs, src/ui/code/git.rs, src/modules/engine/project/git_dock.rs, src/modules/engine/assets/library_bar.rs, src/modules/teamtab.rs, src/app/overview.rs, src/project/{team,workspace}.rs);
- the login code in src/modules/projects/net.rs (`callbacks`, `cb`, `ssh_key_files`);
- the two `git` program calls in src/modules/engine/project/newgame.rs (keep, but through the same new git layer).

Lines to remove or change when done:
- Cargo.toml: `git2 = { version = "0.20", default-features = false, features = ["vendored-libgit2", "https", "ssh", "vendored-openssl"] }`.
- docs/dependencies.md: the `git2` row in the crate table; the `git` row under "Used only if installed" (becomes: git, required, all git features; installed by the user on Linux). Add MinGit under "Downloaded by Kiln when needed".
- docs/modules/old/Projects.md: "Git is built in (git2, vendored libgit2 + openssl, https only)." becomes "Git runs through the git program (MinGit on Windows)."

Also: once the git program is used, replace util/textmerge.rs (a line-by-line table that gives up on files over about 2,500 lines and uses a lot of memory) with `git merge-file`, git's own 3-way text merge.
## Use anyhow for errors everywhere
use anyhow everywhere (the usual choice for a Rust application): replace the ~420 `Result<_, String>` in ~135 files with `anyhow::Result` and `.context(...)`, module by module during the architecture review. A specific error type (thiserror) only where code must tell errors apart; ask before adding that crate.

## Delete the self-hosted server
src/services/server/ (with admin.html), the --serve branch in src/main.rs, Forge's Online page (engine/core/studio.rs online_ui) and its mentions in hub.rs, kit_samples.rs and project/web.rs, the KilnOnline Kit package (engine/kit/online.gd), their tests (tests/unit/services/server, tests/kit_fixture/tests/online_runner.gd, lines in e2e.rs and shots.rs), and the crates argon2 and rustls (update docs/dependencies.md and the openssl line).

## Replace md5 with sha2
md5 only makes short ids and names in Forge (src/modules/engine/project/merge.rs, engine/assets/parts.rs, engine/project/web.rs, engine/core/studio.rs). sha2 is already a dependency (download checks) and does the same job, so use it there and drop md5. Existing files keep their ids; only new ones look different.
Lines to remove when done: Cargo.toml `md5` (and its place in the `m-engine` feature list); docs/dependencies.md the `md5` row.

## Kiln's own export templates for every platform
Export templates are the per-platform "player" Forge packs with a game when exporting. Kiln builds its own from the patched engine (tools/build_templates.sh, tools/slim_templates.sh) so exported games run on the same engine as in Forge, but today only for Linux (release, debug, slim 2D) and optionally Windows. Web and Android exports fall back to Godot's official templates (plain Godot, about 1 GB, not checksummed), and Kiln's zip is built and uploaded by hand to kiln.genofrac.com/downloads (still 0.30.0).
- Build Kiln templates for every platform Forge exports: Linux, Windows, web (needs Emscripten) and Android (needs the Android SDK), plus the slim 2D variants.
- release.sh builds them when engine/patches changed (like the engines) and uploads them to kiln-releases; Forge finds them there like the engine (src/modules/engine/host/engine_dl.rs), checked against GitHub's SHA256.
- Remove the official templates fallback (the godot-builds URL in src/modules/engine/project/export.rs ~131) and the hand-uploaded zip (KILN_TEMPLATES_URL and KILN_TEMPLATES_SHA256 in export.rs ~178; the file on kiln.genofrac.com/downloads).
Lines to remove or change when done: docs/dependencies.md the two "Export templates" rows become one row "Export templates, Kiln build | kiln-releases | SHA256 from GitHub | exporting games".

## Pin and checksum every download
Every program Kiln downloads must be one pinned version checked against its SHA256 before use. Not yet: Roslyn language server and the .NET SDK (version only), butler ("latest"), ffmpeg on Windows (BtbN "latest" GPL: switch to one pinned, dated LGPL build; src/platform/ffmpeg.rs WIN_ZIP). steamcmd cannot be pinned (Valve only publishes the latest; it updates itself): note that in the UI or docs. The official Godot templates are removed by the templates task.
Lines to change when done: docs/dependencies.md, the "Checked" column of each row.

## Build and publish the C# pack with each release
The C# pack (Godot's .NET build, its export templates, NuGet packages) is built by hand with tools/package_csharp.sh and is still 0.30.0. release.sh builds it when engine/patches changed (like the engines and templates) and uploads it to kiln-releases. Users still download it only the first time they use C# (src/services/csharp/install.rs), checked against GitHub's SHA256.
Lines to change when done: docs/dependencies.md the C# pack version; release.sh ("Still by hand: ... the C# pack").

## No personal paths
Every script or test that needs something outside the repo (engine binary, Godot source, toolchain) reads it from an environment variable and stops with a clear message when it is missing (`set KILN_GODOT to the engine binary`), never a guessed path. Today: tools/engine_harness.py and tools/view_parity.py (engine), tools/package.sh (engine), tools/package_csharp.sh (Godot .NET source, llvm-mingw), tools/build_windows.sh and release.sh (llvm-mingw). Tests that read files from a personal project get a small fixture in tests/data instead, or are removed: tests/unit/formats/import/gltf_rig/{tests.rs,export_fixture.rs} read /home/fractal/Projects/godot/projects/Halloween2026SV. Each test that needs special flags or variables says how to run it in a comment above it.
The engine tests in tools/ (kit_test.sh, xform_test.sh, stage_view_test.sh, content_test.sh, through engine_harness.py) become part of the test split (docs/status/tasks.md), so CI runs them.

## Named text sizes
Text sizes are written as raw numbers all over the code (`FontId::proportional(13.0)`; the type scale test allows 11, 12, 13, 16, 22 and 28). Add named constants in the theme, one per role in docs/design.md (`text::SMALL` 11, `text::BODY` 13, `text::TITLE` 22, `text::DISPLAY` 28), replace every raw size with them, and decide which role each use of 12 and 16 becomes. Then make tests/unit/ui/type_scale.rs check for the constants instead of a list of numbers.

## Named colours
The code writes 653 raw colours (`Color32::from_rgb(...)`), and the theme has near-duplicates (eight near-black backgrounds, three oranges, two greens, some modules with their own copy of EMBER). Once the palette in docs/design.md is approved: make each role a named constant in the theme (`TEXT`, `SURFACE`, `ACCENT`...), replace every raw colour and old name (BONE*, INK*, PANEL_BG, CARD*, WELL, FRAME, GOLD, MOSS, TEAL, *_FILL) with a role. No raw colour may remain in the code; add a test that fails when one comes back.

## Icons are chosen, not guessed
`theme::infer_glyph` guesses each button's icon from its label words, for every button on every frame (lowercasing and building strings each time), and icons are drawn by name strings (`theme::glyph(painter, "plus", ...)`). Add an `Icon` enum, one value per icon in the icon atlas (the build script can generate it with the atlas); `theme::glyph` takes an `Icon`; every button passes its icon (`theme::btn(ui, Icon::Export, "Export PNG")`). About 1,360 button calls: about 1,000 have a fixed label, so a script fills in what infer_glyph picks today; about 350 build their label at run time and need their icon chosen by hand. Then delete infer_glyph. Do it on its own branch and pull request. Also remove the icon wells (`forge_ui::well`, icons in a recessed square): icons stand on their own (docs/design.md).

## Named sizes and spacing
UI sizes are raw numbers (button icon space 22.0, padding, corner radius 6.0, row height 28.0...). Define them in docs/design.md, make each a named constant in the theme, and replace the raw numbers (docs/coding.md: no magic numbers). Spacing already has a scale in docs/design.md: round today's gaps to it (6 to 8; 10, 12 and 14 to 16; 18 and 20 to 16 or 24, inside a group or between groups).

## One UI kit
Two widget kits live side by side: `src/ui/theme/` and `src/ui/forge_ui.rs` (both have a `card`, sections, tooltips...). Merge them into one kit that follows docs/design.md, and move every screen to it.

## Shared library: everyone reads, changes go through its functions
Modules get a read-only view of `Shared::textures`; adding, updating, renaming and removing go through `Shared` methods that record their own events; remove the per-frame comparison (`sync_events`), which also misses edits that forget to bump `rev`. 51 direct uses to move. Do it with the shared assets library task (docs/status/tasks.md).

## One way to run games
Games can still run inside Kiln (the old in-process fallback, `KILN_GAME_INPROC=1`, `engine::inproc()`) besides their own engine process. Bring its two extras to the normal mode (Move/Rotate/Scale in the Game tab, profiler watch expressions), or ask the user to drop them, then delete the fallback.

## One path per module
`src/lib.rs` re-exports moved modules under their old names (`crate::theme` and `crate::ui::theme` are the same). Remove the old names so every module has one path.

## One glTF writer
`modules/scene3d/glb.rs` and `formats/export.rs` (with `formats/export/gltf.rs`) each build glTF/GLB files with their own `Bin` buffer (data, views, accessors). Keep one writer in `formats/` and have Model call it. Check first whether the `gltf-json` crate (MIT/Apache) can replace the hand-built JSON.

## Safe saves everywhere
About 200 `std::fs::write` calls in src/ write files the user owns. Move them to `util::files::save_file` (docs/coding.md), module by module during the folder review.

## No macOS branches
Kiln runs on Windows and Linux only. Remove the leftover `cfg!(target_os = "macos")` branches (engine/project/export.rs, project_menu.rs, web.rs, projects/release.rs, app/shell.rs); where one opens a file or folder, call `platform::open_target`. Check first that a branch is not about exporting games to Mac.
