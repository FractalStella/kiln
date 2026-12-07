# Fonts

- Tab ids: `font`
- Source: src/modules/font.rs + font/
- Reference apps: Glyphs, FontForge, Calligraphr
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Glyph GRID overview (all characters, drawn/undrawn) → open a glyph in a big editor with a tools strip; type-test line; template print/scan as a guided flow; primary Export font.

## Code map
- `font.rs`: `FontTab` (state) + `Doc` (saved font settings). Glyphs are 512x512 coverage masks (`masks`), traced to outlines on export.
- Views: `enum View { Glyphs, Draw, Paper }` (field `view`), switched by the segmented control in `top_bar`. `Tab::ui` picks the panels per view.
- Top bar (`top_bar`): font name · Characters / Draw / Print & scan · "n / m drawn" · undo/redo · Font info · ⋯ · **Export font** (ember).
  - `export_sheet`: popup under Export: designer, smoothing, fallback font for undrawn characters, "Save .ttf…".
  - `info_window`: "Font info" window: spacing (side room, space, letter, line) + guide-line heights.
  - ⋯: save template pages, import filled pages, build accents, clear character, pen pressure.
- Characters view: `sets_panel` (left: character sets by group, extra characters, ligatures, accents builder) + `glyph_grid`/`big_cell` (centre; click = open in Draw, right-click = copy/paste/clear) + `preview_panel` (bottom type test).
- Draw view: `tool_strip` (left column) + `tool_options` (strip over the canvas: ‹ char ›, tool options, guide letter) + `canvas_ui` + `glyph_panel` (right: this character, its own spacing, a small grid to hop) + type test.
- Print & scan view: `paper_view` = 3 step cards (`paper_step_pages` draws a page preview with `sheet::grid`).
- Export / IO: `export_font` (→ `build_font` → `ttf.rs`), `export_template` + `import_pages` (`sheet.rs`), `fallback.rs`, `trace.rs`, `chars.rs` (sets, accents).
- Screenshots of the other views: `KILN_SHOT_FONT_VIEW=draw|paper` with the `ui_shots` test.

## Status
- 2026-11-17: redesigned (three views, Export sheet, Font info window). Every old control kept; keys: tool keys / brackets / Shift+arrows only in Draw, Enter opens Draw from the grid. Hand-test: export sheet popup (fallback "Choose…" file dialog), right-click menu on grid tiles, Font info window position.
