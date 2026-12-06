# Questions: decisions waiting for the owner

Ask, do not guess. When answered, delete the line, write the answer where it belongs (CLAUDE.md, Design.md, Architecture.md or the module note) and act on it.

- Q35: exported games use the Kiln icon by default. Project icon instead, or no Kiln icon?
- Forge: gesture to drag a node out of the scene view onto an `@export` field (dragging in the view moves objects, clicking selects).
- Web export pages: are the names (fullscreen, framed, embed, landing, `kiln-loader.js`) OK? Include send/on messaging in v1?
- Architecture: approve the target tree in docs/vault/Architecture.md before code moves.
- Kiln projects: how far should a Kiln project drive everything (Forge, every module)? Owner wants to discuss (2026-12-06).
- Code module languages: keep Rust, C/C++, Python, TypeScript and Go support? (owner wants to discuss)
- Self-hosted server (`kiln-native --serve`, src/services/server): accounts, cloud saves and message relay for games, with password hashing and TLS. Does it fit "no Kiln accounts or servers" (it is for players of games made with Kiln, run by the game maker), or should it go?
- ffmpeg on Windows is downloaded from BtbN's "latest" GPL build with no pinned version or checksum. Pin it, or use another build?
