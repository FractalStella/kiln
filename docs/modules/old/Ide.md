# IDE core (src/lang/ide)
One engine for editing code, hosted by the Code module (`src/modules/code/tabs/code/cs.rs`). Forge has no editor since 2026-12-21.
- `Ide` (mod.rs): per-session state. Server lifecycle (`server`, `ready`, `status`, `pump`, `saved`), `reply()` handles every `Reply` (completion, extra edits, hover, signature, definition, references, places, symbols, tokens, rename, format, actions, applied, failed), then the actions: `typed`, `ask_completion`, `accepted`, `signature`, `hover`, `definition`, `peek_definition`, `references`, `implementations`, `callers`, `types`, `format`, `format_then_save`, `quick_fixes`, `organize`, `start_rename`.
- `Host` trait: what a host gives the core (root, current file, text and caret of a file, set text/caret/diagnostics/tokens, open a file at a line, show places or a peek, say a message). Code is the host; a new host only implements this.
- A server with `Spec::whole_project` (Ember) also tells about files that are not open; its marks reach every open file at once, not only the one in front.
- `Checker` trait + `run_check`: one interface that checks a text and returns diagnostics. `ServerChecker` (C#) implements it. LSP servers from `lang::servers` are not behind it yet.
- `popups.rs`: the completion list (kind icon from `kind_mark`, name, kind word, the picked row's detail under a line; redesign step 19), signature card, quick-fix list, rename box, peek and symbol picker, also used for GDScript and Ember names.
- Shared helpers in `services::csharp::server`: `completion_fit`, `apply_extra`, `narrow`, `apply`.
- Code shows semantic token colouring, peek definition, project symbol picker, callers/implementations, rename preview and format-then-save.
- The editor widget itself is `ui::code::widget::code_view` with the `Surround` hook; the find bar is `ui::code::find`.
- Tests: tests/unit/lang/ide.
- Open: LSP servers and the Ember/.gd smarts behind a provider trait (only `Checker` exists).
