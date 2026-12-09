# Untested: only compiled, or only tested headless

Never claim these work. Add a line the same turn something is skipped, stubbed or not checked; delete it once checked and say how in the commit message.

## Game packages (godot/addons): none checked in a real game
Every package below is only written or reviewed, never played in a running game by a person, and none was parse-checked or run in the kit fixture since the package move (2026-12-09, branch addons; CI not running, no engine in the cloud). Check each in a game, then delete its line here.
- `kiln_achievements` (Achievements)
- `kiln_battle` (Turn-based battles)
- `kiln_censor` (Censor regions)
- `kiln_cutscene` (Cutscenes)
- `kiln_dialogue` (Dialogue)
- `kiln_entities` (Level entities)
- `kiln_events` (Events)
- `kiln_gacha` (Gacha)
- `kiln_graphics` (Graphics quality)
- `kiln_hub` (Cast, moments and ledger)
- `kiln_i18n` (Localisation)
- `kiln_items` (Items and shops)
- `kiln_jiggle` (Secondary motion)
- `kiln_maps` (Maps and collisions)
- `kiln_mods` (Mods)
- `kiln_narration` (Narration)
- `kiln_player_3d` (3D player)
- `kiln_puzzle` (Puzzle board)
- `kiln_quests` (Quests and journal)
- `kiln_relations` (Relationships)
- `kiln_report` (Crash reports)
- `kiln_save` (Saves and settings)
- `kiln_scene_player` (Scene player)
- `kiln_scenes` (Click-through scenes)
- `kiln_tests` (Game tests)
- `kiln_text` (Text templates)
- `kiln_time` (Clock and schedules)
- `kiln_touch` (Touch controls)
- `kiln_vn` (Visual novel)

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
- md5 replaced by SHA-256 (2026-12-08, branch ci-fixes): Forge's translation keys (Rust text_key and the kit's i18n.gd), asset-library change checks, web export cache key and scene-merge ids. Old projects are not converted (the user chose no backward compatibility): their saved translations lose their keys and placed library assets show every file as a conflict on the next update. The kit runner (tests/kit_fixture) was not run here, only kitcheck.
- ffmpeg on Windows pinned (2026-12-09, branch refactor-3): BtbN autobuild-2026-11-30 GPL 9.1, SHA256 checked while downloading (hash verified here against a real download; zip has bin/ffmpeg.exe and bin/ffprobe.exe). The Windows download itself was never run.
- butler pinned (2026-12-09, branch refactor-3): 15.32.0, SHA256 checked before unzipping, kept in butler/15.32.0 so an older unchecked copy is not reused. Hashes taken from real downloads here; an itch upload was never run.
- Self-hosted server deleted (2026-12-09, branch remove-server): src/services/server, --serve, Forge Hub's Online page, the KilnOnline kit package, its kit test and the argon2 crate. Games that used KilnOnline lose it. The web export's "Also over HTTPS" (phone testing) was kept: its TLS code moved to forge/project/web_https.rs, never run since. Compiled and kitcheck only.
- Tab trait: `on_show` (new), `on_hide`/`while_hidden`/`loaded` (renamed from hidden/background/ready) only compiled. Check that popping a module out calls `on_hide` and whether that wrongly stops Music or Studio playback.
- Library files moved into the shared library (`Shared::files`, `Shared::keep`), now saved by the shell as `shared/files.json` + `shared/file/<id>`, reading old `library/library.json` too: only compiled. Check that a project saved before this still opens with its files, and that merging another document keeps both sets of files. Check saving and reopening a project with imported sounds/meshes, exports arriving through the inbox, renaming/deleting files, and that the Library shows unsaved changes after import. The dogfood stage-tool test now reads the selected tool button from the screen; check it passes.
- Export on save (`Tab::export_files`, `ForgeFile::to_folder`, `auto_export::write_to_folders`): only compiled; the folder-writing unit test has not run. No tab uses `to_folder` yet; game exports go through the same path as before (`export_after_save`, was `send_to_game`).
- `Tab::unsaved_files` / `save_files` (were unsaved_work / save_work) and the save prompt's "Unsaved files: ..." line: only compiled. Check with an edited script in Code and an edited scene in Forge.
- `Tab::open` with `OpenAs` replaces the shell's calls to open_path / open_path_active / open_asset_file (same behaviour through the default): only compiled. Check dropping files on a module, the "open with" choice, and editing a library asset in place. The Git tab's own `open` became `open_in_editor` to avoid the name clash.
- `Module::opens` / `suite::opening` replace the shell's drop tables: only compiled (unit test checks every old extension maps to the same modules). The "open with" choice now lists modules in catalogue order, so the button order differs a little (e.g. for a picture: Paint, Cut, Pixel, Notes, Mind, Ref, Photo). Dropped .ink and .csv files now also offer Story and Database.
- Actions (`ui::actions`, `Tab::actions` / `run`, palette entries, generated F1 rows, keys run before the tab draws): only compiled, and no tab has actions yet, so none of it shows in the app. Keys run for the main tab, a module sheet and a popped-out window.
- `Tab::example` (menu Example, KILN_SCENARIO screenshots, tests) now gives the 6 tabs with a richer `load_example` (Model, Rig 2D, Rooms, Pose, Dialogue, Library) that richer example in screenshots and tests too: only compiled; tests may be slower and some may need their checks updated.
- Module add-ons (`Module::kit`, ask after export, `project::godot`): only compiled. Check a Story export into a game whose kiln_dialogue plugin is off: the Story window, then "Switch on a plugin?"; Switch on edits project.godot; Not now is not asked again for that game. The Story window no longer has its own "Turn the plugin on" button (the general ask replaces it). Rebuilding the game's files now goes through export_files (game files only).
- Files Kiln is asked to open (`take_open_file`) now switch to the module for any type exactly one module opens (before: only .ink, .csv, .tsv), e.g. .mp4 to Cut, .stl to Model.
- The Library's unsaved-changes check (`files_hash`) is refreshed only while the Library is drawn or loaded; a change to the shared files made elsewhere while it is hidden shows as unsaved only once the Library is drawn. Today only the Library and the export inbox (which saves at once) change them.
- Entities package (`godot/addons/kiln_entities`: KilnEntities hub, KilnTrigger, KilnKillZone, KilnTeleport, KilnLadder, KilnCheckpoint, KilnPickup, KilnDoor, KilnPlatform, KilnButton, KilnSound, KilnRelay, KilnEnemySpawn, KilnTeleportTarget) and Level's export writing these nodes: only compiled, the GDScript not even parse-checked (no engine here; run tools/kitcheck.sh) and never run in a game. Check in a real game: every entity, targets, the Button's kiln_interact action, sounds, the package at res://addons/kiln_entities after a game export and after "export to folder", and that levels exported before still work with their own old kiln_entities.gd.
- 3D player package (`godot/addons/kiln_player_3d`, `KilnPlayer3D`) used by Level's Run in Godot: only compiled, the GDScript not parse-checked or run. Check walk, run, jump, ladders, the kiln_* actions made when missing, and that Run in Godot writes the package at the game's root.
- Scenes package (`godot/addons/kiln_scenes`: KilnSceneBook, KilnScene, KilnSceneStep, KilnSceneSound resources; KilnSceneMenu, KilnScenePlayer) and Scenes' export writing `scenes.tres` + `menu.tscn` + the package: only compiled, the GDScript not parse-checked or run, the .tres never opened in Godot. Check a standalone export and one into a game: the book loads in the inspector, menu, Next/Back, keys, typewriter, clips, auto-advance, sounds, music across scenes, "then next" scenes; and a book made by hand in Godot without Kiln. Scenes exported before keep their old scripts.
- Dialogue add-on moved to `godot/addons/kiln_dialogue` (example now in `example/`): only compiled; check that Story's export still writes the same files and that the engine script check (`e2e_every_generated_script_compiles_in_the_engine`, now walking every package in godot/addons) passes.
- One folder per package (godot/addons/kiln_<id>/ with kiln_plugin.json; the 25 Kit plugins moved out of godot/kit and addons/kiln_kit; table built by build/packages.rs): only compiled. Check in Forge: Kits & Hub lists every package (Kit and module ones), install, update ("Update available"), remove, autoloads with the new res://addons/kiln_<id>/ paths, kit samples, map import, the plugin scan not listing Kiln's packages as the user's own, missing-package names; run tools/kit_test.sh and tools/kitcheck.sh. Games set up with addons/kiln_kit are not migrated (no compatibility kept).
- KilnSave review (2026-12-09, branch addons): not run, not parse-checked (no engine in the cloud). Slots are written to `slot_<n>.sav.tmp` and renamed over the slot (check on Windows that the rename replaces an existing slot); the checksum is SHA-256 with header `KSAVE2` (old KSAVE1 slots now read as broken, no migration by choice); `thumbnails` switch (code or `"thumbnails"` in res://kiln/save.json) and a player setting `autosave` (KilnSave.autosave() refuses when off), shown as an "Autosave" checkbox in KilnNarration's options only when the game has an autosave rule. New checks in tests/kit_fixture/tests/runner.gd have not run.
- KilnNarration options (2026-12-09, branch addons): the "Skip unread text" checkbox now stores `skip_unseen`, the name KilnNarration reads; not run.
- KilnNarration review, first step (2026-12-09, branch addons): not run, not parse-checked (no engine in the cloud). NVL lines advance on click and Enter; Skip (button or held Ctrl / the game's kiln_skip action) stops at unread lines unless skip_unseen is on; read state keyed by a line id (`opts.id`, given by KilnEvents' say and dialogue commands), so old read marks are lost once; auto mode waits while KilnVN.voice_playing(); mouse wheel up opens the log; settings get auto wait and main volume; save/load screen shows slot pictures, asks before overwriting (second press) and deletes (two presses); fixed labels go through KilnI18n.t (Kiln's translation tables do not list them yet). Check in a real game window: held Ctrl in a game that uses Ctrl for something else; the settings panel rebuilding after a language switch.
- Narration package (2026-12-09, branch addons): renamed from ui (folder, autoload KilnNarration, ids in every requires), save made optional, looks moved from kiln/ui_skins.json to res://kiln/narration_looks.tres (KilnNarrationLooks / KilnNarrationSkin; old JSON looks are not read), player setting renamed text_box_look. Forge's Text boxes editor reads/writes the .tres (round-trip unit test not run). Not checked: the .tres opening in Godot's inspector, Forge's editor on a real project.
- One text box for Story (2026-12-09, branch addons): kiln_dialogue's example box removed; KilnDialogueBox (kiln_dialogue_box.gd) plays a .kdlg through KilnNarration, making its own when the autoload is missing; KilnEvents' dialogue command uses it; Story's export writes kiln_narration too and its sample scene is a KilnDialogueBox. Not checked: a Story export played in Godot, choices and variables shared with KilnSave, the godot_export check (tests/godot_export/check.gd).

