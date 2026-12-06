# Kiln — internal docs (start here)

Obsidian vault for whoever works on Kiln (people or Claude). Read the note you need instead of re-reading the code.
Keep notes short and current: when you change a module, update its note in the same commit.
Never write the same fact in two notes: link to the note that has it. Dates are absolute (2026-11-23), never "yesterday".

- Brain/: [[Decisions]] (owner choices and why), [[Gotchas]] (traps), [[Why]] (old code comments), [[Tokens]] (working cheaply). History: git log. What is open: docs/status/ (tasks, broken, untested, questions)
- [[Aim]] — what Kiln is aiming for, with tests
- [[Modules/Kit]] — R5 game systems (saves, events, dialogue UI, maps, hub) + the Kits & Hub window
- [[Modules/Characters]] — R6: character creator, GLB/VRM export, FBX/VRM import
- [[Ember]] — the game language (two syntaxes -> GDScript) and the script IDE
- [[Design]] — design principles and the Forge identity rules (habit test, identity test)
- [[Modules/Ide]] · [[Modules/Canvas2D]] · [[Modules/Gfx3d]] — the shared engines: one IDE core, one 2D canvas, one 3D engine (owner rule)
- [[Folders]] — what each repo folder is for and who uses it
- [[Architecture]] — target source layout (engines vs modules by shelf) and the merge list
- [[Workflow]] — build, install, test, release, website
- [[Design system]] — identity, UX rules, the shared UI kit, the per-module checklist
- Modules (one note each, with code map, reference app and layout): see `Modules/`

## Shelves
- Art: [[Rig]] · [[Paint]] · [[Pixel]] · [[Texture]] · [[Fonts]] · [[Particles]] · [[Brushes]] · [[Ref]] · [[Photo]] · [[Vector]]
- 3D: [[Model]] (tabs Pose, Rooms; [[Animate]] is a Model mode; see [[Pose]], [[Rooms]]) · [[Assets]]
- Levels: [[Level]] · [[Tiles]]
- Game: [[Engine]] (Forge) · [[Code]] · [[UI]] · [[Scenes]]
- Sound: [[Audio]] (tabs Record, Edit, [[Foley]], Compose, Arrange, Sound FX) · [[Cut]]
- Writing: [[Story]] · [[Scribe]] · [[Present]]
- Planning: [[Board]] · [[Notes]] · [[Mind]] · [[Playtest]] · [[Jams]] · [[Database]]
- Panels over your work (`suite::is_panel`): [[Settings]], [[Projects]] (Git Tracker), [[Team]]

## Code at a glance
Rust, eframe/egui 0.37 + wgpu, one crate `kiln-rs`. Each workspace is a `Tab` (`src/modules/mod.rs`); a module ([[Kiln]] "brick")
is one or more tabs listed in `src/app/suite.rs`. Window, header, open/save, prefs, autosave, updates: `src/app/shell.rs` + `src/app/shell/`. Home screen (recent files + brick-tile launcher on the forge
heat): `src/app/home.rs`; module glazes, marks and small glazed bricks: `src/app/hearth.rs`. Look and widgets:
`src/ui/theme.rs` + `src/ui/theme/`. Exports: `src/formats/export.rs`, `src/gfx/texgen/animenc.rs` (GIF/APNG/video), `src/platform/ffmpeg.rs`. Git merging for every module: `src/modules/projects/kiln_merge.rs`. Node editors share `src/ui/nodekit.rs`.
- 2026-11-20 Pop out (shell.rs): any module tab can move into its own OS window (pill right-click / small window button / Ctrl+Shift+P; Dock back or closing it returns it). Immediate viewports, one `ViewportId` per module (`pop_vid`). Its document stays in `docs`; `Shell::with_module` swaps it into the shell fields while its window draws, so save, dirty dot, undo, autosave and the quit prompt are the normal single-module code. Remembered in `prefs.popped` / `popped_size`.
