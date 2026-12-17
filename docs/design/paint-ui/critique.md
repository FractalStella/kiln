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
- (Corrected in part 2: muted labels measure 7.6:1, they pass; the real contrast problems are listed there.)
- Icon-only controls are 24 px, ok with a pen; mouse hit area could be 28 for the tool column (already 30).

## What works
- Tool column: clear icons, one selected state with the ember accent.
- Brush rows show a real stroke preview; active row has an accent bar.
- The one border and flat panels; colour roles per group.

## Result
Canvas goes from about 20% to about 60% of the width at 1600 px: tools 44 + one right column 232 = 276 px, the rest is canvas.


# Part 2: element by element (design-critique + design-system audit + accessibility-review, measured)

Numbers come from the palette (src/ui/theme/colours.rs) and from pixels of the real screenshot. View px are those of the 2000 px wide view.

## A. Layout and grid
| # | Where | Finding | Fix |
|---|-------|---------|-----|
| A1 | Whole window | Canvas 472 of 2000 px wide (24%) and about 470 of 1182 px high; chrome is 76% of the width. | One right column (300), canvas about 70%. |
| A2 | Docks | Four docks at 322-330 px for content that needs 220. Two columns left and right plus a floating card: three places to look. | One column; the left side holds only the tools. |
| A3 | Left column | Brushes (about 450 px) and Layers (about 600 px) share one column but the brush list scrolls at 5 rows while Brush dock on the right is half empty. Space is not shared between docks. | Sections in one scroll column; each folds; heights follow content. |
| A4 | Navigator | Floating card 350 x 440 over the canvas, overlaps the canvas margin, covers its own subject; its 280 px thumbnail repeats the canvas 400 px away. | Section, folded by default, 96 px thumbnail. |
| A5 | Top of window | Two bars (app 42 + module 52) and a bottom bar 44: 138 px of 1182 (12%) before any dock. The module bar has 17 controls and 5 menus in one row, three of them icon-only with no label. | Module bar: canvas picker, New, Edit, Import, View, Adjust, Export. |
| A6 | Alignment | Brush names start at x=196 (after a 120 px preview) but group labels start at x=60 and the Name field at x=62: three left edges in one dock. Layer names are centred in the row. Slider labels sit inside the bar, "Draws like", "Mirror X" sit outside bars, so labels have two alignments. | One left edge per section (12 px inset); every label left, every value right. |
| A7 | Spacing grid | Row heights found in Paint code: 20, 22, 24, 26, 28, 30, 32, 36, 40, 44, 48 (11 values). Literal numbers instead of the SPACE_* scale: 43 literal sizes and 14 literal `add_space`. Gaps between groups vary 4 to 12. | Rows 32 (36 for rows with a thumbnail), gaps 4 / 8 / 16 only (SPACE_S, M, L). |

## B. Typography
| # | Where | Finding | Fix |
|---|-------|---------|-----|
| B1 | Docks | Sizes seen: 11 (group labels Ink, Pencil), 13 (rows, labels), 16 (Calligraphy), semibold 13 (dock titles), plus the number font in sliders. 15 places in Paint set a size or `.small()` by hand instead of theme::text. | Body 13 for all, semibold 13 for section titles, 11 only for units; delete the 16. |
| B2 | Weights | Titles (Brushes, Layers, Colour) are semibold, the section title in Brush dock is a different grey, the Navigator title is white. Three treatments of the same role. | One section title style: semibold, TEXT_SECONDARY. |
| B3 | Numbers | Values (192.6 px, 22 %, 40°, 100 %) are left to right-align but decimals differ (192.6 vs 22) and units are inside the number. | Tabular figures, right aligned, unit muted. |
| B4 | Labels | Truncated placeholder "Name this b..." and "Save brush" button wider than the field. | Field plus a save icon; hint "Name" only. |

