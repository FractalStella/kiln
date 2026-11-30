# Architecture

## Crates
- `kiln-rs` (this folder): library `src/lib.rs` plus the program `src/main.rs`.
- `plugin-crates/*`: each re-includes one module's sources with `#[path]` and exports it as a loadable file. Only `./install.sh --split` uses them.

## The shell and its tabs
- `src/app/shell.rs` owns the window, the open project, the tab strip, undo and saving.
- Every module screen implements `Tab` (`src/modules/mod.rs`). The required methods are `id`, `title` and `ui`. The rest have defaults: save and load, undo, opening files, commands, examples.
- `src/app/suite.rs` lists the modules shown on the home wall and which tabs each one opens.
- Tabs share data through the `TabCtx` they are handed (`cx.shared`, the texture library) and pass messages with `tabs::mailbox`. `tabs::request_tab` asks the shell to switch.
- A `.kiln` project is a zip: each tab's `save_entries` plus the shared textures and a `manifest.json` (`src/project/mod.rs`). `src/app/shell/renumber.rs` renumbers textures when projects are combined.
- Some state is global. `start_clean` in `src/app/shell/projects_ui.rs` is where a new project clears it.

## Undo
A tab with `shell_undo() == true` uses the shell's snapshot undo (`undo_entries` / `undo_restore`). The others keep their own history and answer `undo_step`.

## Engine
- `src/modules/engine.rs` and `src/modules/engine/`. The engine runs as a separate process that Kiln talks to; the Godot changes are in `engine-patch/`.
- Rebuilding the engine is described in `docs/vault/Brain/Gotchas.md`.
- Cargo features: `full` (default) = `kiln` + `m-engine`. The `kiln` feature alone is the edition without the engine, so check both after touching shared code.

## Folders under `src/`
| Folder | Holds |
|---|---|
| `app/` | the shell, home wall, module list, wallpaper and loading screens |
| `modules/` | the module screens |
| `ui/` | theme, the shared widget kit (`forge_ui`), accessible names |
| `project/` | the project file, workspace, team, automatic export |
| `formats/` | export, import, PSD writing, rig assets |
| `gfx/` | GPU passes, screen effects, generated textures |
| `audio/` | sound synthesis |
| `lang/` | the Ember language and script checking |
| `services/` | the `--serve` server, optional C#, the Godot/Unity export switch |
| `platform/` | operating system and network: commands, secrets, updates, ffmpeg, plugin loading |
| `util/` | small helpers with no interface: geometry, image formats, text, files |

`src/lib.rs` re-exports the moved modules under their old names, so `crate::theme` and `crate::ui::theme` are the same thing. The 2D rig runtime (`doc.rs`, `model.rs`, `rig.rs`, `rig/`) is still at the top.

## Adding a module
Touch each of these: `src/app/suite.rs` (the list), the tab table (`src/app/shell/tab_table.rs`: constructor and description), `src/modules/mod.rs`, the `m-*` features in `Cargo.toml`, `tabs::origin_label`, `src/modules/library/insight.rs`, and `plugin-crates/` if it should be downloadable. Add a note in `docs/vault/Modules/`.
