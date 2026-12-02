# Code: Kiln's own IDE module (plan, 2026-12-02)

Owner: "a new module for code, basically an IDE. Run C# (and potentially other languages) without needing Forge. Forge then calls this module for coding. I want to do Advent of Code this year. At least as many features as VS Code: breakpoints, references, pointing out old C# and how to fix it, Ctrl+Click, where interfaces are implemented, and all related things. Keep the colours, visual design and UX. Look at JetBrains, VS, VS Code, Brackets: what made them useful, how can Kiln compete."

Status: plan only. Nothing built yet. Read this, then Brain/Now.md, then start at Phase 0.

## 1. What made each IDE win (and what Kiln takes from it)
| IDE | Why people chose it | Kiln takes |
|---|---|---|
| VS Code | Starts fast, one window for any language. LSP and DAP made every language "just work". Command palette, Ctrl+P, multi-cursor, extensions, integrated terminal and Git. | The protocol approach: one generic LSP client and one generic DAP client, a server per language. Palette, quick open, multi-cursor, terminal. |
| JetBrains (Rider) | Deep understanding of code: inspections with one-key fixes, safe refactorings, Find Usages, Go to Implementation/Base, hierarchy views, run configurations, a test runner that shows results inline. | Inspections with fixes front and centre (lightbulb, Alt+Enter), hierarchy views, run configurations, inline test results. Roslyn gives this for C#. |
| Visual Studio | The best .NET debugger: conditional breakpoints, data tips, watch, immediate window, hot reload. | Debugger first-class: data tips on hover, watch, conditional/hit-count/log breakpoints, evaluate in a console, hot reload via `dotnet watch`. |
| Brackets | Simple and focused: inline "quick edit" instead of jumping files, live preview, nothing to configure. | Peek in place (definition, references, implementations open inline), zero setup, a live "result" panel for Advent of Code. |

How Kiln competes:
- Zero setup. Kiln already downloads the .NET SDK and the Roslyn language server on demand (src/services/csharp/install.rs). Add the debugger the same way. Open Kiln, pick "Advent of Code 2026", type code, press F5.
- One tool for the whole job: the same editor is Forge's script editor, so game code and puzzle code feel the same.
- Plain words and the warm Kiln look. No hint subtitles. Shortcuts in tooltips, the command palette and F1.
- Built-in Advent of Code flow (section 6). No IDE has that.
- Local history and team/Git already exist in Kiln (Projects module, `.kiln/overwritten`).

