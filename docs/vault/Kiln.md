# Kiln — internal docs (start here)

Obsidian vault for whoever works on Kiln (people or Claude). Read the note you need instead of re-reading the code.
Keep notes short and current: when you change a module, update its note in the same commit.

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
- Planning: [[Board]] · [[Notes]] · [[Mind]] · [[Playtest]] · [[Jams]] · [[Database]]

## Code at a glance
Rust, eframe/egui 0.37 + wgpu, one crate `kiln-rs`. Each workspace is a `Tab` (`src/tabs/mod.rs`); a module ([[Kiln]] "brick")
is one or more tabs listed in `src/suite.rs`. Window, header, open/save, prefs, autosave, updates: `src/shell.rs`. Home screen (recent files + brick-tile launcher on the forge
heat): `src/home.rs`; module glazes, marks and small glazed bricks: `src/hearth.rs`. Look and widgets:
`src/theme.rs`. Exports: `src/export.rs`, `src/texgen/animenc.rs` (GIF/APNG/video), `src/ffmpeg.rs`. Split build: `modules/*` crates
just `#[path]` the same sources. Older long-form docs: `docs/HANDOFF.md`, `docs/UX_VISION.md`, `docs/AUDIT.md`.
