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
  - `br_props` settings of one category (or search results), app filter badges + "Changed"; rows via `setting_row` / `dyn_row`: name and badge cells of fixed width (`theme::LABEL_W`, `BADGES_W`), so every control starts at the same x. Opens at 480 px; its narrowest (465) is the widest changed row plus a 60 px slider (owner's choice, 2026-12-11, PR #49: widen rather than cut names). The slider budget `ROW_REST` is measured at the default density (Large is still too wide, broken.md).
  - central = drawing pad: play/redraw, colours, background segmented; one preview per app (eye hides it), `step_previews` draws them.
- Top bar: brush name, author · Save to My brushes · ☰ (duplicate, delete, add .kbrush) · **Export** (ember) whose popup holds every format: this brush (.sut/.abr/.brush/.kbrush) and the whole set (.brushset/.abr/zip of .sut/all apps). Export code: `run()` + `sut.rs`, `abr.rs`, `procreate.rs`.

## Status
- 2026-11-17: redesigned to the Brush Studio layout. Exports untested in real apps (see note in memory).
- 2026-12-12 (QA-0088): new setting `wet_dyn` (Wet paint & mixing, "Wetness dynamics", Clip Studio and Kiln rules): scales how much colour Color mixing picks up from the canvas; Paint's Pen pressure rows switch it.

## Changes from the 2026-11-29 sweeps

- G22: export reports side pictures that failed.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.
- 2026-12-11 (F21): the brush, settings, tips and engine moved to `src/gfx/brush/` (the module re-exports them). A fourth app, Kiln Paint (`KILN`), with its own preview, pad choice and badge: it draws the settings two or more apps share plus spray, watercolour edge and fade steps, the way Paint does. "Kiln Paint draws it like" picks whose rules Paint uses for the brush. My brushes is `gfx::brush::library`, shared with Paint. `.kbrushes` is a set, `.kbrush` one brush (not a mismatch).
- 2026-12-11 (F21, owner): My brushes is always Kiln-wide (no per-project brush library). A brush Paint sends (Edit in Brushes) is selected in the set if the set holds it unchanged, else added beside it.
- 2026-12-24 (UI plan 9.2): The open brushes of the set are tabs over the bar (`ui::open_items::Strip`); closing one only puts its tab away. Which are open is not saved.
- 2026-12-25 (audit): undo is `ui::history::Recorder` over the brushes of the set only; which one is in hand, the paper and the try colours are no steps. Deleting from My brushes asks first. Brushes of a file that this version cannot read are kept (`unread`) and saved again.
