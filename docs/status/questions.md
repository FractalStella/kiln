# Questions: decisions waiting for the user

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, docs/design.md, docs/architecture.md, docs/coding.md or the module note) and act on it.

- CLAUDE.md names `chip_toggle` as an example of a kit helper; it is gone (UI plan 2.2). May it say `kit::switch` instead?
- Forge: gesture to drag a node out of the scene view onto an `@export` field (dragging in the view moves objects, clicking selects).
- Web export pages: are the names (fullscreen, framed, embed, landing, `kiln-loader.js`) OK? Include send/on messaging in v1?

## Ink for dialogue? (2026-12-09, Xwilarg; looked into 2026-12-25 at the owner's request)
Idea: the Dialogue package plays Ink (a known language with its own editor, Inky), so games can write conversations without Story, and most of our own runner and importer goes. Story would export Ink instead of .kdlg.
It can be built in, for GDScript games and the web, without C#:
- Compile .ink in Kiln: the crate `bladeink-compiler` (2.1.0, Apache-2.0, pure Rust, first published in April 2026; its `tests` were not run). This was the open point: inkle's own compiler is C#.
- Play it in games: inkcpp (C++, MIT, "all features of ink 1.1") in Kiln's engine module. The Godot add-on InkForGodot (MIT, 1.0.0 of late 2026) plays it that way in GDScript and web games.
- Catch: per InkForGodot, a save made in one version of the story does not load in a newer one, so a game that is updated would lose the place in its conversations. Has to be solved before anything is replaced.
- Not good enough: inkgd (GDScript; no release for Godot 4, slower), godot-ink (needs the .NET Godot, no web), the Rust player `bladeink` (Rust would have to be linked into every export template).
Two external dependencies (approval, docs/dependencies.md) and new engines.

- Sentence case (2026-12-10, overnight): section titles, headings and labels across Kiln are now sentence case with no spaced-out capitals (theme::section and about 30 labels). Kept in capitals: the module names stamped on the Home hearth bricks (hearth::tile), treated as part of the brick logo. Should those become sentence case too?
- Home look, left as it was (2026-12-10, design review): the module mark sits on a tinted square well (paint::mark_well), and the project card and hearth bricks have their own border styles. design-reviewer flagged both as older than this work. Flatten them to the kit's plain card, or keep them as Home's own look?
- "Esc stops the game" caption (2026-12-10, QA-0011): the small muted label at the end of the Forge game toolbar (stage/game_view.rs) is the same kind of hint as "Esc closes", but tests/unit/app/shell/dogfood/input.rs clicks it as the "game is running" marker (4 places). Remove it and rewrite those tests around the Stop chip, or keep it? Left in for now.
- File formats (2026-12-12, task 11, docs/file-formats.md section 6): tile size 256; kind names; folder name kiln-store/.
- Home restyle (redesign): the Home templates and the module switcher were removed by the restyle. Confirm they should stay gone, or say where they come back.
- Forge naming (2026-12-21): Ctrl+G "Put the selection in a group node" and the tool column's Group button (clicking a child picks the group) share a name. Rename one? And "Maximise the view" (Shift+Space) is a third cousin of Focus mode: keep, merge or drop?
