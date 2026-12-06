# Decisions

- 2026-11-23 · Kiln Engine must be general-purpose like Godot/Unity, with genre tools (VN, CG, gallery, gacha) as extras, not the focus.

- 2026-11-23 · No multi-agent runs. Why: they burn the user's tokens faster than they can afford. One session does the work.
- 2026-11-23 · Code has no comments. Why: only AI reads it. Reasons go in [[Why]] (archive) and [[Gotchas]]; old comments: `git show c5f90ed:<path>`.
- 2026-11-23 · Kiln needs no outside software: anything the user relies on becomes a module (next: ProjMan).
- 2026-11-23 · Two editions: Studio (modules) and Engine (modules + engine).
- Earlier · Native Rust (eframe/egui + wgpu), not Godot, for the tools; web Kiln removed. Why: browser too slow for heavy canvases; user asked for "a proper language".
- Earlier · Warm forge look stays; a grey restyle was rejected.
- Earlier · Adult-game workflow: build neutral, generic tools.

- 2026-11-23 (evening, owner): the Engine is a general-purpose, blank-by-default engine like Godot and Unity. Genre templates, pre-built systems and the Cast/Moments/Flow/Ledger workflow are not the product; they stay only as optional packages. Rejected: genre templates on the start page, a story-pipeline home page, calling the module Godot-in-Kiln. Why: owner wants to build anything and called the premade-systems approach RPG Maker style. See [[Design]].
- 2026-11-28 (owner): scripts are GDScript and Ember only. No C#/.NET engine, now or later. Ember's C#-like writing style stays, it is part of Ember.
- 2026-11-28 (later the same day): C# returns as an optional extra download for Forge, replacing the earlier "no C#". No web export for C# games for now. Windows and Linux both supported. Games target net10.0 because .NET 8 is out of support; the engine's own libraries stay net8.0 with roll-forward.
- 2026-11-28: Kiln projects are the only project list. Forge opens the active project's game and has no project manager of its own.
- 2026-11-29: in a project, files save inside it by default. Module files go in the project folder; exports in assets/<module> (inside the game if the project has exactly one). Nothing is replaced without asking.
- 2026-11-29: project folders are by file kind, never by the program that made the file. The editor files go to source/, writing and planning to docs/. This replaces assets/<module>.
- 2026-11-29 (owner, approved mockups): inspector pages use engine class names as titles; bottom dock has six tabs (Files, Animate, Tiles, Audio, Output, Changes). No explanatory subtitle under headings.
- 2026-11-29 (owner): on-screen writing is minimal. Delete lines that restate a heading or sell a feature; keep needed instructions as one short sentence.
- 2026-11-29 (owner, card KLN-246): a project's module source files go in kiln/<module>/. This replaces the earlier by-kind source/ and docs/ folders for source files. Exports still go by file kind.
- 2026-11-29 (owner, KLN-247): files Kiln makes for the game stay out of git and are rebuilt (option C: Godot IDs and import settings backed up in kiln/godot_ids.json, which is committed). Each project can instead choose to commit them (option B), in Project settings, Game files.

- 2026-11-30 Blender: hybrid. Kiln keeps live editing; Blender is an optional separate program for heavy jobs (render, bake, retopology), offered with a download button. Never linked into Kiln. See Plans/BlenderBackend.md. Not built yet.
- 2026-11-30 Modules: Animate, Sound FX, World tab, Pose and Rooms may be merged; Story stays its own module. No agents for this work.
- 2026-11-30 (owner): Kiln is closed source. Blender scripts are the only GPL part, as separate files. Blender can be downloaded from inside Kiln.

## Owner decisions, 2026-11-30 (gap questions)
- Old Python ProjMan: retired 2026-11-30, moved to ~/Documents/Retired/projman-2026-11-30 (program and menu entry; nothing deleted).
- Direction: Kiln is a one-studio tool. Plugins, better export than Godot, and modules that export directly and automatically into the game, so no time goes into sorting files and exporting.
- Godot add-on parts Kiln does not support: remove them.
- Saving: a new asset saves into the project. Every export button also offers "Save to assets library". Project first, library second. As few file dialogs as possible.
- Built-in samples: keep the exact-match "untouched" rule.
- C# download: upload it to the releases if missing.
- C#-style conversion: make it lossless.
- Redesign everything, current panels included: positions, docks, the small rounded boxes (often misaligned, hard to read). Audit, then fix.
- Card #225 stays tentative.
- F7/F8 keys: keep as they are (told of the F8 Stop/Step default overlap).
- 2026-11-30 owner: offscreen screenshot renders are allowed for the redesign audit; driving the real GUI on DP-2 is allowed for the Dogfood part of order 3.
- 2026-11-30 · Owner: rename the two "Model" switches after what they do (now Build | Pose | Rooms and Shape | Animate). Background pattern stays on by default. ProjMan stays retired. C# conversion may change: header comments stay put, own constants keep their names.
- 2026-11-30 · Owner: never leave work open just waiting for a hand test, a login, hardware or anything else Claude cannot do here. Close it, marked not verified; the owner reviews overall later.
- 2026-12-01 · Owner: Kiln will never do iOS. Do not list iOS work as a gap.
- 2026-12-01 · Owner: drop Live2D and Spine support. Do not list them as gaps.
- 2026-12-01 · Owner: drop what cannot be built here (macOS engine and installers, notarisation, code signing, Steam Workshop, legal review, machine translation, password reset emails) plus DRM and the AI assistant. Not gaps.
- 2026-12-01 · Owner: drop live share and extensions. Keep the installer (Windows only; macOS installers are dropped).
- 2026-12-01 · Owner: before building anything, check whether Kiln already has it. Never duplicate.

