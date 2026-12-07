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
- Git merge driver (branch refactor): Kiln's merge now runs for every file in a command-line `git merge` (`* merge=kiln` in .git/info/attributes). For a plain code file with a real clash it keeps your side and saves both sides to .git/kiln-rescue, where git used to leave conflict markers. Keep that, or let Kiln's driver hand text files it cannot merge back to git (conflict markers)?
- Export templates download size: the packs' sizes are only known once Kiln reads the release, so the Build page buttons no longer show "138 MB" / "1 GB"; the size appears in the log when the download starts. OK, or look the sizes up when the page opens?
- Shared library: where does it live (Kiln's data folder or a folder the user picks)?
- Shared library: when a project uses a library asset, does it copy it (project stays self-contained) or point to it (saves space, breaks if removed from the library)?
- Shared library: may only the module that made an asset change it (Forge uses Paint's picture read-only and opens it in Paint to edit), or can any module change it?


- LICENCE.md (Fractal): kept short on purpose. Fill in the copyright holder (a person or a registered company, not "Kiln") and a contact. Copyright of code written by others (the architecture rework) stays with its authors unless they assign it in writing: decide this between you. How players see the licence (Help > About, the website's download page). Not legal advice: have it checked before Kiln leaves closed beta.
- Release branch (beta): pull requests now go to release. When is release merged into master, and should tools/release.sh publish betas from release (as pre-releases) or only stable versions from master?
- Saved tokens on a Linux desktop with no password store running (no GNOME Keyring or KWallet): today the GitHub token and itch key are then written as plain text in Kiln's settings. Keep that, or refuse to save them and say why?
