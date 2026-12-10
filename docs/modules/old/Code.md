# Code (Kiln IDE) module + shared editor (src/modules/code*, src/ui/code)
- Code and Forge run on ONE editor widget (`ui::code::widget::code_view`, `Surround` hook) and ONE IDE core (`lang::ide`, see [[Modules/Ide]]). The Code module is the generic IDE (any folder); Forge hosts the same engine for scripts of a Godot project.
- Run: F5 / Run opens a real console. The program runs in the Terminal tab (a PTY: `Console.ReadLine`, `ReadKey` and colours work), prints "<program> exited with code N." and waits for Enter. With an Input file set it runs in the Output panel instead (Runner in run.rs, with stdin kept open and a partial-line prompt shown).
- File tree toolbar: five coloured icon buttons; folder and file menus include Open in the file explorer and Open a terminal here.
- See [[Modules/Ember]] (language + IDE behaviour), [[Modules/Engine]].

- C# debugger: Samsung/netcoredbg (MIT) speaks DAP (`--interpreter=vscode`), ~3.5 MB. Pinned 3.2.0-1092 with the sha256 from its GitHub release, downloaded on first F5 into <data>/csharp/netcoredbg (services/csharp/debugger.rs). Microsoft's vsdbg is not allowed outside VS products, so it is not an option.
- Terminal: portable-pty 0.9 (wezterm, MIT) for the pseudo-terminal on Linux and Windows (ConPTY), vt100 0.18 (MIT) to parse the screen. Both small, pure Rust. Used by src/ui/code/terminal.rs (Code module Terminal tab).
- Other languages (owner wants to discuss whether to keep them): One LSP client for all languages: csharp::server::Server (Roslyn path via start, any other server via start_generic). src/lang/servers.rs lists servers. Downloads only where a single pinned, checksummed archive exists: rust-analyzer (MIT/Apache) and clangd (Apache-2.0 with LLVM exception). Python, TypeScript and Go servers need their own toolchains, so Kiln uses them from PATH and says how to install them. Debug adapters: netcoredbg (C#), lldb-dap from PATH (Rust/C/C++), debugpy via python (Python).
## Shortcuts (shared core `lang::ide` `Ide::keys`; Forge `engine/script/ide_ui.rs` `editor_keys`; multi-caret `ui/code/carets.rs` `caret_keys`)
| Keys | What | Where |
|---|---|---|
| Ctrl+S | save | EditorAct::Save |
| Ctrl+F / Ctrl+H, Ctrl+R | find / replace bar | EditorAct::Find |
| F3 / Shift+F3 | next / previous match | EditorAct::FindNext |
| Ctrl+G, Ctrl+L | go to line | EditorAct::GotoLine |
| Ctrl+Alt+B | toggle bookmark | toggle_bookmark |
| Ctrl+B / Ctrl+Shift+B | next / previous bookmark | next_bookmark |
| F1 | docs for the word | EditorAct::Docs -> docs_ui |
| F12, Ctrl+click | go to definition | EditorAct::Definition, engine_complete::go_to_definition |
| Shift+F12 | references (file or project) | EditorAct::References |
| F2 | rename (local / member / project by text) | EditorAct::Rename |
| F9, gutter click | breakpoint (condition window: bp_condition_window) | toggle_breakpoint |
| Alt+Shift+F | format (Ember re-emit; C#: Roslyn) | EditorAct::Format / cs_format |
| Ctrl+Space | completion (engine, then Ember ide::complete; C#: Roslyn) | request_engine_completion / cs_ask_completion |
| Alt+Enter, Ctrl+. | C# quick fixes (code actions) | cs_fixes, cs_fix_window |
| Ctrl+/ | comment toggle (`# ` or `// `) | editor_keys |
| Ctrl+D | duplicate line/selection | editor_keys |
| Ctrl+Shift+K | delete line | editor_keys |
| Alt+Up/Down | move line | editor_keys |
| Tab / Shift+Tab | indent / outdent selection | editor_keys |
| Enter | auto-indent (prefs.auto_indent) | editor_keys |
| Backspace | deletes an empty pair (empty_pair) | editor_keys |
| Up/Down/Enter/Tab/Esc | completion popup | editor_keys |
| Ctrl+Alt+Up/Down, Alt+click | add caret above/below / at click; Esc clears | ui/code/carets.rs caret_keys, apply_carets |
| Ctrl+drop node | drop a scene node as `@onready var` (plain drop = `$Path`) | ide_ui node drop |
| F5/F10/F11/Shift+F11 | debugger continue/over/into/out (Forge debug, dbg.rs) | engine debug |

## Editor features by file
- ide_ui.rs (about 1700 lines): open files (new_open_file, kind_of_path, save_open_file, save_changed_scripts), highlighting (highlight, highlight_as, style_of), draw_file/edit_file (gutter, squiggles, float_hint, current line), completion accept, symbol_menu (right-click), project_refs, breakpoints (bp_target, sync_breakpoints, stop_in_function), .kn compile (compile_kn, compile_all, convert_gd_file), project checks (check_script_files, lint_project, report_script_errors, scan_project_classes, template_diags), locate_and_open, keep_outside_copy (file changed on disk).
- code_extras.rs: outline/symbols (symbols_of), minimap with marks, folding (block_end, hide_lines, fold_all, unfold_at), bookmarks, multi-caret, whitespace tools (convert_indent, trim_lines), open in external editor (external_command, open_external, ide_pick.rs finds VS Code/Rider/etc.), "More" menu (Fold all, Unfold all, Whitespace, Show another script beside it = side view, Run as an editor script, Online class reference), script list, undo steps, spelling in comments/strings (dictionary, spelling_marks), calls/defines, extract_function, drag text.
- find_replace.rs: find/replace in project files (find_replace_window). brackets.rs: matching bracket (code_mask skips strings/comments).
- code_tools.rs: Code tools window: tasks (tasks file, run_task), tests (test_scripts, test_runner, results), snippets, stats (metrics).
- engine_complete.rs: Godot's own completion/hover/definition through the running engine (engine_ide_ready, request/apply pairs), Rust fallback (rust_completion), signature hint (draw_hint), definition_by_kiln, show_symbol_docs.
- docs_ui.rs: class reference browser (pages, members, history go/step, docs_open_at).
- problems.rs: Problems view, explain() plain reasons. known_messages.rs: groups known engine log noise.
- scripts.rs: new script window (templates, languages GD/Ember/C#), attach menu, script cards, code_welcome, uid files.
- csharp_ui.rs: C# tab glue: server start/status, sync on edit/save, completion, signature, hover, definition, references, rename (cs_apply_files), format, quick fixes, build lines into problems, engine swap to the .NET build, banner, language badge.

## C# services (src/services/csharp)
- server.rs: Roslyn `Microsoft.CodeAnalysis.LanguageServer` over stdio. Requests: complete, resolve, hover, signature, definition, references, rename, format, actions/run_action; notifications: sync, saved, close, recheck; diagnostics into marks (QUIET_CODES hides IDE0130). UTF-16 position helpers (to_utf16/from_utf16). No implementation/hierarchy/inlay/semantic tokens/workspace symbols yet.
- install.rs: download on demand with digest check, unpack tar.gz/zip, staged install (pattern to copy for netcoredbg).
- mod.rs: dotnet/engine paths, .csproj/.sln writing, build and build-line parsing, export checks. outline.rs: C# outline without a server.

## Other layers already there
- src/lang/lsp.rs Kiln as LSP server; src/lang/dap.rs Kiln as DAP server in front of Godot; src/lang/lsp_engine.rs, lint_worker.rs Godot analyzer bridge. src/lang/ember (ide.rs, lint.rs).
- Debugger client for Godot: src/modules/engine/debug/dbg.rs.

## Status
- Phase 0 done (this note).
- Phase 1a/1b done: src/ui/code/{text,highlight,brackets,fold,outline,carets,spelling,refactor,drag}.rs (pure helpers; ide_ui and code_extras re-export them). Phase 1c done: view.rs (gutter, gutter clicks, carets, squiggles, lens, spelling, brackets). Next: a CodeView widget (TextEdit + layouter + view.rs) the Code module can use without Engine.

## The Code module (2026-12-02)
- Files: src/modules/code.rs (tab, keys, top bar, tree, tabs, crumbs, split, bottom tabs, quick open, run/watch/check, disk watch, Open-in-Code handoff `open_at`) and src/modules/code/: run.rs (Plan/Runner, spot_in, short_problem), tree.rs (scan, fuzzy), cs.rs (language-server glue for every language: completion, signature, hover, definition, references, format, fixes, rename, semantic tokens), nav.rs (back/forward, peek, implementations, callers, type hierarchy, symbols pickers, rename preview, editor menu, modern C# .editorconfig), debug.rs (build + DAP launch for C#/Rust/Python, breakpoints with options, stack, variables, watch, console), checks.rs (git bars, blame, dotnet test TRX), search.rs (find bar, folder search/replace, file ops, templates), prefs.rs (settings, unsaved prompt, palette, JetBrains keys), history.rs (local history, diffs), sample.rs (scenario project).
- Shared layers: src/ui/code/ (text, highlight + recolor + token colours, brackets + pair colours, fold, outline, carets + caret_keys, spelling, refactor, drag, view (gutter/squiggles), keys (line keys), widget (CodeView: minimap, guides, whitespace, multi-cursor, notes, git bars), terminal (portable-pty + vt100), git). src/lang/dap_client.rs, src/lang/debug.rs, src/lang/servers.rs. LSP client = services/csharp/server.rs (Server::start = Roslyn, start_generic = any server).
- Bottom tabs: Output, Problems (Check everything), Debug, Terminal, Tests, Search, Found.
- Shared editor: Find paints every match (`CodeDoc.found`, `view::paint_found`); an undo or redo that would restore a selection leaves a caret at its end (`widget.rs`).
- Keys (VS Code set): Ctrl+P file, Ctrl+Shift+P commands, Ctrl+Shift+O / Ctrl+T symbols, Ctrl+F/H find/replace, Ctrl+Shift+F folder search, Ctrl+G line, Ctrl+S/Ctrl+Shift+S save, Ctrl+W close, F5 debug/continue, Ctrl+F5 run, Shift+F5 stop, Ctrl+Shift+F5 restart, F6 pause, F9 breakpoint, F10/F11/Shift+F11 steps, Ctrl+F10 run to cursor, F12 / Ctrl+click definition, Alt+F12 peek, Ctrl+F12 implementations, Shift+F12 references, Ctrl+Shift+H callers, F2 rename, Ctrl+. / Alt+Enter fixes, Alt+Shift+F format, Ctrl+Space completion, Alt+Left/Right back/forward, Ctrl+` terminal, Ctrl+Alt+Up/Down + Alt+click carets, Ctrl+Tab next tab. JetBrains set adds Ctrl+B, Ctrl+Alt+B, Shift+F6, Ctrl+Alt+L, Alt+F7, Ctrl+Shift+N, Ctrl+F12 (file symbols).
- Data: <data>/code/{last_folder.txt, settings.json, history/}, <data>/csharp/netcoredbg, <data>/servers/<lang>.
- Forge: More menu "Open in Code" (code::open_at). ONE EDITOR (2026-12-02): ui/code/widget.rs `code_view(ui, doc, prefs, exec, tips, &mut dyn Surround)` is drawn by Code (Plain) and by Forge (ForgeAround in modules/engine/script/ide_ui.rs: keys, script list, outline, shader preview, Godot hover text, completion popup). Change editor behaviour in ui/code, never in one module only. Shared: double-click word select, Ctrl-link underline, gutter tint for breakpoints, sticky header, inline message hidden on the caret line.
- Tests: tests/unit/modules/code/*, tests/unit/ui/code/*, tests/unit/lang/{dap_client,debug,servers}_tests.rs, server tests; e2e_code_* (run, debug, C# errors). They ran in the 2026-12-03 full test run.
- Forge log 2026-12-10 (QA-0013/14): the new-game button says "Create" (plus icon comes from the label, before the word, in every module); "Bring in a Godot game you have…" is "Import from Godot" with the detail in its tooltip; Forge's "Open a Godot game as a project…", "Send this game's improvements back…" and "Get the latest version…" buttons are short with tooltips.
