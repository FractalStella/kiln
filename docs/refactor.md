# Refactor: mandatory tasks

Every task here must be done as part of the refactor (the architecture review). Each one is approved. When a task is finished, delete it here; the commit message says how.

The refactor ships as a breaking release. Kiln is in closed beta with no users yet, so anything may change: file names in releases, file formats, settings, ids, even generated art (noise, hash and random functions may be merged or replaced).

## Build and publish the C# pack with each release
The C# pack (Godot's .NET build, its export templates, NuGet packages) is built by hand with tools/package_csharp.sh and is still 0.30.0. release.sh builds it when godot/patches changed (like the engines and templates) and uploads it to kiln-releases. Users still download it only the first time they use C# (src/services/csharp/install.rs), checked against GitHub's SHA256.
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
Modules get a read-only view of `Shared::textures`; adding, updating, renaming and removing go through `Shared` methods that record their own events; remove the per-frame comparison (`sync_events`), which also misses edits that forget to bump `rev`. 51 direct uses to move. Non-picture files (`Shared::files`, `keep`, `add_file`) already live there, and the shell saves them (`file_entries`, `load_file_entries`, only where the Library is saved). Do it with the shared assets library task (docs/status/tasks.md).

## One way to run games
Games can still run inside Kiln (the old in-process fallback, `KILN_GAME_INPROC=1`, `engine::inproc()`) besides their own engine process. Bring its two extras to the normal mode (Move/Rotate/Scale in the Game tab, profiler watch expressions), or ask the user to drop them, then delete the fallback.

## One path per module
`src/lib.rs` re-exports moved modules under their old names (`crate::theme` and `crate::ui::theme` are the same). Remove the old names so every module has one path.

## One glTF writer
`gfx/scene3d/glb.rs` and `formats/export.rs` (with `formats/export/gltf.rs`) each build glTF/GLB files with their own `Bin` buffer (data, views, accessors). Keep one writer in `formats/` and have Model call it. Check first whether the `gltf-json` crate (MIT/Apache) can replace the hand-built JSON.

## Safe saves everywhere
About 200 `std::fs::write` calls in src/ write files the user owns. Move them to `util::files::save_file` (docs/coding.md), module by module during the folder review.

## No macOS branches
Kiln runs on Windows and Linux only. Remove the leftover `cfg!(target_os = "macos")` branches (forge/project/export.rs, project_menu.rs, web.rs, projects/release.rs, app/shell.rs); where one opens a file or folder, call `platform::open_target`. Check first that a branch is not about exporting games to Mac.

## One slug
Nine functions turn a name into a file-safe name, each with its own rules: `formats/export.rs`, `scene3d/glb.rs`, `ui/files/place.rs`, `gfx/texgen/ui.rs`, `audio/sfx` (`slugify`), `music/export.rs`, `dialogue/addon.rs`, `projects/release.rs`, `formats/dialogue/model.rs` (`slug_s`). Keep one in `util::text` (with an option where a caller really needs different rules) and replace the others.

