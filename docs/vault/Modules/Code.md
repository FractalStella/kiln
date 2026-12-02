# Code (Kiln IDE) module + shared editor (src/modules/code*, src/ui/code)
- Plan: [[Plans/CodeModule]]. Today the editor lives inside Forge: src/modules/engine/script/* and src/services/csharp/*. Nothing may get lost when Phase 1 moves it to src/ui/code.
- See [[Modules/Ember]] (language + IDE behaviour), [[Modules/Engine]].

## Shortcuts (ide_ui.rs `editor_keys`, code_extras.rs `multi_caret_keys`)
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
| Ctrl+Alt+Up/Down, Alt+click | add caret above/below / at click; Esc clears | multi_caret_keys, apply_carets |
| Ctrl+drop node | drop a scene node as `@onready var` (plain drop = `$Path`) | ide_ui node drop |
| F5/F10/F11/Shift+F11 | debugger continue/over/into/out (Forge debug, dbg.rs) | engine debug |

## Editor features by file
- ide_ui.rs (2486 lines): open files (new_open_file, kind_of_path, save_open_file, save_changed_scripts), highlighting (highlight, highlight_as, style_of), draw_file/edit_file (gutter, squiggles, float_hint, current line), completion accept, symbol_menu (right-click), project_refs, breakpoints (bp_target, sync_breakpoints, stop_in_function), .kn compile (compile_kn, compile_all, convert_gd_file), project checks (check_script_files, lint_project, report_script_errors, scan_project_classes, template_diags), locate_and_open, keep_outside_copy (file changed on disk).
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

## The Code module (2026-12-02, Phase 3 first cut)
- Files: src/modules/code.rs (Code tab: state, keys, top bar, tree, tabs, find bar, bottom Output/Problems/Found, quick open, C# glue), code/run.rs (Plan: .csproj -> `dotnet run --project`, Cargo.toml -> cargo run, loose .cs -> `dotnet run file.cs`, .py/.js/.sh; Runner threads stdout+stderr; spot_in = clickable file:line), code/tree.rs (scan skipping bin/obj/.git/target..., fuzzy, relative).
- Registered: suite.rs Module "code" (GAME group, ext ""), ALL_TABS, shell/tab_table.rs, hearth colour + </> icon, origin_label. Last folder kept in <data>/code/last_folder.txt.
- Keys: Ctrl+P go to file, Ctrl+F find (Enter = next), Ctrl+G line (":N"), Ctrl+S / Ctrl+Shift+S, Ctrl+W close, F5/Ctrl+F5 run, Shift+F5 stop, F12 / Ctrl+click definition (C#), Shift+F12 references (C#), Ctrl+Tab next tab, F9 breakpoint mark (no debugger yet).
- C#: Roslyn Server starts when the folder has a .csproj and dotnet + language server are installed (not the Godot parts). Diags, hover, definition, references.
- Shared editor: src/ui/code/widget.rs `code_view(ui, &mut CodeDoc, &ViewPrefs, exec, tips) -> ViewOut`.
- Tests: tests/unit/modules/code/{run,tree}_tests.rs, tests/unit/ui/code/{widget,brackets}_tests.rs. Not run yet.
- C# extras (code/cs.rs): completion popup, signature help, Alt+Shift+F format, Ctrl+. / Alt+Enter fixes, F2 rename.
- Advent of Code (code/aoc.rs, aoc_ui.rs): AdventOfCode<year> folder; Program.cs prints `AOC|day|part|sample/input|answer|ms`; F5 in an AoC folder passes `-- <day>`; inputs fetched once (never early), cookie/contact in <data>/code (KILN_AOC_DIR overrides); samples/dayNN.expected holds typed sample answers.
