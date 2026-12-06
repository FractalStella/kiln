# Questions: decisions waiting for the owner

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, Design.md, Architecture.md or the module note) and act on it.

- Q35: exported games use the Kiln icon by default. Project icon instead, or no Kiln icon?
- Forge: gesture to drag a node out of the scene view onto an `@export` field (dragging in the view moves objects, clicking selects).
- Web export pages: are the names (fullscreen, framed, embed, landing, `kiln-loader.js`) OK? Include send/on messaging in v1?
- Architecture: approve the target tree in docs/vault/Architecture.md before code moves.
- Kiln projects: how far should a Kiln project drive everything (Forge, every module)? Owner wants to discuss (2026-12-06).
- Code module languages: keep Rust, C/C++, Python, TypeScript and Go support? (owner wants to discuss)
- Later: Kiln's own file dialog (project-aware, Kiln's look, with a "System dialog..." button) instead of the system ones (rfd)? Owner: keep the system dialogs for now (2026-12-06).
- Rust style rules (owner 2026-12-06: wait until there are more points). Draft: errors with anyhow + .context; no unwrap/expect on run-time failures (fine on invariants and in tests); one job per function, split files past ~1,000 lines; clear names; no unsafe without a why comment; reuse before writing; rustfmt, no new warnings. Where: CONTRIBUTING.md?