## One undo
Kiln has three undo paths: tabs with their own history (`undo_step`, 25 tabs, about 16 with hand-made stacks instead of `ui/history.rs`), shell snapshots (`shell_undo` + `undo_entries` + `undo_restore`, 14 tabs: the shell copies the tab's saved data after each action, src/app/shell/undo.rs), and passing Ctrl+Z on to the focused text field. Replace the first two with recorded steps: every change a tab makes is a step that knows how to undo and redo itself, kept in a shared step stack (an upgrade of `ui/history.rs`, owned by each tab) with a ready-made snapshot step for small documents. Each tab moves to it at its rework; when the last snapshot tab has moved, delete `shell_undo`, `undo_entries`, `undo_restore` and the shell's snapshot code. The trait then keeps `undo_step`, maybe with `undo_name` for the menu label.

## One export on save
After a successful save the shell asks each saved tab `export_files(for_game, stem, cx)` and writes the result in the background: files without a folder go into the game project (when it updates on save), files with `ForgeFile::to_folder` go to the folder the user chose. At each tab's rework: move its `forge_files` into `export_files`; Model moves its Godot sync and Rig 2D its export target out of `after_save` into `export_files` with `to_folder`. A tab opened with `OpenAs::InPlace` (a game file edited from Forge) also returns that file from `export_files`, with `to_folder` set to its folder; Forge's `write_back` (forge/host/embed.rs) then takes the file exported to that path for every type, instead of `assets` for .png (with its `pixel_sheet.png` exception), `forge_files` for .wav and `asset_bytes` for .glb. Model, Pixel and Audio do it at their rework. When the last one has moved, delete `forge_files`, `after_save`, `exports_itself_on_save`, `asset_bytes`, the shell's `"rig" | "cut"` check in `export_after_save` and write_back's per-type code.

## Review the Tab trait
Go through every method of the `Tab` trait (src/modules/mod.rs) one by one with the user and redo it where needed. Every method gets a doc comment saying exactly what it expects and returns, so no field is lost or misread. Methods are wired where the shell calls them even when no module fills them yet; modules fill them at their rework.

Applied: `id`, `ui`, `save_entries` and `load_entries` (kept, documented; tabs move to `project::entries` at their rework), `as_any_mut` (removed: the Library's file list moved into the shared library, and the dogfood test reads the selected stage tool from the screen), `on_show` (new), `on_hide` (was `hidden`), `while_hidden` (was `background`), `loaded` (was `ready`, test-only), `suggested_name` (was `doc_name`).

Decided, still to apply:
- Actions (built: `ui::actions::Action`, `Tab::actions` and `Tab::run`): each tab lists what it can do once (id, label, keys, mouse gesture); the shell fills the command palette and F1 from it and runs an action when its keys are pressed; buttons take their tooltip from it. At each tab's rework, move `help`, `commands`, `run_command` and the tab's own key handling into actions, and explanations into button tooltips or the module's docs note; then delete the three OLD methods.
- `placeholder` leaves the trait: the shell stores each slot as built or not built (an enum that derefs to the tab), and the `Unbuilt` stand-in with its fake `revision`/`reset` goes away. About 70 places index `tabs`, tests included.
- At their rework: Dialogue, Shader and Brushes fill `suggested_name` with their name, and Rig 2D, Model, Paint and Pixel with the file they were imported from; slow GPU tabs fill `loaded` if their screenshots come out half-drawn; the Library uses `on_show` to refresh.

Undo: see "One undo" above; `undo_step` stays, the three snapshot methods are marked OLD in the trait.

Export on save: see "One export on save" above; `export_files` is new, `forge_files`, `after_save` and `exports_itself_on_save` are marked OLD.

Applied: `revision` (kept, documented; `Steps::revision` gives it for free to tabs that record their changes).

Applied: `unsaved_files` / `save_files` (were `unsaved_work` / `save_work`: tabs that edit files on disk in place list the unsaved files, and the save prompt names them).

Applied: `reset` (kept, documented).

Opening files: `open(path, OpenAs, cx)` is new (`Here`, `Other`, `InPlace`) and the shell only calls it; its default calls the OLD `open_path_active`, `open_path` and `open_asset_file`, which each tab merges into `open` at its rework, then they are deleted.

Applied: `catches_drop` (was `takes_drop`, documented).

Applied: modules declare the file types they open (`suite::Module::opens`, kinds in `crate::formats`); `suite::opening(ext)` replaced the shell's `drop_targets` table and its ink/csv table.

Applied: `assets` (kept, documented; how it fits with the shared library is part of the shared assets library task in docs/status/tasks.md).

`asset_bytes`: marked OLD, see "One export on save".

`commands` / `run_command` / `help`: marked OLD, replaced by actions (above).

Examples: `example` is new and the shell, screenshots and tests call it; `make_example` is deleted (nothing overrode it); `test_scenario` and `load_example` are marked OLD and each tab merges them into `example` at its rework. Two audit tests still call `test_scenario` after `example`, as before; drop those calls when the last tab has merged.

All methods are reviewed. Still to apply from the decisions above: `placeholder` (shell slots), and each tab's move to the new methods at its rework.
