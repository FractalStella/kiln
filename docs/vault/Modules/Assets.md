# Assets

- Tab ids: `library`
- Source: src/modules/library.rs + library/
- Reference apps: Eagle, macOS Finder
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Filter sidebar left, thumbnail grid, preview/details right; primary Export selected.

## Code map
- `Library` (`new()`), `Tab::ui`. Items: `library/items.rs` (`build_items`, `Filter`, `apply`); thumbnails: `library/thumbs.rs` (GPU atlas); export plan + writer: `library/export.rs` (`ExportOpts`, `Plan`, `run`).
- UI: `bar()` = kit top bar: left = search, current filter + count, Sort, thumbnail Size; right = Export (primary: "Export N selected", or "Export all" with nothing selected), ⋯ (select all / deselect / delete, import folder, export whole project, live thumbnails, Make something new), Import….
- `left_panel()` = filter sidebar (kinds, Animated only, `organiser()` folders / categories / created in / tags; folders take dropped cards). `grid()`/`card()` = virtualised thumbnail grid (a "N selected · Deselect" line above it). `details()` = right pane: name, preview, info, Open in, Duplicate / Delete / Export this…, `organise_panel()`, `quick_panel()`, multi-select actions.
- `export_dialog()` = the one export sheet: Format quick choices (per asset kind: PNG, engine files, sprite sheet, frames, GIF, APNG, MP4, WebM, shader), "Exactly what to write" checkboxes, frame options, then "Choose folder and export…" (primary).

## Status
- 2026-11-17: redesigned. Export moved out of the sidebar/details into one primary button + one sheet (the per-asset format buttons are now the sheet's Format row); search/sort/size into the top bar; import/make-new into the bar and ⋯. Esc deselects. Hand-test: export one animated texture as GIF via Export this…, export selected, export all with level, import folder, drag cards onto a folder.

- 2026-11-28: Previews and colours per kind (library/insight.rs).
- 2026-11-30: every export's placement window (`fd/place.rs`) has "Save to assets library". The exporter writes into a holding folder; `fd/inbox.rs` hands finished files to `Shell::keep_in_library`, which adds them (`Library::keep_export`) and saves the project's .kassets.
