# Paint workspace redesign, part 7 (Fractal, 2026-12-14: "looks like a noob made it")

Mockups: design canvas "Kiln Paint workspace redesign" (https://claude.ai/artifact/JrJRH3iVnBnsnpeBL76A9a), PNGs here: Main (1920, Fractal's favourite), Laptop (1366), Narrow (1024), System (the panel frame, sizes, palette), Behaviour (hover, states, feedback). make_boards.py writes them; make_art.py draws the sample game background.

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

## Behaviour (board Behaviour, from part 6, for every module)
- Five states per control (rest, hover, pressed, key focus, off); hover is a lighter fill, never a new colour, size or weight. Off controls say why in their tooltip.
- Tooltip after 500 ms, below the control, name plus key caps.
- Nothing moves under the pointer: fixed widths, tabular figures, hover actions use space the row already has, panels never resize themselves, list gaps open only on drop.
- Popovers anchor to their button, never move, close on Esc or a click outside, pin to dock.
- One toast per action with Undo; confirm only what cannot be undone, naming the thing, safe choice first.
- Adjustments preview live beside the canvas; Apply names its target; Cancel restores every pixel.
- Empty and error states say what happened and give the fixing button.
- Motion: hover 80 ms, popover 120 ms; nothing animates while drawing.

## Tools (board Tools; Fractal: "some tools have no specific icon when using them")
Today input.rs gives Fill a cell cursor, Text a text cursor, Move a move cursor and every other tool a plain crosshair, because egui has no bucket or picker shape. Plan: Kiln draws its own cursors (hide the system cursor over the canvas, draw after the canvas): a small cross on the exact pixel, the tool glyph offset below right, white with a dark halo; brush-like tools keep the tip outline (tip_cursor.rs) with the glyph only when the tip is under 4 px; modifier badges (+ add, − take away) and handle cursors (resize, rotate).
Tool bar per tool, always in the same order: tool badge, main values, switches, then Cancel and Apply when something is pending. Behaviour: spring-loaded keys (hold to borrow a tool, release to return), each tool keeps its own settings, live outlines with handles before committing, Esc backs out one step, group flyouts with keys, the tool name shows briefly on a key switch.

## Ember UI/UX cards folded in (15, read-only, none marked; boards InUse and More)
| Card | Where it lives in the redesign |
|------|------|
| 0177 size and opacity by dragging on the canvas | Alt + right drag, ring plus readout (More) |
| 0181 floating selection bar | pill bar under the selection: Fill, Transform, Deselect, Invert, Grow, Shrink (InUse) |
| 0182 layer right-click menu, multi-select | full menu, Ctrl/Shift click picks, "2 layers picked" strip, Alt click eye solos (InUse) |
| 0185 group and colour the tool column | grouped column with flyouts, group colours (Main, Tools) |
| 0186 guides, rulers, grid with snapping | rulers and guides from src/ui/canvas2d (InUse) |
| 0189 History panel | History tab beside Layers, steps with icons, greyed redo (More) |
| 0191 brush library browser | window with categories, search, big tiles, favourites, drag to reorder (More) |
| 0195 live adjustments | Levels, Curves, HSL, Colour balance, Gradient map, Threshold, each a window with live preview, or as an adjustment layer (More) |
| 0202 saved workspaces | Workspace switcher in the module bar: Painting, Pixel art, Compact, Save as, Reset (InUse, More) |
| 0212 transform rotation handles | round rotate handles outside the corners, rotate cursor (InUse, Tools) |
| 0214 brushes list does not grow with its panel | panel bodies fill their frame (System: one frame) |
| 0215 remove dock arrows | headers have only tabs, menu and fold; move by dragging the tab (System) |
| 0216 colour wheel see-through | wheel drawn on the opaque panel surface (Main) |
| 0218 Adjust panel cluttered | Image › Adjustments menu, one window per adjustment (More) |
| 0219 key scheme buttons do nothing | Keys segmented control with a result line and Undo; shortcuts under Help (More) |

## Margins
One inset: 8 px from every panel edge to its content (header tabs, rows, toolbars, footer icons). Gaps 4 between controls in a row, 8 between rows of controls, 12 between a picture and its controls. Docks are split by 1 to 3 px dark gaps, never outlines.

## Approved by Fractal 2026-12-14: Paint first, then all of Kiln
Guide changes to make in docs/design.md when building:
- New chrome colours replace SURFACE_RAISED, BORDER and the surfaces (design.md palette approved 2026-12-09; QA-0018 raised contrast).
- 12 px body text in Paint (design.md says 13).
- Dark gaps instead of BORDER outlines between docks.
- Size tokens beside SPACE_*.

## Design review (design-reviewer, on the mockup)
Fixed: fewer ember spots, slider fill, grouped tool column everywhere, Colour icon, Export tooltip, Game preview link row. Open: fold Brush settings into a tab or popover on the wide layout (fewer docks), contrast check of muted text on the new surfaces, a scroll hint on cut lists.
