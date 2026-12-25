# Questions: decisions waiting for the user

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, docs/design.md, docs/architecture.md, docs/coding.md or the module note) and act on it.

- CLAUDE.md names `chip_toggle` as an example of a kit helper; it is gone (UI plan 2.2). May it say `kit::switch` instead?
- Forge: gesture to drag a node out of the scene view onto an `@export` field (dragging in the view moves objects, clicking selects).
- Web export pages: are the names (fullscreen, framed, embed, landing, `kiln-loader.js`) OK? Include send/on messaging in v1?
- Kiln projects: how far should a Kiln project drive everything (Forge, every module)? To discuss.
- Shared library: where does it live (Kiln's data folder or a folder the user picks)?
- Shared library: may only the module that made an asset change it (Forge uses Paint's picture read-only and opens it in Paint to edit), or can any module change it?


- LICENCE.md (Fractal): kept short on purpose. Fill in the copyright holder (a person or a registered company, not "Kiln") and a contact. Copyright of code written by others (the architecture rework) stays with its authors unless they assign it in writing: decide this between you. How players see the licence (Help > About, the website's download page). Not legal advice: have it checked before Kiln leaves closed beta.
- Kiln's Godot (Fractal to confirm): a fork made for Kiln, no stock-Godot compatibility kept, games exported with Kiln's own templates; engine changes for what costs games nothing or every game needs, optional features as Kit packages (docs/architecture.md, Kiln's Godot). Agreed with Xwilarg 2026-12-07.
- Rig 2D export to Godot (for the Rig 2D review): today a character goes out as a .glb (layers as 3D meshes), fixed on import by KilnRigImport in Kiln's engine. Port it to native Godot 2D instead (Skeleton2D, Bone2D, one Polygon2D per layer, AnimationPlayer, written as a .tscn by Kiln)? Easy: bones and weights, order, show/hide, opacity, blend modes, cameras. Medium: masks. Hard: morph shapes (Polygon2D has none) and the screen effects (built on the 3D pipeline). Check the morphs first with a small test. If it goes native, KilnRigImport can be deleted.

## Ink for dialogue? (2026-12-09, Xwilarg; for Fractal too)
Idea: let the Dialogue package play Ink (a known, documented language with its own editor, Inky), so games can write conversations without Story, and drop most of our own runner (433 lines) and importer. Story would export Ink instead of .kdlg (a Rust Ink writer, mapping portraits and expressions to tags, functions to external functions). All three runtimes are MIT:
1. inkgd: pure GDScript, any game, no build change; Godot 4 only on an unreleased `godot4` branch, slower than the original.
2. godot-ink (GodotInk): maintained, wraps inkle's C# runtime; needs the .NET Godot, so every Kiln game would be C# and could not export to the web.
3. inkcpp: C++ runtime compiled into Kiln's Godot fork (fast, GDScript, web); to check first: how .ink source is compiled without inkle's C# compiler. Needs Fractal's engine rebuild.
Any of them is an external dependency (approval, docs/dependencies.md). Meanwhile the package documents the .kdlg format in its README.
- Sentence case (2026-12-10, overnight): section titles, headings and labels across Kiln are now sentence case with no spaced-out capitals (theme::section and about 30 labels). Kept in capitals: the module names stamped on the Home hearth bricks (hearth::tile), treated as part of the brick logo. Should those become sentence case too?
- Home look, left as it was (2026-12-10, design review): the module mark sits on a tinted square well (paint::mark_well), and the project card and hearth bricks have their own border styles. design-reviewer flagged both as older than this work. Flatten them to the kit's plain card, or keep them as Home's own look?
- "Esc stops the game" caption (2026-12-10, QA-0011): the small muted label at the end of the Forge game toolbar (stage/game_view.rs) is the same kind of hint as "Esc closes", but tests/unit/app/shell/dogfood/input.rs clicks it as the "game is running" marker (4 places). Remove it and rewrite those tests around the Stop chip, or keep it? Left in for now.
- SweaterWeather adult background (2026-12-12, QA-0095): ember_sweaterweather_nsfw.jpg has no credit file in assets/licenses. Licence and artist link for it? Not asked yet.
- NehNeh background pictures (2026-12-11): the 4 pictures (incl. the adult one) have no credit file in assets/licenses. The owner said "not now": add the licence and artist link when known.
- KilnLint and the host display server editor-only (2026-12-11, approved by the user once Fractal confirms): wrap kiln_lint.h and display_server_kiln in `#ifdef TOOLS_ENABLED` like kiln_tools.h? Waiting for Fractal to confirm nothing in exported games uses them.
- File formats (2026-12-12, task 11, docs/file-formats.md section 6): tile size 256; kind names; folder name kiln-store/.
- Home restyle (redesign): the Home templates and the module switcher were removed by the restyle. Confirm they should stay gone, or say where they come back.
- Forge naming (2026-12-21): Ctrl+G "Put the selection in a group node" and the tool column's Group button (clicking a child picks the group) share a name. Rename one? And "Maximise the view" (Shift+Space) is a third cousin of Focus mode: keep, merge or drop?
