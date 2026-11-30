# Notes

- Tab ids: `notes`
- Source: src/modules/desk/notes.rs
- Reference apps: Obsidian
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Note list/tree left, editor, backlinks.

## Code map
- `src/modules/desk/notes.rs`: `Notes` (`fresh()`), `Tab::ui`; `run()` new/import/export/delete, `links()`, `tags()`, `backlinks()`.
- Layout (Obsidian): top bar = segmented Write / Split / Read | note count, ⋯ (import folder, export files, delete), New note (primary). Left: search, tag chips, notes by folder (right-click: pin, delete). Centre: big title + editor/preview. Right: Properties (folder, pinned), links out, Mentioned in (backlinks), tags.

## Status
- 2026-11-17: redesigned. Notebook buttons moved from the right panel into ⋯; view switch moved to the top bar; empty state offers New note / Import.

## Changes from the 2026-11-29 sweeps

- F1: deleting a note asks first or can be undone.
- F2: same for Team people, Sound FX sounds and Particle emitters.
- G12: one way to do each thing on empty screens.
- Source: the board cards 238-290 and Plans/AimCheck, AimCheck2. Written 2026-11-30 from those lists; each line was not re-checked in the code.
