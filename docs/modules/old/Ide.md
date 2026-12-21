# IDE core (src/modules/shared/ide)
One engine for editing code, hosted by Code (`modules/code/cs.rs`) and Forge's script editor (`modules/engine/script/ide_host.rs`, `Hosted` + `ScriptChecker`). Written 2026-12-03 from the two copies of the C# glue.
- `Ide` (mod.rs): per-session state. Server lifecycle (`server`, `ready`, `status`, `pump`, `sync_file`, `saved`), `reply()` handles every `Reply` (completion, extra edits, hover, signature, definition, references, places, symbols, tokens, rename, format, actions, applied, failed), then the actions: `typed`, `ask_completion`, `accepted`, `signature`, `hover`, `definition`, `peek_definition`, `references`, `implementations`, `callers`, `types`, `format`, `format_then_save`, `quick_fixes`, `organize`, `start_rename`.
- `Host` trait: what a host gives the core (root, current file, text and caret of a file, set text/caret/diagnostics/tokens, open a file at a line, show places or a peek, say a message). Code and Forge are the two hosts; a new host only implements this.
- `Checker` trait + `run_check`: one interface that checks a text and returns diagnostics. `ServerChecker` (C#) and Forge's `ScriptChecker` (engine GDScript check, Ember compile) implement it. LSP servers from `lang::servers` are not behind it yet.
- `popups.rs`: the completion list (kind icon from `kind_mark`, name, kind word, the picked row's detail under a line; redesign step 19), signature card, quick-fix list, rename box, peek and symbol picker, drawn by the same function for both hosts.
- Shared helpers in `services::csharp::server`: `completion_fit`, `apply_extra`, `narrow`, `apply`.
- Both hosts show semantic token colouring, peek definition, project symbol picker, callers/implementations, rename preview and format-then-save. Forge adds a Format C# on save setting.
- The editor widget itself is `ui::code::widget::code_view` with the `Surround` hook; the find bar is `ui::code::find`.
- Tests: tests/unit/modules/shared/ide.
- Open: LSP servers and the Ember/.gd smarts behind a provider trait (only `Checker` exists); Forge's completion popup still reads Ember items.