## 2. What already exists (reuse, do not rebuild)
Check before building (owner rule "check before building"). Search with `tools/s.sh`.
- Editor UI: `src/modules/engine/script/` (about 7,000 lines): `ide_ui.rs` (editor, gutter, breakpoints, completion, hover, outline, rename, references, go to definition), `code_extras.rs` (multi-caret, minimap, folding, bookmarks, drag text), `find_replace.rs`, `brackets.rs`, `code_tools.rs`, `docs_ui.rs` (reference browser), `problems.rs`, `csharp_ui.rs` (C# tab: completion, quick fixes, format), `engine_complete.rs`.
- C# language server client: `src/services/csharp/server.rs` (Roslyn `Microsoft.CodeAnalysis.LanguageServer` over stdio: sync, diagnostics, complete, resolve, hover, signature, definition, references, rename, format, code actions). Installer: `install.rs`. Outline: `outline.rs`.
- Ember (Kiln's language) analysis: `src/lang/ember/` (`ide.rs` completion/definition/references/rename, `lint.rs`, parser with Godot conformance tests).
- Godot analyzer bridge: `src/lang/lsp_engine.rs`, `lint_worker.rs`. Kiln as an LSP server for outside editors: `src/lang/lsp.rs`. Kiln as a DAP server in front of Godot's debugger: `src/lang/dap.rs`. Godot remote debugger: `src/modules/engine/debug/dbg.rs`.
- Project-wide search: `search_project` in `engine/core/panels.rs`. Git: `src/modules/projects`.
- Module registry: `src/app/suite.rs` (`MODULES`), the `Tab` trait (see `impl Tab for Engine` in `src/modules/engine.rs`), opening files in modules: `crate::tabs::request_open_file`, `file_kinds::module_of`.

## 3. Architecture: build it once, let Forge call it
The generic way: split "editor", "language smarts", "debugger" and "runner" into shared layers. The Code module and Forge both use them. Forge stops owning an editor.

```
src/ui/code/            CodeView: the editor widget (text, gutter, carets, folding, minimap, squiggles,
                        popups for completion/hover/signature, peek window, breadcrumbs, find bar).
                        Knows nothing about languages; asks a LanguageService.
src/lang/service.rs     trait LanguageService + plain data types (Range, Diagnostic, Completion,
                        Location, CodeAction, Symbol, HierarchyItem, InlayHint, SemanticToken).
src/lang/lsp_client.rs  Generic LSP client (generalise services/csharp/server.rs). One per server.
src/lang/servers.rs     Language registry: file kinds → server, how to install (download on demand,
                        same pattern as csharp/install.rs) and how to launch.
src/lang/ember_service.rs  LanguageService for .gd/.kn: Ember analysis + Godot's analyzer via the engine.
src/lang/debug.rs       trait DebugSession (breakpoints incl. condition/hit count/log message,
                        continue/step/run to cursor, threads, stack, scopes, variables, evaluate, watch).
src/lang/dap_client.rs  Generic DAP client (netcoredbg for .NET, debugpy, lldb-dap later).
                        Godot: wrap modules/engine/debug/dbg.rs as a DebugSession.
src/lang/run.rs         Run configurations (command, args, stdin file, env, working folder),
                        output with ANSI colours and clickable file:line, timing.
src/modules/code.rs + src/modules/code/   The Code module: Workspace (a folder), file tree, tabs,
                        panels (Problems, Output, Terminal, Debug, References, Tests), palette,
                        quick open, settings, Advent of Code.
```
Forge integration:
- Forge's Code station shows the same `Workspace` UI with the Godot project folder, with `ember_service` for .gd/.kn, Roslyn for .cs and the Godot `DebugSession`. One shared open-file registry keyed by path, so a script is never open twice with different text.
- "Open in Code" from Forge (and Ctrl+click in Forge Problems) opens the Code module on the project folder at the line. Forge-only parts (scene node completion, `$Node` paths, Godot docs) stay in `ember_service`.
- Move `engine/script/*` into the shared layers step by step. Every step compiles and keeps Forge working.

## 4. Feature list (target: VS Code parity, plus the JetBrains/VS extras marked ★)
Editor: multi-cursor and column select, minimap, folding, sticky scroll, breadcrumbs, bracket pair colours, indent guides, show whitespace, word wrap, split editors, pinned tabs, go to line, find/replace with regex in file and in folder, local history ★, diff view, format on save, auto-save option.
Navigation: Ctrl+click and F12 to definition, Alt+F12 peek ★ (inline, Brackets style), Shift+F12 references panel, Ctrl+F12 go to implementation (where interfaces are implemented), go to base/derived ★, call hierarchy ★, type hierarchy ★, Ctrl+Shift+O symbols in file, Ctrl+T symbols in project, Ctrl+P quick open, Ctrl+Shift+P command palette, back/forward.
Smarts: completion with docs, signature help, hover, semantic colours, inlay hints (parameter names, types), code actions with lightbulb and Ctrl+. / Alt+Enter ★, rename with a preview of every change ★, organize usings, extract method/variable (Roslyn code actions).
"Old C#" ★: turn on Roslyn's style analyzers so modern alternatives show as suggestions with one-key fixes. Kiln writes an `.editorconfig` for new C# projects (and offers it for existing ones) with severity `suggestion`, for example: IDE0090 (`new()`), IDE0161 (file-scoped namespace), IDE0290 (primary constructor), IDE0300-0305 (collection expressions), IDE0063 (simple `using`), IDE0066 (switch expression), IDE0019/0020/0078 (pattern matching), IDE0057 (range operator), IDE0074 (compound assignment), IDE0028 (collection initializer), IDE0270 (null check). Each suggestion shows the plain reason ("C# 12 can write this shorter") and the fix from Roslyn's code action. Check current IDE codes against the Roslyn docs before writing the file. Note `QUIET_CODES` in server.rs hides IDE0130 today; keep that one quiet.
Debugger: breakpoints in the gutter (F9), conditional, hit count, log points ★, exception breakpoints (thrown / unhandled), data tips on hover ★, watch, call stack, threads, variables tree, debug console that evaluates expressions, step over/into/out (F10/F11/Shift+F11), run to cursor, restart, stop. Hot reload via `dotnet watch` ★.
Run and test: F5 debug, Ctrl+F5 run, run configurations, stdin from file, timing, `dotnet test` with results inline next to each test ★ (code lens "Run | Debug").
Workspace: open folder, file tree with the Library's folder colours, new file from templates, integrated terminal, Problems panel for the whole folder, Git changes and blame in the gutter (reuse Projects module), settings page, key maps (VS Code and JetBrains presets; see board card 302 "One key map for all modules").

## 5. C# specifics
- Language: the existing Roslyn client already handles most requests. Add `textDocument/implementation`, `typeHierarchy/*`, `callHierarchy/*` (check which ones this Roslyn server version answers; fall back to references filtered by symbol kind), `textDocument/inlayHint`, `textDocument/semanticTokens/full`, `textDocument/codeLens` if available, `workspace/symbol`.
- Projects without Godot: `dotnet new console` in a Kiln template. A loose single file can run as a file-based app (`dotnet run file.cs`, .NET 10). Check the SDK version Kiln installs supports it.
- Debugging: netcoredbg (MIT, Samsung, GitHub releases) speaks DAP: `netcoredbg --interpreter=vscode`. Download on demand like Roslyn. Launch: build with `dotnet build`, then DAP `launch` with the built dll. Godot C# games: attach netcoredbg to the running engine process later.
- Forge's C# tab (`csharp_ui.rs`) says "Breakpoints do not work in C# scripts yet": this plan fixes that too.

## 6. Advent of Code flow (DROPPED by owner 2026-12-02: no AoC-specific features)
- Home: "Advent of Code" card: pick year, Kiln makes a solution folder with one project and a `DayNN.cs` per day (Part1/Part2 methods, sample input, real input file).
- Input: the user pastes their own session cookie once in the Code settings. Kiln stores it in Kiln's data folder (file readable only by the user) and fetches `https://adventofcode.com/<year>/day/<n>/input` once per day, then keeps the file. Follow AoC's automation rules: cache inputs, never re-download, throttle, and send a User-Agent the user fills in with their own contact. Never fetch before the puzzle unlocks. The agent must never type the cookie: the user enters it.
- Run: one button runs Part 1 and Part 2 on the sample and the real input, shows answers, time and memory, and copies an answer on click. Sample answers can be typed in to get a green tick.
- Submit stays a manual click (opens the puzzle page), so nothing posts answers automatically.
- Debug any day with F5 on that day.

## 7. Design rules (owner)
- Keep Kiln's warm look and colours (`theme::*`, `forge_ui`). Godot-style aligned rows for settings. One orange (primary) action per screen.
- No hint subtitles or filler text. Shortcuts go in tooltips, the palette and F1 help.
- No text overlap (detector tests exist). Panels dock and drag like Forge's (`engine/core/docking.rs`).
- Plain words: "Go to where it is implemented", not "Navigate to implementation".

## 8. Order of work (one sustained effort; tick each line here when done)
- [x] Phase 0 (2026-12-02, Modules/Code.md): inventory. Write Modules/Code.md: every feature in engine/script/* and services/csharp, which file, which shortcut. No code.
- [~] Phase 1 (2026-12-02, mostly: src/ui/code/{text,highlight,brackets,fold,outline,carets,spelling,refactor,drag,view,keys,widget}.rs; Forge shares helpers, painting and line keys but still runs its own edit_file loop around them): extract `CodeView` (src/ui/code) out of ide_ui.rs/code_extras.rs with no behaviour change. Forge uses it. Compile.
- [~] Phase 2 (2026-12-02: one generic LSP client = csharp::server::Server with start_generic; no LanguageService trait and no Ember service yet, Forge not moved; see Gaps): `LanguageService` trait. Ember/Godot implementation and a generic LSP client made from services/csharp/server.rs. Forge's .gd/.kn/.cs editing goes through the trait.
- [x] Phase 3 (2026-12-02: folder, tree, tabs, Ctrl+P, find/go to line, run + input file + clickable output, Problems, C# hover/definition/references; see Modules/Code.md): the Code module: suite entry (id "code"), open folder, file tree, tabs, Problems, Output, quick open, command palette, Run (`dotnet run`). File kinds: .cs .csproj .sln .json .md .txt .gd .kn, plus a plain-text fallback.
- [x] Phase 4 (2026-12-02: dap_client, debug Session, netcoredbg; Godot session not wrapped, see Gaps): debugger: `DebugSession` trait, DAP client, netcoredbg install, breakpoint UI shared with Forge's Godot debugger.
- [x] Phase 5 (2026-12-02, inlay hints missing, see Gaps): navigation and refactoring (peek, implementations, hierarchies, rename preview, code actions, inlay hints, semantic colours, "old C#" .editorconfig).
- [x] Phase 6 dropped (owner 2026-12-02: "dont do AoC specific things"). Built once, deleted the same day. No AoC-specific features; general run/input-file/output stays.
- [x] Phase 7 (2026-12-02): terminal (portable-pty + vt100 crates, both MIT), Git gutter and blame, test runner with inline results.
- [x] Phase 8 (2026-12-02: rust-analyzer + clangd downloads, others from PATH; lldb-dap, debugpy): other languages through `servers.rs` (rust-analyzer, clangd, basedpyright, typescript-language-server; DAP: debugpy, lldb-dap). Download on demand. Check each licence first.
- [ ] Final: ONE unthrottled `tools/test.sh full` run including screenshots of the Code module (empty, with a folder, debugging, AoC). Fix, re-run only the fixes, `./install.sh`. Gaps.md for anything left.

Tests to write along the way (run only at the end): unit tests for the LSP and DAP message handling (tests/unit/lang/...), the AoC folder layout and input cache (no network in unit tests), `.editorconfig` content; e2e tests that open a C# console project, set a breakpoint, run to it and read a variable; Forge still edits and debugs .gd after Phase 1-2 (existing e2e tests cover this).

## 9. Instructions for the next agent
- Start with CLAUDE.md, Brain/Now.md, Brain/Tokens.md, then this file. Do not read engine/script/* whole: use `tools/s.sh` and line ranges.
- Owner rules apply: compile only while working (`tools/check.sh`), one test run at the very end, unthrottled. Commit after each piece that compiles. Log lines with `>>`. Keep Now.md current. No agents. No push or release unless asked.
- Before adding a dependency, check its licence (MIT/Apache/BSD only) and size, and say so in Brain/Decisions.md.
- Before Phase 1, record the shortcuts and behaviour of Forge's code editor so nothing gets lost in the move (Phase 0 note).
- If a Roslyn request is missing in the installed server version, write it in Gaps.md and use the fallback; do not invent results.
