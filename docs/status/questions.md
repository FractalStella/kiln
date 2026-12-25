# Questions: decisions waiting for the user

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, docs/design.md, docs/architecture.md, docs/coding.md or the module note) and act on it.

## Ink for dialogue? (2026-12-09, Xwilarg; looked into 2026-12-25 at the owner's request)
Idea: the Dialogue package plays Ink (a known language with its own editor, Inky), so games can write conversations without Story, and most of our own runner and importer goes. Story would export Ink instead of .kdlg.
It can be built in, for GDScript games and the web, without C#:
- Compile .ink in Kiln: the crate `bladeink-compiler` (2.1.0, Apache-2.0, pure Rust, first published in April 2026; its `tests` were not run). This was the open point: inkle's own compiler is C#.
- Play it in games: inkcpp (C++, MIT, "all features of ink 1.1") in Kiln's engine module. The Godot add-on InkForGodot (MIT, 1.0.0 of late 2026) plays it that way in GDScript and web games.
- Catch: per InkForGodot, a save made in one version of the story does not load in a newer one, so a game that is updated would lose the place in its conversations. Has to be solved before anything is replaced.
- Not good enough: inkgd (GDScript; no release for Godot 4, slower), godot-ink (needs the .NET Godot, no web), the Rust player `bladeink` (Rust would have to be linked into every export template).
Two external dependencies (approval, docs/dependencies.md) and new engines.

