# QA round 1 (owner, 2026-12-02, on 0.31.0)
Rule: work through these one by one, commit and push each fix, no tests until all are done (then ONE full run). Tick here and add the date; finished lines also go to GapsDone.md.

## Install, update, run
- [x] Q1 (2026-12-02) Update check: "Install update" is not shown, the update downloads at once. Show what is new and an Install button; download only after the click.
- [x] Q2 (2026-12-02) Windows setup fails: PowerShell cannot save the Desktop shortcut (DirectoryNotFound: Desktop folder redirected/missing, e.g. OneDrive). No admin prompt either (per-user install is fine, but the shortcut must use the real Desktop path and a missing Desktop must not fail the install).
- [x] Q11 (2026-12-02) Code Run: a net8.0 app fails ("install or update .NET"): Kiln's own dotnet has only 10.0. Roll forward to the newest runtime and prefer a system .NET that has the framework.
- [x] Q41 (2026-12-02: paused game pane shows "Stopped at a breakpoint" + file:line instead of the loading screen; stop location opening already existed; not verified with a real game) Forge: with a breakpoint set the game never launches (loads forever). When a breakpoint is hit, show where it stopped in the code, with the usual debugger behaviour.

## Code module
- [x] Q8 (2026-12-02) Code opens only a folder: offer the current project folder and "New folder" (make a folder/project on the fly, e.g. a C# console project).
- [x] Q9 (2026-12-02) File tree: icons per file type, colours, and Visual Studio-like tools (collapse all, new file/folder buttons, filter, reveal current file, git state colours).
- [x] Q10 (2026-12-02) Delete at the end of a line removes the character before the caret (Delete/Backspace mix-up in a key path).
- [x] Q12 (2026-12-02) Highlighting for more formats: .csproj/.sln/XML, Dockerfile, .gitignore, JSON, YAML, TOML, Markdown, shell, INI, and more.
- [x] Q13 (2026-12-02) Open and preview images (and other non-text files) inside Code.
- [x] Q29 (2026-12-02: solution discovery, install banner, notices, hints banner; verify in QA) IDE features must match the original order (VS Code parity: references, Ctrl+Click, implementations, old-C# hints, ...). Make sure every feature actually works end to end, not only exists.
- [x] Q30 (2026-12-02) Right-click menu items do not work and read oddly: match Visual Studio's names, order and shortcuts (Go To Definition F12, Peek Definition Alt+F12, Go To Implementation Ctrl+F12, Find All References, View Call Hierarchy, Rename, Quick Actions, Breakpoint, Run To Cursor, Cut/Copy/Paste, Outlining, ...). No AI items.

## Forge
- [x] Q7 (2026-12-02) Scripts outline: hide addon scripts (res://addons) by default, show only the user's scripts.
- [x] Q16 (2026-12-02) Drag a scene from the assets onto the scene tree to instance it.
- [x] Q17 (2026-12-02) Add scene list: do not list the scene you are in.
- [x] Q18 (2026-12-02) An instanced DialogueBox scene does not resize properly in the main scene.
- [x] Q20 (2026-12-02: Godot-style toolbar strip across the top of the view; see Log) Godot's top toolbar tools for Control and 3D nodes (anchor presets, container sizing, mesh tools, snapping helpers): add them all.
- [x] Q22 (2026-12-02) The Wiring (signals) panel: icons, colours, easier to read.
- [x] Q23 (2026-12-02: tree data carries sp = script path; click opens it) The script icon on a tree node opens its script.
- [x] Q24 (2026-12-02: method name field + default already existed; now the script opens at the new method after Connect) Connecting a signal must create the handler method in the script, Godot's flow (dialog with method name, then jump to it).
- [x] Q25 (2026-12-02) Inspector: drop the side tabs, one long list (owner overrides the earlier "keep the side tabs" rule).
- [x] Q26 (2026-12-02) Names: "Wiring" -> "Signals", "Main"/"Everyday" -> Godot's own naming or something plain.
- [x] Q28 (2026-12-02: the 3D screen works for flat scenes, empty world; render checked) 2D and 3D in one project/scene like Godot (no 2D-only or 3D-only lock).
- [x] Q34 (2026-12-02: clicking the selected export preset again re-selects it and clears the message; owner asked where: preset list)
- [x] Q35 (2026-12-02: export preset shows the game icon and warns when it is the Kiln logo) Exported games use the Kiln icon by default.
- [x] Q36 (2026-12-02: the marker file now explains itself) The .kiln-build file next to exports: explain or stop writing it.
- [x] Q39 (2026-12-02: Camera preview checkbox also in the view menu, next to Cinematic preview) Camera preview is always visible (can be hidden, but easy to find again).

## Story / dialogue
- [x] Q6 (2026-12-02) The visual novel player from Story: margins, box size, input, overall look.
- [x] Q14 (2026-12-02: re-importing a .kdlg replaces same-id characters and conversations instead of copying) Opening a story file duplicates every character and conversation (created again on each open, maybe via Forge).
- [x] Q15 (2026-12-02: comment nodes start 8 lines tall, grow only past that) Story nodes change size while editing: keep the size (make the base node bigger if needed).
- [x] Q19 (2026-12-02) No dialogue file: show a warning.
- [x] Q21 (2026-12-02) Dialogue box: a signal/method for "dialogue finished".

## Assets, files, git, board, look
- [x] Q3 (2026-12-02: module badge on .kdlg etc. was drawn 20x too big in the library; verified with a headless render) Files panel: purple placeholder bars over file names in the tree and grid (missing icon/thumbnail drawing).
- [x] Q4 (2026-12-02: folder tree menu got Rename and Delete) Folders cannot be deleted.
- [x] Q5 (2026-12-02: thumbnails fitted by aspect in grid, list, hover, details) Scene thumbnail previews are squashed (keep the aspect ratio).
- [x] Q27 (2026-12-02: generated .gd shows as its own file in Files, labelled "made from X.kn"; Scripts list still hides it on purpose) Owner to confirm.
- [x] Q31 (2026-12-02: success toast "Connected to GitHub as ..." in Git and Team; sign-in prompt unchanged) "Connect GitHub" does nothing (maybe already logged in: then say so).
- [x] Q32 (2026-12-02: Ctrl+Enter adds the card and keeps the box open) Board: Ctrl+Enter adds another card.
- [x] Q33 (2026-12-02: colour-coded toolbar icons, dock tabs, signal rows, module badges; owner to list more screens if wanted)
- [x] Q37 (2026-12-02: changed characters highlighted in paired -/+ lines) Git diff: highlight the changed characters inside changed lines.
- [x] Q38 (2026-12-02: project name, Push/Pull and the other action buttons stay pinned above the scrolling pages) Git tracker: no scrolling that hides the Push button; better layout.
- [x] Q40 (2026-12-02: Files tiles show a waveform for sounds and "Aa Gg" for fonts, text head for docs, thumbnails for pictures and scenes; hover card shows the same bigger)