## C. Icons
| # | Where | Finding | Fix |
|---|-------|---------|-----|
| C1 | Icon sizes | Icons are drawn at 14, 16, 18, 20 and 24 px boxes in the same screen; stroke weights differ (tool column thin, dock header bold). | One size: 20 px glyph in a 28 px hit box, one stroke (1.6). |
| C2 | Dock header | 5 icon-only controls (up, down, side, move, menu) in a row above each title: affordance unclear (chevrons look like fold arrows), the disabled ones are 1.6:1 to 2.7:1 and look like rendering errors. | One chevron (fold) and one ⋯ menu. |
| C3 | Layer controls | Anchor, mask, lock, pencil icons with no labels, in two rows; meaning is guessable only by hover. | One row, grouped with the blend mode; selected state tinted. |
| C4 | Colour by group | The Hard UI rule (icons and colour) works in the tool column and the bars (GROUP_2 amber for brush bars) but the Draws like badges use three unrelated colours and the Mirror X / Mirror Y icons share a grey with Wrap: related things do not share a colour. | Toggles of one family share one GROUP colour; badges get one outline colour. |
| C5 | Hamburgers | Six identical ≡ buttons with different contents (dock, top bar, palette, zoom). | Name the menu where it holds more than 3 items (View, Palette). |

