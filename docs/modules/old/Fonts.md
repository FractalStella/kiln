# Fonts

- Tab ids: `font`
- Source: src/modules/fonts/tabs/font.rs + font/
- Reference apps: Glyphs, FontForge, Calligraphr
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Must-keeps (UI plan 5.7, picture fonts.png)
- One character grid (the Characters panel). The Sets panel picks what it shows (one set, or only what is not drawn) and what the font covers; the sets stay.
- Panels are on `ui::dock::host` (`font/docks.rs`). Sets and Characters stand side by side from 1400 wide; narrower they share one column, so that both sides still dock at 1024 and the grid stays in sight.
- Glyphs are 512x512 coverage masks, traced to outlines only on export.
- Undrawn characters in the type test show faint in the interface font: the test does not use the fallback font, the export does.
- The tool keys run through `key_lists::FONTS` (the user's own keys).
- Screenshot of the other view: `KILN_SHOT_FONT_VIEW=paper` with `tools/shots.sh`.