## Export templates download (2026-12-01)
Owner: what GitHub downloads cannot include is hosted on the owner's server with a download button in Kiln. File: kiln.genofrac.com/downloads/ (deploy.sh excludes /downloads/ from rsync --delete). New templates: zip dist/templates/{4.7.stable,slim} + Godot licences, upload under a new name, update URL and SHA256 in src/modules/engine/project/export.rs.

## Panels, not modules (2026-12-01)
Owner: Settings and Git tracking are not modules; things should sit as menus on top. Settings (customize), Git Tracker (projects) and Team are panels: `suite::is_panel`, `switch_to` opens them in `Shell::sheet_window` (a window over the current work), they never go on the wall or tab strip. Entry: top bar Settings menu, Git button (branch, changed files, commits to push), identity chip. Owner also: anything Kiln can do by itself (merging, re-reading) must be automatic, never an extra button.

## GitHub sign-in app (2026-12-02)
Owner registered the Kiln OAuth app (Device Flow on, no client secret). Client ID lives in assets/github_client_id.txt; build.rs bakes it into every build unless KILN_GITHUB_CLIENT_ID is set. Not secret.

## Every module merges with git (2026-12-02)
Owner rule: every module works with git and merges properly, by Kiln, no extra steps. One engine: src/modules/projects/kiln_merge.rs (3-way). Zip project files merge entry by entry; JSON merges structurally (lists of items by id/uid/key/name, plain lists line-by-line, multi-line strings line-by-line, next* counters take the larger); PNG layers merge pixel by pixel; text line by line (util/textmerge.rs, shared with Forge); Godot scenes use Forge's merge_scene. Items both people added with the same number: theirs is renumbered with its links and files. Where both changed the very same value, yours is kept and both versions go to .git/kiln-rescue/<time>-merged. Pull and branch merge set uncommitted work aside and merge it back (net::shelve/put_back).

## Node editors share one kit (2026-12-02)
src/ui/nodekit.rs: selection (Picks), groups and bend points (Layout, stored in each graph with serde default), Shift+drag / Ctrl+click / Ctrl+G / double-click a line. Used by Model nodes (scene3d/nodeui.rs) and Texture Nodes (nodes.rs). Story keeps its own older version; Forge's visual shader uses Godot frames and reroute nodes so files stay Godot files.

## Forge looks familiar to Godot users (2026-12-02)
Owner compared Forge with Godot and VS Code. Inspector values fill one aligned column (like Godot); a resource is one field (click to expand its values) plus a ▾ menu; node families use Godot's colours (2D blue, 3D red, UI green) because orange already means "selected" in Kiln; the code editor shows each line's problem at the end of the line (VS Code "error lens"); the Reference lists every Godot class by group and has a Jump bar.

## netcoredbg for the Code module debugger (2026-12-02)
Samsung/netcoredbg (MIT) speaks DAP (`--interpreter=vscode`), ~3.5 MB. Pinned 3.2.0-1092 with the sha256 from its GitHub release, downloaded on first F5 into <data>/csharp/netcoredbg (services/csharp/debugger.rs). Microsoft's vsdbg is not allowed outside VS products, so it is not an option.

## Terminal crates (2026-12-02)
portable-pty 0.9 (wezterm, MIT) for the pseudo-terminal on Linux and Windows (ConPTY), vt100 0.18 (MIT) to parse the screen. Both small, pure Rust. Used by src/ui/code/terminal.rs (Code module Terminal tab).

## Other languages in the Code module (2026-12-02)
One LSP client for all languages: csharp::server::Server (Roslyn path via start, any other server via start_generic). src/lang/servers.rs lists servers. Downloads only where a single pinned, checksummed archive exists: rust-analyzer (MIT/Apache) and clangd (Apache-2.0 with LLVM exception). Python, TypeScript and Go servers need their own toolchains, so Kiln uses them from PATH and says how to install them. Debug adapters: netcoredbg (C#), lldb-dap from PATH (Rust/C/C++), debugpy via python (Python).
- 2026-12-06 (owner): Unity export dropped; Kiln exports to Godot only. Unity camera controls (Forge NavStyle) stay, they are a UX habit, not an export.

- 2026-12 (owner): dropped for good: iOS, macOS engine/installers, notarisation, code signing, DRM, Steam Workshop, legal review, machine translation, password reset email, AI assistant, live share, extensions, Live2D, Spine. Kept: Windows installer.
- 2026-12-06 (owner): the no-comments rule is dropped; comments are allowed again. Replaces the 2026-11-23 entry.
