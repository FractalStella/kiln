# Decisions

- 2026-11-23 · Kiln Engine must be general-purpose like Godot/Unity, with genre tools (VN, CG, gallery, gacha) as extras, not the focus.

- 2026-11-23 · No multi-agent runs. Why: they burn the user's tokens faster than they can afford. One session does the work.
- 2026-11-23 · Code has no comments. Why: only AI reads it. Reasons go in [[Why]] (archive) and [[Gotchas]]; old comments: `git show c5f90ed:<path>`.
- 2026-11-23 · Kiln needs no outside software: anything the user relies on becomes a module (next: ProjMan).
- 2026-11-23 · Two editions: Studio (modules) and Engine (modules + engine).
- Earlier · Native Rust (eframe/egui + wgpu), not Godot, for the tools; web Kiln removed. Why: browser too slow for heavy canvases; user asked for "a proper language".
- Earlier · Warm forge look stays; a grey restyle was rejected.
- Earlier · Adult-game workflow: build neutral, generic tools.
