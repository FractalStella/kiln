# Architecture

## Crates
- `kiln-rs` (this folder): library `src/lib.rs` plus the program `src/main.rs`.
- `modules/*`: each re-includes one module's sources with `#[path]` and exports it as a loadable file. Only `./install.sh --split` uses them.

## The shell and its tabs
- `src/shell.rs` owns the window, the open project, the tab strip, undo and saving.
- Every module screen implements `Tab` (`src/tabs/mod.rs`). The required methods are `id`, `title` and `ui`. The rest have defaults: save and load, undo, opening files, commands, examples.
- `src/suite.rs` lists the modules shown on the home wall and which tabs each one opens.
- Tabs share data through the `TabCtx` they are handed (`cx.shared`, the texture library) and pass messages with `tabs::mailbox`. `tabs::request_tab` asks the shell to switch.
- A `.kiln` project is a zip: each tab's `save_entries` plus the shared textures and a `manifest.json` (`src/project.rs`). `src/shell/renumber.rs` renumbers textures when projects are combined.
- Some state is global. `start_clean` in `src/shell/projects_ui.rs` is where a new project clears it.

## Undo
A tab with `shell_undo() == true` uses the shell's snapshot undo (`undo_entries` / `undo_restore`). The others keep their own history and answer `undo_step`.

## Engine
- `src/tabs/engine.rs` and `src/tabs/engine/`. The engine runs as a separate process that Kiln talks to; the Godot changes are in `engine-patch/`.
- Rebuilding the engine is described in `docs/vault/Brain/Gotchas.md`.
- Cargo features: `full` (default) = `kiln` + `m-engine`. The `kiln` feature alone is the edition without the engine, so check both after touching shared code.

## Other parts
| Path | Job |
|---|---|
| `src/gpu/`, `src/screenfx/`, `src/texgen/` | GPU passes, screen effects, generated textures |
| `src/ember/`, `src/lsp*.rs`, `src/csharp/` | the Ember language, script checking, optional C# |
| `src/export.rs`, `src/import/`, `src/unity/` | file formats and export to Godot and Unity |
| `src/util.rs` | small helpers shared by many modules |

## Adding a module
Touch each of these: `src/suite.rs` (the list), `make_tab_id` and the tab descriptions in `src/shell.rs`, `src/tabs/mod.rs`, the `m-*` features in `Cargo.toml`, `tabs::origin_label`, `src/tabs/library/insight.rs`, and `modules/` if it should be downloadable. Add a note in `docs/vault/Modules/`.
