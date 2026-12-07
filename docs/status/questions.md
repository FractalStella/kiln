# Questions: decisions waiting for the user

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, docs/design.md, docs/architecture.md, docs/coding.md or the module note) and act on it.

- Q35: exported games use the Kiln icon by default. Project icon instead, or no Kiln icon?
- Forge: gesture to drag a node out of the scene view onto an `@export` field (dragging in the view moves objects, clicking selects).
- Web export pages: are the names (fullscreen, framed, embed, landing, `kiln-loader.js`) OK? Include send/on messaging in v1?
- Architecture: approve the target tree in docs/architecture.md before code moves.
- Kiln projects: how far should a Kiln project drive everything (Forge, every module)? To discuss.
- Code module languages: keep Rust, C/C++, Python, TypeScript and Go support? (to discuss)
- Later: Kiln's own file dialog (project-aware, Kiln's look, with a "System dialog..." button) instead of the system ones (rfd)? Decided: keep the system dialogs for now (2026-12-06).
- Top bar: should its tabs only ever open whole modules, with Settings, Git Tracker and Team as panels opened from buttons? To review (removed from design.md 2026-12-06).
- Shared library: where does it live (Kiln's data folder or a folder the user picks)?
- Shared library: when a project uses a library asset, does it copy it (project stays self-contained) or point to it (saves space, breaks if removed from the library)?
- Shared library: may only the module that made an asset change it (Forge uses Paint's picture read-only and opens it in Paint to edit), or can any module change it?
- EULA.md (Fractal): players never see it today (releases upload bare programs, the Windows "setup" is a copy of the program, About shows only third-party credits). Show it in About and/or ship it with each release? Also out of date: it mentions the Kiln server (`kiln-rs --serve`, being removed) and Godot's licence files "next to the engine" (engine/godot-LICENSE.txt), which nothing ships (Godot's MIT notice is in About's credits).
