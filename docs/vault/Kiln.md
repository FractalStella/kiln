# Kiln — internal docs (start here)

Obsidian vault for whoever works on Kiln (people or Claude). Read the note you need instead of re-reading the code.
Keep notes short and current: when you change a module, update its note in the same commit.

- [[Brain]] — working memory: Now, Decisions, Gotchas, Why, Log (read Now first)
- [[Engine]] — plan: Kiln as a full game engine
- [[Aim]] — what Kiln is aiming for, with tests · [[AimCheck]] — where it falls short, with fix candidates F1 to F21
- [[Modules/Kit]] — R5 game systems (saves, events, dialogue UI, maps, hub) + the Kits & Hub window
- [[Modules/Characters]] — R6: character creator, GLB/VRM export, FBX/VRM import
- [[Ember]] — the game language (two syntaxes -> GDScript) and the script IDE
- [[Instructions]] — current work plan for the Stage (W0 to W8) · [[EngineAudit]] — why it reads as Godot, Unity/Godot parity list
- [[Dogfood]] — two sample games, 38-row hiccup report, how the E2E suite works (`tools/e2e.sh`) · [[ClunkAudit]] — speed and feel audit with status · [[Redesign]] — planned two-shell redesign (owner's call) · `docs/ENGINE_GUIDE.md` — making a game, step by step
- [[Gaps]] — EVERYTHING not done yet (full-coverage tracker): update it whenever something is skipped or finished
- [[Workflow]] — build, install, test, release, website
- [[Design system]] — identity, UX rules, the shared UI kit, the per-module checklist
- Modules (one note each, with code map, reference app and layout): see `Modules/`

## Shelves
- Art: [[Rig]] · [[Paint]] · [[Pixel]] · [[Texture]] · [[Fonts]] · [[Particles]] · [[Brushes]] · [[Ref]]
- 3D: [[Model]] · [[Animate]] · [[Rooms]] · [[Pose]] · [[Assets]]
- Levels: [[Level]] · [[Tiles]]
- Game: [[UI]] · [[Scenes]]
- Sound: [[Audio]] · [[Foley]] · [[Cut]]
- Writing: [[Story]] · [[Scribe]] · [[Present]]
- Planning: [[Projects]] · [[Board]] · [[Notes]] · [[Mind]] · [[Playtest]] · [[Jams]] · [[Database]]

## Code at a glance
Rust, eframe/egui 0.37 + wgpu, one crate `kiln-rs`. Each workspace is a `Tab` (`src/tabs/mod.rs`); a module ([[Kiln]] "brick")
is one or more tabs listed in `src/suite.rs`. Window, header, open/save, prefs, autosave, updates: `src/shell.rs`. Home screen (recent files + brick-tile launcher on the forge
heat): `src/home.rs`; module glazes, marks and small glazed bricks: `src/hearth.rs`. Look and widgets:
`src/theme.rs`. Exports: `src/export.rs`, `src/texgen/animenc.rs` (GIF/APNG/video), `src/ffmpeg.rs`. Split build: `modules/*` crates
just `#[path]` the same sources. Older long-form docs: `docs/archive/HANDOFF.md`, `docs/archive/UX_VISION.md`, `docs/archive/AUDIT.md`.
- 2026-11-20 Pop out (shell.rs): any module tab can move into its own OS window (pill right-click / small window button / Ctrl+Shift+P; Dock back or closing it returns it). Immediate viewports, one `ViewportId` per module (`pop_vid`). Its document stays in `docs`; `Shell::with_module` swaps it into the shell fields while its window draws, so save, dirty dot, undo, autosave and the quit prompt are the normal single-module code. Remembered in `prefs.popped` / `popped_size`.