## D. Controls and affordance
| # | Where | Finding | Fix |
|---|-------|---------|-----|
| D1 | Control kinds | Paint uses 8 button helpers (btn 32 calls, icon_btn 17, icon_text_button 16, tool_button 5, btn_any 4, btn_icon_wide 3, quiet_button 2, primary_button 2), 3 menu kinds (icon_menu, more_menu, menu_button) and 3 egui ComboBoxes. Buttons seen on screen: filled, outlined, text-only, icon-only, toggle chip, all at different heights (24, 30, 34). | Three kinds: primary (Export), normal 28-32 high, icon 28 square; menus only one kind. |
| D2 | Sliders | Bar sliders show a value fill, so the whole bar looks "pressed"; the fill colour (#47301d) is close to the track (#140c0b) and low in affordance; Size and Hard use different fill ratios with no scale. Double-click to type is hidden. | Fill 28% tint, handle line at the value, tooltip "double-click to type". |
| D3 | Brush list | Row height 46 px for a 24 px preview, preview sits left, name far right; selected row only has a light fill. | 28 px rows, name first, preview as a thin stroke at the right, accent bar (kept). |
| D4 | Layers | The opacity slider has a thumb knob, unlike all other bar sliders: a second slider design. | Same bar slider as everywhere. |
| D5 | Duplicates | Brush colour swatch pair is in the tool column AND the Colour dock; the zoom is in the Navigator AND the bottom bar; Fit is in the top bar, the Navigator and the zoom menu. design.md: "One way to do each action". | Keep one of each: swatches in the Colour section, zoom in the bottom bar, Fit in View. |
| D6 | Hit targets | Dock chevrons and layer icons 22 px, toggle chips 22 px: under 28 for a mouse and well under 44 for a pen (the user paints with a pen). | 28 px minimum; the tool column stays 30. |
| D7 | Empty states | The dock keeps empty space (right column under Brush: 40% empty) while the left list scrolls. | Single column fills to the bottom, Layers takes what is left. |

## E. Accessibility (WCAG 2.1 AA)
Measured contrast (text on surface, ratio):
| Element | Ratio | Required | Pass |
|---------|-------|----------|------|
| TEXT on SURFACE | 17.5 | 4.5 | yes |
| TEXT_SECONDARY on SURFACE | 12.6 | 4.5 | yes |
| TEXT_MUTED on SURFACE | 7.9 | 4.5 | yes |
| ACCENT text on SURFACE | 7.3 | 4.5 | yes |
| ACCENT text on RAISED hover fill | 3.8 | 4.5 | no |
| TEXT_MUTED on RAISED | 4.1 | 4.5 | no |
| Slider label on bar fill | 7.7 | 4.5 | yes |
| Disabled dock chevron up/down (measured) | 2.7 and 1.6 | 3 (non-text) | no |
| "Ps" draws-like badge (measured) | 1.6 | 3 (non-text) | no |
| Disabled Save brush text | 4.6 | exempt (disabled) | n/a |
| BORDER on SURFACE (component outline) | 4.6 | 3 | yes |
| Brush colour swatches on dock | edge drawn at alpha 140 | 3 | yes |
Other findings: the ACCENT-on-RAISED hover state fails text contrast (E1); the Draws like badges are icon-only with a 1.6:1 dim state for the unselected app logos (E2); focus: egui focus ring exists but dock handles are not reachable by keyboard (E3); icon-only dock chevrons rely on hover tooltips (E4); target size 22 px (E5, see D6); colour is the only difference between brush toggles Mirror X on/off for some chips (E6, add a filled state).

## F. Priority order
1. One right column of foldable sections, floating Navigator removed (A1-A4, C2, D5).
2. One type scale, one row height, SPACE_* only (A7, B1, B2).
3. Brush section merges Brushes + Brush props (A3, D3).
4. Menus: top bar 5 -> 3, bottom bar 2 -> 1 (A5, C5).
5. Control kinds 8 -> 3 (D1).
6. Contrast and hit-target fixes (E1, E2, D6).

# Part 3: the windows and panels (Fractal, 00:48: "think of the panels like New canvas, Adjust, settings too")

## What Paint opens besides the docks
| Surface | Code | Size and kind today | Problems |
|---------|------|---------------------|----------|
| Adjust | side_panels.rs | floating card 272 px, 5 fold bands (Colour, Filters, Colours, Flip and turn, Tiling), 24 buttons and 14 fields in one scroll | cards 169 and 218: scattered buttons, cramped, one panel for 5 jobs; wide icon buttons in pairs and triples with different widths; "Radius", "Amount", "% noise", "colours", "levels" fields bare in the flow; Apply only exists for Colour, the rest act at once so nothing can be previewed |
| New canvas | new_texture.rs | modal, fixed (not resizable), two columns LEFT_W and RIGHT_W | cards 42, 43, 50: preset list, sizes, swap, DPI all at once; no live preview of the paper |
| Rename, Resize, Delete | dialogs.rs | each its own fixed centred window, not resizable | three looks for three confirmations; Resize has anchor grid and mode with no preview |
| Brush settings | brush_popup.rs | window 380 px, 8 category tabs, label 118 px, uses `theme::slider` (not BarSlider) | a second slider design next to the docks' bar sliders; not resizable (card 157 asks for responsive windows) |
| Keyboard shortcuts | ui/shortcuts_window.rs | resizable window, list with key caps | card 219: Kiln keys and Photoshop keys are menu items that give no feedback and live in the burger menu |
| Import | start_import | window with its own options | its own layout again |
| Gradient | gradient.rs | strip inside the tool panel | its own layout again |
| Colour popover | chrome.rs colour_popover | 230 px popup with the whole Colour dock inside | the same picker twice (dock and popover); the popover repeats the sliders at another width |
| Menus | chrome.rs | More (burger), Edit, Import, Docks, Palette, Zoom presets | card 219 wants the burger deleted |
So there are 8 different window frames and 2 slider designs. None of them are one component.

## Cards that already complain about this (all Paint cards read, 215 total in Ember, 121 are Paint)
Open: 214 brushes list does not grow with its dock; 215 dock arrows must go (drag exists); 218 Adjust is cluttered, wants File/Edit-style menus and one panel per setting; 219 Kiln and Photoshop keys give no feedback, shortcuts need a better place, burger menu to delete; 185 group and colour the tool column; 202 saved workspaces; 189 History panel; 181 floating selection bar; 182 full layer right-click menu. Done but visible again: 154 and 141 (clipped content), 157 (popups not responsive), 160 (header bars float), 168 (off-centre dock content), 169 (Adjust look), 43 (preset labels wrap), 120 (canvases list cramped), 155 (tooltip pushes More menu off screen).
Pattern: the same four faults come back under new cards (clipping, not resizing, scattered controls, floating chrome) because every panel is hand-built. That is the strongest argument for one Section component and one Window frame.

## Plan for windows and panels
1. One window frame (`theme::panel_window`): 13 semibold title, close icon, 16 padding, resizable, content width follows the window, buttons right: one primary (filled), Cancel (quiet). New canvas, Rename, Resize, Delete, Import, Brush settings, Shortcuts all use it. Delete is the same frame with the danger button.
2. One slider: BarSlider everywhere (brush popup and layer opacity change), label left, value right, double-click to type.
3. Adjust becomes a menu (card 218): top bar `Adjust ▾` with groups Colour (Hue and saturation, Brightness and contrast), Filters (Blur, Sharpen, Noise, Invert), Palette (Reduce colours, Dither, Posterize, Snap to palette), Transform (Flip horizontal, Flip vertical, Rotate 90), Tiling (Offset, Make seamless). Instant ones apply at once (one undo step); the ones with settings open their own small panel in the frame above with live preview on the canvas, Apply and Cancel. The floating card and its 5 bands are deleted.
4. The burger menu (219) becomes `Canvas ▾` (Rename, Resize, Duplicate, Delete, Open in Generate, Animate) and Settings gets Paint's keys: the shortcuts window has a "Key set" dropdown (Kiln, Photoshop) that shows the active set and says "Photoshop keys on" on change.
5. The Colour popover on the tool column swatch is removed: the swatch scrolls the Colour section into view and opens it.
6. New canvas: presets as a chip grid on top (with the paper size under each), sizes and DPI below, a small live paper preview, swap button with orientation icon (card 50); Create is the one filled button.
7. Every new panel from the open cards (History 189, Navigator, Workspaces 202, Selection bar 181) is a Section in the right column, so none gets its own chrome.

# Part 4: make it modern, visual and quiet (Fractal, 00:54: "rn it's words and sliders and that's it")
References read (2026-12-14): [Procreate interface](https://help.procreate.com/procreate/handbook/interface-gestures/interface), [Clip Studio Paint palettes](https://help.clip-studio.com/en-us/manual_en/060_pc/Interface.htm), [Photoshop workspace](https://helpx.adobe.com/photoshop/using/workspace-web.html), [Procreate critique](https://ixd.prattsi.org/2024/09/design-critique-procreate-app/).

## What the three do that Paint does not
| App | Habit worth copying | Paint today |
|-----|--------------------|-------------|
| Procreate | Size and opacity are two vertical rails at the canvas edge, always there, drag to set, a dot shows the size live. Colour is a swatch top right that opens a disc popover. Layers and brushes open as popovers; the interface hides with one gesture. Almost no words. | Size and opacity are rows of text and numbers inside a dock; colour, brushes, layers, navigator are all permanent docks. |
| Clip Studio | A Tool Slider palette for size and opacity, Tool Group palette as big brush tiles with a preview stroke, Color Wheel next to a Color Set of swatches, a customizable Command bar of icons, palettes hidden from the Window menu. | Brushes are 24 px strokes in a text list; Color Set is a bar at the bottom; no command bar. |
| Photoshop | Options bar and the Contextual task bar: the current tool's two or three key settings sit on the canvas edge; the Properties panel shows only what applies to the selection. | One Brush dock shows every setting for every tool. |

## The direction: quiet chrome, visual controls
1. Contextual tool bar (top of the canvas, 44 px): the current tool as a big brush tile, then Size, Opacity, Flow as compact pills with a live value, a ⋯ for the full settings panel. Replaces the docked Brush properties list.
2. Size and opacity rails on the left edge of the canvas (Procreate): drag a vertical pill; a round dot shows the real size; works with the pen. Optional, off in a narrow window.
3. Brushes as tiles: a popover grid of 3 columns, each tile a big preview stroke (96 x 44) with the name under it, groups as chips on top, a search field; click picks and closes.
4. Colour: a round swatch (brush over second colour) in the top bar; click opens the disc popover with the wheel, a swatch grid (palette) and recent colours. The Colour dock goes; the bottom palette bar stays as the Color Set.
5. Layers: the only permanent dock on the right: big thumbnails, eye on the left, lock and clip as small icons on hover, blend and opacity in a single row, a + button floating at the bottom. Folded sections for Navigator, History.
6. Surfaces, not outlines: panels are slightly lighter surfaces with a 10 px radius and a soft shadow when floating; separators are spacing; the 1 px ember border stays only on the focused panel. One radius scale (4 controls, 10 panels), one icon size (20), controls 32 high, spacing 4 / 8 / 16.
7. Colour use: the ember accent marks only "current" and the one primary action; tool-group colours are kept for icons (rule from design.md), but sliders and tiles stay neutral so the artwork is the only saturated thing on screen.
8. Motion (quiet): popovers fade and slide 120 ms, rails grow on hover, nothing blocks drawing.
9. Hide interface: Tab hides everything but the canvas and the tool bar; Tab again restores it (Procreate, Photoshop).

## Mockup
Board "Modern" in the mockup artifact shows this: left tools and size/opacity rails, top contextual bar, colour disc popover and brush tile popover open, Layers as the only dock.

# Part 5: code architecture of the UI (Fractal, 00:55: "proper architecture, manual building and hardcoded numbers are bad")

## What the code looks like today (counted in src/, 2026-12-14)
| Measure | Number | Meaning |
|---------|--------|---------|
| Theme module | 4000 lines, 140 pub fns, SPACE_*, text::*, ROW_H, dock(), section(), BarSlider exist | The tokens and some components exist. They are not used enough. |
| Literal sizes (vec2, add_space, set_width, min_size with a number) | 2270 in the app, 90 in Paint | The scale is bypassed 10 times for each use of it. |
| `SPACE_*` used in Paint | 9 | vs 90 literals. |
| Alpha numbers (`theme::a(ROLE, 140)`) in Paint | 9 | opacity values are invented per call; no ALPHA_HOVER or ALPHA_ACTIVE. |
| Windows (`egui::Window::new`) | 97 in the app, 4 in Paint plus the shared shortcuts window | no shared frame, each sets its own size, anchor and resizable flag. |
| Buttons | btn 861, btn_any 335, quiet_button 142, primary_button 122, icon_btn 96, sbtn 84, tool_button 75, icon_text_button 39, btn_icon_wide 4, ui.button 3, egui Button::new 377 | 11 entry points for one widget. |
| Sliders and number fields | drag_value 272, theme::slider 158, BarSlider 223 | 3 designs. |
| Toggles | forge_ui::toggle 271, checkbox 174, selectable_label 322, segmented 87, icon_toggle 11, chip_toggle 5 | 6 designs. |
| `Paint` struct | 109 fields, paint.rs 2036 lines, `&mut self` for every panel | every panel can touch everything; a panel cannot be reused or tested alone. |
| Dock layout | about 190 inline lines inside Paint::ui (rects, drag and drop, persisted order, handle, menu) | Model, Code and Forge hand-build the same thing again. CLAUDE.md says one engine per kind of work; docks have none. |
| What tests enforce | colours must be roles (`every_colour_is_a_role`), text sizes name a role (`type_scale`), minimum gap and row height, no cropped text | nothing stops a literal height, a new window frame, a 12th button helper or a new slider. |
Result: design.md says "One way to do each action" and the type scale, but the code can break both silently. That is why QA cards 154, 141, 157, 160, 168 and 169 each fixed one panel and the next panel had the same fault.

## Proposed structure (no new dependency: everything inside egui and src/ui)
1. **Tokens** (`ui/theme/tokens.rs`, one file, all `const`): CONTROL_H 28, ROW_H 32, ROW_H_THUMB 40, ICON 20 and ICON_S 16, HIT 28, RADIUS_S 4 and RADIUS_L 10, WINDOW_S 420, WINDOW_M 560, WINDOW_L 760, DOCK_W 300 and DOCK_MIN 240, ALPHA_HOVER, ALPHA_ACTIVE, ALPHA_EDGE, MOTION_MS 120, SHADOW_FLOAT. SPACE_* and text::* stay. Every literal in Paint's layout becomes a token.
2. **Kit** (`ui/kit/`, one file per component, each with a doc line and a test):
   - `Button { kind: Primary | Normal | Quiet | Danger, icon, label, keys }` and `IconButton`: replace the 11 helpers (the old names stay as thin wrappers for one release, then are deleted).
   - `Field` (label left, control right, aligned on one grid), `Slider` (the BarSlider, with unit and typed entry), `Toggle`, `Chip`, `Segmented`.
   - `Section` (fold header, title, optional menu, body closure) and `Panel`.
   - `DockHost` (sides, order, drag to move, resize, persistence, hide) used by Paint first, then Model, Code, Forge.
   - `Window` frame: `kit::window("Resize canvas", WINDOW_S).show(ctx, body, Footer { primary, secondary })`; every dialog uses it, Esc and Enter handled once.
   - `Popover`, `TileGrid` (brush tiles), `Rail` (vertical size and opacity), `ContextBar`.
3. **Panels as data, not code.** A panel is a small struct: `PanelSpec { id, title, icon, default_side, min, default, body: fn(&mut Ctx, &mut Ui) }`. Paint's `ui()` only builds the registry and hands it to `DockHost`. The View menu, the F1 list and saved workspaces (card 202) are generated from the same registry, so adding History (card 189) is one entry.
4. **State split.** `Paint`'s 109 fields become a few owned structs (`BrushState`, `ColourState`, `LayerPanelState`, `ViewState`, `SelectionState`); a panel gets only the one it needs, so it can be tested alone. New panels live in files under 300 lines.
5. **Guard rails in tests** (the same ratchet idea as `every_colour_is_a_role`): (a) a lint test that counts numeric literals in layout calls outside `ui/theme` and `ui/kit` and fails when a module's count goes up (baseline file, checked in, only goes down); (b) a test that bans new `egui::Window::new` outside the kit; (c) a contrast test for every text-on-surface role pair (the table in part 2); (d) a kittest per kit component at min and max width, run through the existing `text_cropped` check; (e) a test that every registered panel renders at DOCK_MIN without cropped text.
6. **Docs.** docs/design.md gets the tokens and the kit as the single list; docs/coding.md gets "no numbers in layout, no new button or window helper; extend the kit". A CLAUDE.md line is suggested only after you approve it.

## Order of work (one PR each, each compiles and keeps the screen working)
1. Tokens plus the lint ratchet baseline. No visual change.
2. Button, Slider, Toggle unified inside Paint only (Paint's 90 literals go to tokens).
3. Window frame; Paint's dialogs, Brush settings, Shortcuts move onto it.
4. Section and DockHost; Paint docks onto them (the Modern layout lands here).
5. PanelSpec registry and generated View menu.
6. Paint state split.
7. Other modules adopt the kit one at a time, only when you ask (CLAUDE.md: ask before moving or simplifying an existing feature).
The first three steps are small and safe and fix most of the clutter and size complaints; the Modern layout needs step 4.

# Part 6: trust and UX (Fractal, 00:56: "it scares me that the UX would be clunky; make it look more trustworthy")

## Where the Modern direction could turn clunky, and the answer
| Risk | Answer in the design |
|------|----------------------|
| Things hidden in popovers are hard to find | Every popover has a View menu entry and a key; Tab hides the interface and an edge tab brings it back; a pin turns a popover into a dock. Layers (the thing you use all the time) stays docked. |
| Rails at the canvas edge get in the way of the drawing | They are optional (View), sit outside the paper, hide when the pen is on the canvas and come back on hover; the contextual bar has the same two values as pills. |
| Popovers cover the picture | They anchor to their button, never move, close on Esc or a click outside, and can be pinned to a dock. |
| Floating bar and rails look unstable | The contextual bar is centred and fixed at the top of the canvas, never follows the pointer; it does not change height. |
| Too many ways to do one thing | One place per action; the same value on a rail, a pill and in the panel is one control shown three ways (design.md: one way to do each action holds). |
| Pen users miss small targets | 28 px minimum, 36 on a pen; icons draw 20 px inside a larger hit area. |
| Windows and panels feel different | One window frame and one panel header (part 5), same radius, shadow and footer buttons. |

## What makes an interface read as trustworthy (applied)
1. State is always visible: tool, brush, size, opacity, colour, zoom, saved or not, undo and redo (top bar: "● Saved", undo, redo).
2. Every action is reversible and acknowledged: a toast says what happened with Undo; destructive actions name what they delete; export shows progress with Cancel.
3. Predictable controls: one Button (Primary, Normal, Quiet, Danger), identical states (default, hover, pressed, keyboard focus, disabled with a reason, working); one Slider with drag, fine step, typed value and reset.
4. Nothing moves under the pointer; panels never resize themselves; no layout jumps when a value changes length (tabular figures).
5. Live preview then Apply or Cancel, and Cancel restores the picture exactly.
6. Visible keys: every tooltip shows the action's key as a key cap.
7. Honest empty and error states (design.md): an error says what failed, where, and what to do next.
8. Calm look: fewer outlines, more even surfaces, one accent, 10 px radius, soft shadows only on floating things, 120 ms motion.
Board "Trust" in the mockup shows the states, the feedback patterns, the tooltip and these rules; the Windows board uses the same frame (rounded, no outline, footer buttons right).

## Panels and windows (not forgotten)
Windows, Adjust, New canvas, Resize, Delete, Brush settings and Shortcuts follow part 3 with the same look as Modern: one frame, soft shadow, Primary at the right of the footer, Cancel next to it, Esc closes, Enter confirms, the window never covers its own preview (it opens beside the canvas). Adjust panels preview live on the canvas.

## Test it before trusting it
Build in the order of part 5 and check each step on these flows with the real engine and a pen: draw and change brush size, pick a colour, add and reorder layers, open and close each popover, apply and undo an adjustment, resize a window, hide and restore the UI. Any flow that needs more than two clicks more than today is a regression.

# Part 7: why Clip Studio Paint looks professional with so many buttons (Fractal's CSP screenshot, 2026-12-14)
Read from the screenshot (Illustration24, CSP Pro, dark theme).

## What makes it work (and what Paint should copy)
1. **A strict grid of panels, each with the same tiny header.** Every palette starts with a 26 px strip: grip, icon, title in small muted text, collapse. Titles are quiet; content is the focus. Paint's docks have two header rows of loud controls.
2. **Density is rhythmic, not random.** Every row is the same height (about 34 px), separated by a 1 px hairline, labels left, values right, the same inset on every row. 40 controls read as a table, not a pile. Spacing is small and uniform, so nothing "floats".
3. **Almost no colour.** The whole chrome is 3 greys (canvas, panel, header). Colour appears only where it is the content: the swatches, wheel, thumbnails and the one selected row (a muted blue-grey fill). Saturated colour never decorates controls. Kiln's rule of coloured groups would fight this: keep colour on icons only when selected.
4. **One selected state, used everywhere.** Selected tool, brush, layer, sub tool: all the same flat tint plus a lighter text. No outlines, no glows.
5. **Icons are small (16 to 20 px), monochrome, one stroke weight, tightly grouped with 1 px separators** (command bar groups: file, undo, tools, view). Groups are separated by a line, not by gaps or boxes.
6. **Content areas look like content.** Brush list rows show a real stroke preview, thumbnails are actual images, the colour set is a dense swatch grid, brush sizes are a grid of real dots with the number under. Visual things are shown, not described.
7. **Sliders are thin and quiet**: a 3 px track under the label and value (a number with a stepper), not a filled bar. The value is the star; the track is a hint. Typing and nudging are both available.
8. **Hierarchy by position, not by size**: left = colour set, properties, sub tools; right = tools, colour, layers; top = command bar. Always the same place, so muscle memory works. Panels can be swapped and hidden from Window.
9. **Real-estate is balanced**: the canvas is the largest flat area; panels are narrow (about 160 to 330 px) and stack to the full height with no gaps. There is no floating chrome at all.
10. **Text is one size** (about 12 to 13), a single typeface, two greys (primary, muted). No headings inside panels.

## Why Paint feels worse with fewer controls
Paint mixes loud colours (amber slider fills, teal, purple, pink groups), 3 slider designs, several heights and floating things, so each element draws attention. CSP is dense but silent: everything has the same weight, so the eye goes to the canvas and to the selected item.

## Change to the plan
- Keep Modern's contextual bar and popovers for "quick" controls, but the right column becomes the CSP-style stack of tightly ruled panels (Colour, Tool property, Brushes, Layers) with the quiet 26 px header, 34 px hairline rows and thin sliders. Floating cards are only for the Navigator and Adjust previews.
- Grey chrome: surfaces use 3 steps (canvas, panel, header); accent only for the selected item and the primary button; group colours stay on tool-column icons when selected.
- Thin slider (3 px track, number with stepper) replaces BarSlider in docks; the fat bar stays only inside the contextual bar pills.
- Command bar (icons grouped by 1 px separators): New, Open, Save, Undo, Redo, then tool-view buttons, then menus.
- Brush sizes as a dot grid (as CSP's Brush Size palette) for the size popover.
Board "Pro" in the mockup shows this: same Kiln palette, CSP discipline.
