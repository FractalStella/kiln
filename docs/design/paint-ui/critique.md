# Paint UI critique (card 220), from Fractal's screenshot of v0.32.0-beta.11

## Overall
The canvas is the least important thing on screen. Side docks plus the floating Navigator take about 55% of the width, three bars take about 17% of the height, and what is left is 5 docks that all repeat the same chrome. The tool column, icon-plus-colour language and warm palette work; the structure does not.

## Measured on the screenshot (2000 px wide view)
- Canvas area: about 400 of 2000 px wide (20%). Navigator card sits over it: 350 px wide, 440 px tall, with a 280 px thumbnail of the same picture that is already drawn 400 px away.
- Right: Brush properties (330 px) + Colour (330 px). Left: Brushes + Layers (330 px) + tools (48 px). Each dock is 330 px for content that needs 200 px.
- Each dock header is TWO rows: a row of 5 controls (up, down, side, move, menu) then the title. 6 "hamburger" menus on screen (4 docks, top bar, bottom bar x2).
- Type: at least 6 looks. Group labels 11, brush names 13, "Calligraphy" 16, "Draws like" and "Mirror X" 13 but a different grey, slider labels inside bars, values right aligned in a third weight, hex field 13 mono.
- Brush rows: 46 px tall for a 24 px stroke, the name pushed to x=196 leaving dead space. 5 brushes visible.
- Layers: three rows of controls before the first layer; layer name centred in its row, not left aligned like the rest.
- Brush dock: 4 bar sliders, then bare text rows (Mirror X, Mirror Y, Wrap, Pen force, Layer colour) in no group; half the dock is empty while Brushes is cramped.
- Colour: the wheel is 280 px, then swatches, hex, shape, then H/S/V bars that repeat what the wheel does.

## Findings and fixes (structure, not size)
1. 🔴 Too many docks, each with its own chrome. Fix: ONE right column of stacked sections (Photoshop and Clip Studio style): Navigator, Colour, Brush, Brushes, Layers. Each section has one 24 px header: chevron to fold, title, one ⋯ menu. Moving a dock is done by dragging its title; the 5 move buttons go away.
2. 🔴 Navigator floats over the work. Fix: it is a folded-by-default section at the top of the column (thumbnail 160 px) and the zoom % lives only in the bottom bar.
3. 🔴 Brushes and Brush properties are two docks about one thing. Fix: one Brush section: current brush stroke preview + name on one row (click opens the list as a 2-column grid of 22 px rows, below it), then size, opacity-like bars, then ONE row of icon toggles for Mirror X, Mirror Y, Wrap, Pen force, Layer colour with tooltips.
4. 🟡 Colour: wheel 170 px, swatch pair + hex on the same row, H/S/V and R/G/B bars fold behind a "Sliders" chevron (folded by default).
5. 🟡 Layers: row 1 = blend mode + opacity as one number; row 2 = icon toggles (lock, alpha lock, mask, clip, colour); layer rows 30 px, name left aligned, eye on the left.
6. 🟡 Top bar has 11 controls and 5 menus. Fix: canvas picker + New | Edit ▾ Import ▾ View ▾ | Adjust, Export. View holds Grid, Tile 3x3, Fit, Flip, Rotate, Navigator, Docks. Mode button "Edit" shows only when it matters.
7. 🟡 Bottom bar: palette swatches + one ⋯ menu (presets, import) + zoom field. One menu, not two plus a Presets dropdown.
8. 🟢 One type scale for Paint: 13 for everything (labels, rows, values, section titles in semibold), 11 only for units and hints. No 16 text inside docks. Labels sit left, values right, tabular numbers.
9. 🟢 Slider bars: label inside the bar left, value right, the fill is a quiet tint so text keeps 4.5:1.

## Accessibility
- Muted group labels (11 px, TEXT_MUTED on dark brown) are about 3.9:1: raise to 13 px TEXT_SECONDARY.
- Icon-only controls are 24 px, ok with a pen; mouse hit area could be 28 for the tool column (already 30).

## What works
- Tool column: clear icons, one selected state with the ember accent.
- Brush rows show a real stroke preview; active row has an accent bar.
- The one border and flat panels; colour roles per group.

## Result
Canvas goes from about 20% to about 60% of the width at 1600 px: tools 44 + one right column 232 = 276 px, the rest is canvas.
