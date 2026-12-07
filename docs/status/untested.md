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
- `tools/release.sh` (2026-12-06): tested only in a throwaway clone with fake cargo/gh/build tools (flow, undo, checksums). `--engine` cross-builds the Windows engine with `use_mingw=yes use_llvm=yes`, never tried.
- `release.yml`: manual-only, YAML-checked. Unknown: `dist` build time and memory on GitHub runners, the native Windows build, the `KILN_RELEASES_TOKEN` secret, `tools/build_engine_linux.sh` on a runner.

## Tests changed, not run
- Forge Stage help without the Guide tab (2026-12-06): the help window e2e test now loops over 2 tabs. Compiled, not run.
- Emptying ember.txt (2026-12-06): docs test, e2e reference-pages test and the shots list now use `cmd:battle` instead of `guide:*`/`kw:*` pages. Compiled (`cargo check --tests`), not run.

## Engine version check (2026-12-06)
- tools/build_engine.sh (patches + incremental build + bin/kiln-patches.txt) never run; build_engine_linux.sh and build_engine_windows.sh now call it. Forge's "built for another Kiln version" message is compiled only; engines built before this have no kiln-patches.txt, so they are never flagged.

## Agents
- `.claude/agents/` (2026-12-06): code-reviewer, design-reviewer, explorer and architect are written, never run.

