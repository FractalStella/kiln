# Code (Kiln IDE) module + shared editor (src/modules/code*, src/ui/code)
- The only place code is edited, for any folder and for the scripts of a Godot game (`ui::code::widget::code_view` and `lang::ide`, see [[Modules/Ide]]). Forge has no editor (owner, 2026-12-21).
- Godot games (`code/godot.rs` and `code/godot/`): GDScript and Ember checks, completion, hints, hover, definitions and rename. `ask.rs` asks the engine running in Forge and falls back to Kiln's own help; `edit.rs` the script menu (evaluate, snippets); `rename.rs`; `show.rs` hover and reference pages. Tasks, game tests, sizes and snippets: `code/tools.rs`.
- Talk with Forge: typed messages in `src/modules/scripting.rs` (see docs/architecture.md). Breakpoints set in Code stop the game Forge runs.
- Run: F5 / Run opens a real console. The program runs in the Terminal tab (a PTY: `Console.ReadLine`, `ReadKey` and colours work), prints "<program> exited with code N." and waits for Enter. With an Input file set it runs in the Output panel instead (Runner in run.rs, with stdin kept open and a partial-line prompt shown).
- File tree: folder and file menus include Open in the file explorer and Open a terminal here.
- See [[Modules/GDScript]] (language + IDE behaviour), [[Modules/Engine]].

