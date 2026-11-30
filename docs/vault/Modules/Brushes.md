# Brushes

- Tab ids: `brushes`
- Source: src/modules/brushes.rs + brushes/
- Reference apps: Procreate Brush Studio
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Brush list left, settings categories middle, drawing pad right; primary Export set.

## Code map
- `brushes.rs`: `Brushes` (state: `set`, `info: SetInfo`, previews, `section` = current category, `filter`, `search`), all UI in `Tab::ui`.
- Columns, left to right (all `egui::Panel::left` + central):
  - `br_set` library: this set (name, brushes, + New brush menu with presets), My brushes (saved `.kbrush`, + to add, ✕ to remove).
  - `br_cats` categories (`settings::SECTIONS`) with a search box; ember dot = something changed in it.
  - `br_props` settings of one category (or search results), app filter badges + "Changed"; rows via `setting_row` / `dyn_row`.
  - central = drawing pad: play/redraw, colours, background segmented; one preview per app (eye hides it), `step_previews` draws them.
- Top bar: brush name, author · Save to My brushes · ⋯ (duplicate, delete, add .kbrush) · **Export** (ember) whose popup holds every format: this brush (.sut/.abr/.brush/.kbrush) and the whole set (.brushset/.abr/zip of .sut/all apps). Export code: `run()` + `sut.rs`, `abr.rs`, `procreate.rs`.

## Status
- 2026-11-17: redesigned to the Brush Studio layout. Exports untested in real apps (see note in memory).

## Changes from the 2026-11-29 sweeps

- G22: export reports side pictures that failed.
- Source: the board cards 238-290 and Plans/AimCheck, AimCheck2. Written 2026-11-30 from those lists; each line was not re-checked in the code.