## Compiled, tests not run (no tests until the test split)
- Godot API at build time (2026-12-05): build script output checked against the old files (lists identical or same lines, docs identical to Godot 4.7; `classes` now Godot 4.7's documented classes). Unit tests not run.
- Examples on the fly (2026-12-05): `shell::audit::every_example_opens_with_its_work` not run.
- SVG pictures through resvg (2026-12-07): replaced the hand-written svgprev.rs; compiled only. Its old tests (tests/unit/util/svg) run in CI; Vector's preview and Forge's SVG thumbnails not looked at on screen.
- One WAV writer, reading through symphonia only (2026-12-07): compiled only; the music, sound bank and wave editor tests run in CI. 16-bit sound bank and wave editor files now round like Music's (negatives reach -32768) instead of truncating.
- git program instead of git2 (2026-12-07, branch refactor): every git job runs `git` (src/platform/git.rs); compiled only, the git tests (tests/unit/modules/projects, platform/git, ui/code, app/overview) never ran. Never tried by hand: clone/pull/push with SSH and credential helpers, the merge driver (`kiln --git-merge-driver`, set up in .git/config and .git/info/attributes), the MinGit download and its "git missing" note on Windows, the Linux note (install command from /etc/os-release, Copy, Check again), history rewrite (now a cherry-pick replay in a detached checkout).
- anyhow everywhere (2026-12-07, branch refactor): every `Result<_, String>` outside src/services/server became `anyhow::Result`, mostly by script; compiled in both editions with tests, no test ran. Error texts shown to the user now print the whole chain (`{e:#}`), so some messages may read longer or differently; not looked at on screen.
- Kiln export templates for every platform (2026-12-07, branch refactor): tools/build_templates.sh now builds Linux, Windows, web, Android and slim 2D Linux/Windows, and release.sh uploads them as kiln-templates-desktop.zip, kiln-templates-web.zip and kiln-templates-android.zip; Forge downloads them from kiln-releases (export.rs install_pack). Never run: the build scripts (no engine source, Emscripten or Android SDK here; the web/Android output file names follow Godot's build docs), the download (no release has the zips yet, so exports need a release built with --engine first), the slim 2D toggle for Windows presets. Compiled only.
- GIF and APNG export through the gif and png crates (2026-12-07): compiled only; animenc tests run in CI. APNG frames are now compressed one after another (png crate) instead of in parallel: if big exports get slow, set the encoder to Compression::Fast.
- Word (.docx) and XLIFF import on roxmltree (2026-12-07): compiled only; docx and loc_extra tests run in CI. Not tried on real Word files.
- Vector's SVG import on usvg (2026-12-07): compiled only; Vector's SVG tests run in CI. Not tried on real files from other programs (Inkscape, Illustrator, Figma).
- Merge clashes asked, not decided (2026-12-07, branch refactor): Git Tracker's conflict panel (Fix by hand, Mark as fixed, the new Keep mine / Use theirs that keep the other side's other work) never seen on screen; the command-line driver tried once by hand with a demo repository. All 78 Git Tracker tests (modules::projects, with the 23 merge cases in tests/unit/modules/projects/vcs/merge_tests.rs) passed here on Linux, Kiln Studio edition; not run on Windows.
- Tokens in the system password store through keyring-core (2026-12-07): compiled on Linux only; the Windows code is first compiled by the Windows CI job. Not tried with a real keyring. Check: a new GitHub sign-in is saved and survives a restart; a token saved by the old code (secret-tool on Linux, DPAPI on Windows) still opens and moves to the store on the next save; a locked keyring does not freeze Kiln (5 s limit).
- One safe save on tempfile (2026-12-07): compiled only. Saves now also create missing folders. Check on Windows: saving over a file open in another program, and over a read-only file (should refuse).
- PNG helpers merged into util::imgfmt (2026-12-07): compiled only. Same compression settings as before for each caller.
- Review fixes on PR #4 (2026-12-07): compiled only. New files saved through save_file get 0644 on Linux (tempfile makes them 0600); unb64_lossy decodes a cut-off end again; GIF first frame through the gif crate (weezl dropped); impossible dates like 2026-02-31 now give no date in Board, Jams and Database formulas (the old code rolled them into March).
- release.sh skips the web and Android templates when only desktop patches changed (2026-12-07, branch refactor): rule tried on sample file lists only, never in a real release. Build toolkits fetched on first use by tools/build_templates.sh: emsdk at the version read from the engine source, and Google's Android command-line tools into ../toolchains. Never run (dl.google.com is blocked here): the SHA256 of commandlinetools-linux-11076708_latest.zip is the one Google publishes and was not computed here; if it is wrong the script stops with "checksum differs".
- Merged into release unreviewed (pull request #5, branch refactor, 2026-12-07): the user reviews these in the beta.
  - Git program instead of git2: Git Tracker on a real project (status, commit, pull, push, branches, history rewrite, submodules), clone with SSH and with a credential helper, the "git missing" note on Linux (install command, Copy, Check again) and on Windows (Download git: MinGit 2.56.1.2), the removed SSH passphrase field.
  - Kiln's merge as git's merge driver: set up locally in .git/config and .git/info/attributes; a command-line `git merge` in a Kiln project.
  - Merge clashes: the conflict panel in Git Tracker (Keep mine / Use theirs keep the other side's other work, Fix by hand opens Code, Mark as fixed, Cancel the merge), its texts, and a pull that stops on a clash.
  - anyhow everywhere: error messages now show the whole cause and may read longer; look at a few failures (a bad file import, an offline pull, a failed export).
  - Export templates: the Build page buttons (one per pack: Linux and Windows, the web, Android; no sizes on them, the size shows when the download starts), the export window downloading the pack it needs, the slim 2D toggle on Windows presets.
  - Release side: tools/build_templates.sh (all platforms, toolkits fetched into ../toolchains, Google's licences shown to accept), release.sh (three template packs, web and Android rebuilt only when a patch can reach them). Run once with --engine before anyone exports: no release has the new packs yet.
  - New build tools in docs/dependencies.md: Emscripten and the Android SDK (with Java 17), fetched only on the release machine.
- Git missing note everywhere and whole-file merges through git merge-file (2026-12-07, pull request #6, merged into release unreviewed): the note (forge_ui::git_missing) now also shows in Forge's git dock (which said "not tracked with git" without git), at the top of Code's file tree in a git folder, and in the home overview's git card; never seen on screen. Team (name from git) and the asset library's "last changed" stay silent without git on purpose. Text files are now merged by git merge-file; Kiln's line table when git calls neighbouring-line edits a clash or cannot run. Windows uses git on PATH when Kiln's MinGit is not downloaded (lets Git for Windows users skip the download). Merged before review; the full Linux and Windows tests passed on release afterwards.
- KilnTools (2026-12-07): the scene_tree.patch functions moved into godot/patches/kiln/kiln_tools.h and the host calls them through _tool(). Patches checked to apply on Godot 4.7-stable; nothing compiled (no engine build here) and kiln_host.gd not parse-checked. See task 6.
- Review fixes on PR #4 (2026-12-07): compiled only. New files saved through save_file get 0644 on Linux (tempfile makes them 0600); unb64_lossy decodes a cut-off end again; GIF first frame through the gif crate (weezl dropped); impossible dates like 2026-02-31 now give no date in Board, Jams and Database formulas (the old code rolled them into March).
- KilnRigImport (2026-12-07): kiln_rig_import.gd ported to C++ (godot/patches/kiln/kiln_gltf.h), registered in both platform patches (still apply to 4.7-stable). Not compiled: needs the engine rebuild (task 6). Rig 2D now writes blend modes as material extras and marks its .glb with asset extras {"kiln": "rig2d"}; old exports' .import files get their import_script line blanked on the next export. Godot imports material extras but not animation extras, so "-once" stays a name suffix.
- Screen effects export removed, sounds as audio tracks (2026-12-07): kiln_fx.gd deleted with the effect data Rig 2D wrote into the .glb, refresh_fx_scripts and its test. Exports now say screen effects are not exported. Sounds placed on Rig 2D and Model clips become Godot audio tracks on import (KilnSounds in godot/patches/kiln/kiln_gltf.h): one AudioStreamPlayer per volume and pitch, random pitch through AudioStreamRandomizer, 2D only (kiln_fx.gd had a 3D sound option and a bus setting; set those on the players in Godot now). Not compiled until the engine rebuild; tests/godot_export/check.gd now looks for the audio tracks.
- Model's kiln_post_import.gd removed (2026-12-07): the .glb's texture sampler is now NEAREST_MIPMAP_LINEAR, which Godot's own importer turns into the nearest-with-mipmaps filter the script used to set; the .glb.import no longer names a script. Compiled only; tests/godot_export checks the filter.
- Code opening a file from Forge's script search and the Git Tracker's commit view now goes through the mailbox ("goto") instead of code::open_at (2026-12-08): compiled only.
- Module folder move (2026-12-08): every module now in src/modules/<module>/tabs/<tab>, shared code moved to ui/, gfx/, audio/, formats/, project/, util/. Compiled on Linux in both editions only; the full test suite has not run on the new layout (GitHub Actions was not starting jobs). Check: tests pass on Linux and Windows, and every module opens.