- C# debugger: Samsung/netcoredbg (MIT) speaks DAP (`--interpreter=vscode`), ~3.5 MB. Pinned 3.2.0-1092 with the sha256 from its GitHub release, downloaded on first F5 into <data>/csharp/netcoredbg (services/csharp/debugger.rs). Microsoft's vsdbg is not allowed outside VS products, so it is not an option.
- Terminal: portable-pty 0.9 (wezterm, MIT) for the pseudo-terminal on Linux and Windows (ConPTY), vt100 0.18 (MIT) to parse the screen. Both small, pure Rust. Used by src/ui/code/terminal.rs (Code module Terminal tab).
- Other languages (all stay: owner, 2026-12-25): One LSP client for all languages: csharp::server::Server (Roslyn path via start, any other server via start_generic). src/lang/servers.rs lists servers. Downloads only where a single pinned, checksummed archive exists: rust-analyzer (MIT/Apache) and clangd (Apache-2.0 with LLVM exception). Python, TypeScript and Go servers need their own toolchains, so Kiln uses them from PATH and says how to install them. Debug adapters: netcoredbg (C#), lldb-dap from PATH (Rust/C/C++), debugpy via python (Python).
## Shortcuts (shared core `lang::ide` `Ide::keys`; multi-caret `ui/code/carets.rs` `caret_keys`)
| Keys | What | Where |
|---|---|---|
| Ctrl+S | save | Code |
| Ctrl+F / Ctrl+H, Ctrl+R | find / replace bar | Code |
| F3 / Shift+F3 | next / previous match | Code |
| Ctrl+G, Ctrl+L | go to line | Code |
| Ctrl+Alt+B | toggle bookmark | Code |
| Ctrl+B / Ctrl+Shift+B | next / previous bookmark | Code |
| Shift+F1 | docs for the word (F1 alone is Kiln's help) | Code |
| F12, Ctrl+click | go to definition | Code |
| Shift+F12 | references (file or project) | Code |
| F2 | rename (local / member / project by text) | Code |
| F9, gutter click | breakpoint | Code |
| Alt+Shift+F | format (GDScript: Kiln's own; C#: Roslyn) | Code |
| Ctrl+Space | completion (engine, then gdscript::ide::complete; C#: Roslyn) | Code |
| Ctrl+. | C# quick fixes (code actions) | Code |
| Ctrl+/ | comment toggle (`# ` or `// `) | Code |
| Ctrl+D | duplicate line/selection | Code |
| Ctrl+Shift+K | delete line | Code |
| Alt+Up/Down | move line | Code |
| Tab / Shift+Tab | indent / outdent selection | Code |
| Enter | auto-indent (prefs.auto_indent) | Code |
| Backspace | deletes an empty pair (empty_pair) | Code |
| Up/Down/Enter/Tab/Esc | completion popup | Code |
| Ctrl+Alt+Up/Down, Alt+click | add caret above/below / at click; Esc clears | ui/code/carets.rs caret_keys, apply_carets |
| Drop a scene node | from Forge in a window beside Code: writes `$Path` where it lands, with Ctrl an `@onready var` line. Or the node menu's Use in the open script | scripting::node_drop_text |
| F5/F10/F11/Shift+F11 | debugger continue/over/into/out, also for a game Forge runs | code/debug.rs |

## C# services (src/services/csharp)
- server.rs: Roslyn `Microsoft.CodeAnalysis.LanguageServer` over stdio. Requests: complete, resolve, hover, signature, definition, references, rename, format, actions/run_action; notifications: sync, saved, close, recheck; diagnostics into marks (QUIET_CODES hides IDE0130). UTF-16 position helpers (to_utf16/from_utf16). No implementation/hierarchy/inlay/semantic tokens/workspace symbols yet.
- install.rs: download on demand with digest check, unpack tar.gz/zip, staged install (pattern to copy for netcoredbg).
- mod.rs: dotnet/engine paths, .csproj/.sln writing, build and build-line parsing, export checks. outline.rs: C# outline without a server.

## Other layers already there
- src/lang/lsp.rs Kiln as LSP server; src/lang/dap.rs Kiln as DAP server in front of Godot (shows what the game prints; a game that stops before it connects ends the session); src/lang/lsp_engine.rs, lint_worker.rs Godot analyzer bridge (what a scene holds comes from src/project/scene_read.rs, the one reader of .tscn text; classes and base scripts from src/project/class_cache.rs). src/lang/gdscript (ide.rs, lint.rs).
- Debugger client for Godot: src/modules/engine/debug/dbg.rs.

## Status
- Phase 0 done (this note).
- Phase 1a/1b done: src/ui/code/{text,highlight,brackets,fold,outline,carets,spelling,refactor,drag}.rs (pure helpers). Phase 1c done: view.rs (gutter, gutter clicks, carets, squiggles, lens, spelling, brackets). Next: a CodeView widget (TextEdit + layouter + view.rs) the Code module can use without Engine.

## The Code module (2026-12-02)
- Files: src/modules/code.rs (tab, keys, tabs, split, quick open, run/watch/check, disk watch, Open-in-Code handoff `open_at`) and src/modules/code/: run.rs (Plan/Runner, spot_in, short_problem), tree.rs (scan, fuzzy), cs.rs (language-server glue for every language: completion, signature, hover, definition, references, format, fixes, rename, semantic tokens), nav.rs (back/forward, peek, implementations, callers, type hierarchy, symbols pickers, rename preview, editor menu, modern C# .editorconfig), debug.rs (build + DAP launch for C#/Rust/Python, breakpoints with options, stack, variables, watch, console), checks.rs (git bars, blame, dotnet test TRX), search.rs (find bar, folder search/replace, file ops, templates), prefs.rs (settings, unsaved prompt, palette, JetBrains keys), history.rs (local history, diffs), sample.rs (scenario project).
- Shared layers: src/ui/code/ (text, highlight + recolor + token colours, brackets + pair colours, fold, outline, carets + caret_keys, spelling, refactor, drag, view (gutter/squiggles), keys (line keys), widget (CodeView: minimap, guides, whitespace, multi-cursor, notes, git bars), terminal (portable-pty + vt100), git). src/lang/dap_client.rs, src/lang/debug.rs, src/lang/servers.rs. LSP client = services/csharp/server.rs (Server::start = Roslyn, start_generic = any server).
- Panels (UI plan 8.2): `docks.rs`: Files, Outline, Problems, Output, Terminal, Tests, Debug, Search, Tasks, Snippets and Sizes are panels of the shared dock host, so each can move, float or hide (the bar's Show menu). `show_panel` brings one to the front. `panels.rs` draws Problems, Output and Outline. The files column opens 240 wide and can be dragged to 360 (a layout saved earlier keeps its width). The outline lists declarations only. Go to file, Commands, the symbol picker, Compare and Earlier versions are `ui::dialog`. The Search panel holds both text searches and what a language search found (`show_found`), one list at a time.
- Search panel: Find in every file skips Kiln project files (`suite::is_project`); Replace is inactive while the places of a language search are listed.
- `bar.rs`: the one bar over the code (path, Find, Split, Show), the strip (one message at a time; a missing language first; closed, it stays a line in the status bar), the status bar, and Run/Debug/Stop in the middle of the shell's bar (`Tab::bar_middle`). `Code::runs` says whether Run can work; it reads the folder, so its answer is kept for two seconds.
- Menus (`nav.rs`): the right-click menu has only what is done all the time, with the other places a name leads to under Go to. The rest is in the shell's menu (Edit, Debug, Git, Script) and the command palette, from the same `Entry` lists. Open folder, New project, Save all and Editor settings are in File.
- every question is the shared dialog (`ui::dialog`): it takes the keyboard from the editor, and Enter never deletes. The breakpoint one opens beside its line (`Dialog::at`).
- Shared editor: Find paints every match (`CodeDoc.found`, `view::paint_found`); an undo or redo that would restore a selection leaves a caret at its end (`widget.rs`).
- Keys (VS Code set): Ctrl+P and Ctrl+Shift+P Kiln's search (Go to file is in it), Ctrl+Shift+O / Ctrl+T symbols, Ctrl+F/H find/replace, Ctrl+Shift+F folder search, Ctrl+G line, Ctrl+S/Ctrl+Shift+S save, Ctrl+W close, F5 debug/continue, Ctrl+F5 run, Shift+F5 stop, Ctrl+Shift+F5 restart, F6 pause, F9 breakpoint, F10/F11/Shift+F11 steps, Ctrl+F10 run to cursor, F12 / Ctrl+click definition, Alt+F12 peek, Ctrl+F12 implementations, Shift+F12 references, Ctrl+Shift+H callers, F2 rename, Ctrl+. fixes, Alt+Shift+F format, Ctrl+Space completion, Alt+Left/Right back/forward, Ctrl+` terminal, Ctrl+Alt+Up/Down + Alt+click carets, Ctrl+Tab next tab. JetBrains set adds Ctrl+B, Ctrl+Alt+B, Shift+F6, Ctrl+Alt+L, Alt+F7, Ctrl+Shift+N, Ctrl+F12 (file symbols).
- Data: <data>/code/{last_folder.txt, settings.json, history/}, <data>/csharp/netcoredbg, <data>/servers/<lang>/<version> (a copy straight in <lang> is from before versions had folders and still works; Settings, Extra tools offers the update).
- Change editor behaviour in ui/code, never in one module only. Shared: double-click word select, Ctrl-link underline, gutter tint for breakpoints, sticky header, inline message hidden on the caret line.
- Tests: tests/unit/modules/code/*, tests/unit/ui/code/*, tests/unit/lang/{dap_client,debug,servers}/tests.rs, server tests; e2e_code_* (run, debug, C# errors). They ran in the 2026-12-03 full test run.
- A game's test scripts run from Tests.
- Rename and Delete in the file tree: `disk.rs` `renamed_on_disk` and `deleted_on_disk`. The scenes, ids and generated GDScript follow through `project::refs::follow_move_later`, which reads the game in the background; with the game open in Forge, Forge does it (`ToForge::Moved`) and can undo a rename.
