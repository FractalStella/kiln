# Fonts

- Tab ids: `font`
- Source: src/modules/fonts/tabs/font.rs + font/
- Reference apps: Glyphs, FontForge, Calligraphr
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Must-keeps (UI plan 5.7, picture fonts.png)
- One character grid (the Characters panel). The Sets panel picks what it shows (one set, or only what is not drawn) and what the font covers; the sets stay.
- Panels are on `ui::dock::host` (`font/docks.rs`). Sets (230) and Characters (380, seven wide) stand side by side from 1600 wide; narrower they share one column of 270. Fonts asks the host for a smaller work area (`Content::work_share`), because the grid is a place of work too.
- The bar is one line: with less than `size::LAPTOP` of room the stroke settings are in its ☰, and under 520 the two views are icons alone.
- Glyphs are 512x512 coverage masks, traced to outlines only on export.
- Undrawn characters in the type test show faint in the interface font: the test does not use the fallback font, the export does.
- The tool keys run through `key_lists::FONTS` (the user's own keys).
- Screenshot of the other view: `KILN_SHOT_FONT_VIEW=paper` with `tools/shots.sh`.
