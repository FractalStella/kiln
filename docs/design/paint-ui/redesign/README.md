# Paint workspace redesign, part 7 (Fractal, 2026-12-14: "looks like a noob made it")

Mockups: design canvas "Kiln Paint workspace redesign" (https://claude.ai/artifact/JrJRH3iVnBnsnpeBL76A9a), PNGs here: Main (1920), Laptop (1366), Narrow (1024), System (the panel frame, sizes, palette). make_boards.py writes them; make_art.py draws the sample game background.

## Why today's Paint reads as amateur
- Loud chrome: every button is brick (#6a3425) and every dock has a copper outline (#a8714f), so the UI is as colourful as the art. Pro apps keep chrome near neutral.
- Every panel builds its own header, rows and sizes (part 5 counts 90 literal sizes in Paint), so no two panels match.
- Large type and rows (13 to 16 px text, 46 px brush rows) on 330 px docks for 200 px of content.
- Fixed layout: docks do not reflow when the window shrinks.

## The direction (Kiln's own, not a copy)
1. Quiet chrome, same warm coal: charcoal surfaces with a hint of warmth, dark 1 px gaps between docks instead of copper outlines. Ember only for what is current (active tool, tab underline) and the one Export button. Selected rows use a neutral warm fill with a light edge.
2. One panel frame for every panel: 28 px header with icon tabs, panel menu and fold; optional 22 px control rows; 30 to 34 px body rows; 30 px footer (create actions left in their colour, Delete red at the right). Panels are data (PanelSpec), the dock host draws the frame.
3. Context tool bar: brush, size, opacity, flow, smoothing, blend and pen toggles for the current tool; full settings in Brush settings.
4. Tool column grouped by family with flyouts, icons in their group colour (Kiln rule), current tool in ember.
5. Responsive: 1600 px and up two docks; 1200 to 1600 one right dock with tabs plus an icon strip; under 1200 icon strip only, panels open as floating cards that can be pinned; Tab hides all panels.
6. Kiln's own context, game art: a Game preview panel shows the picture at game size (1x, tiled) and where it is used in the project ("Used in forest_level.tscn"), the status bar shows the project folder, the palette is the project palette, a Pixel brush group.
7. Compact sizes as tokens: header 28, row 30, control 22, icon 16, tool button 32, pen hit 28; 12 px body text in Paint, 11 for units and keys.

## Needs Fractal's approval (guide changes)
- New chrome colours replace SURFACE_RAISED, BORDER and the surfaces (design.md palette approved 2026-12-09; QA-0018 raised contrast).
- 12 px body text in Paint (design.md says 13).
- Dark gaps instead of BORDER outlines between docks.
- Size tokens beside SPACE_*.

## Design review (design-reviewer, on the mockup)
Fixed: fewer ember spots, slider fill, grouped tool column everywhere, Colour icon, Export tooltip, Game preview link row. Open: fold Brush settings into a tab or popover on the wide layout (fewer docks), contrast check of muted text on the new surfaces, a scroll hint on cut lists.
