# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- Swatch edge (QA-0159): a 1 px outline in TEXT at alpha 140 on dark colours, BACKGROUND at alpha 110 on light ones. An exception to one border style, like the key caps: it marks the colour, not a box.
- The pixel grid shows from 2x zoom (QA-0161; it was 4x, so the Grid button looked dead at normal zoom) and inks dark on light pixels and light on dark ones.
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.
- Brushes panel: the "Tilt" group is named for the pen input, not a kind of brush (QA-0145), so the tilt samples are found in one place.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

Free transform (QA-0163, QA-0158, `tabs/paint/transform.rs`): Ctrl+T (action `transform`, also Edit > Transform) lifts the selection or, with none, the drawn part of the layer into a box with eight handles: drag a handle to resize (Alt from the middle, Shift keeps the shape on a corner), the inside to move, just outside to turn (Shift snaps 15°); Enter or a click away applies, Esc, undo or Cancel puts the layer back. The layer is redrawn from the lifted piece on every change inside one undo step (`PixBuf::begin` stays open while the box is up). Importing a picture as a layer (Import menu, Import window with Into current canvas) adds an empty layer and opens the box on the centred picture (`place_import`).

Canvas tabs (QA-0121, `tabs/paint/canvas_tabs.rs`): every canvas you open is a tab in a strip under the top bar (shown from two open canvases, or with Board on) (`Paint::open`, saved in state.json). Closing a tab only puts the canvas away; Delete canvas is in More. Next/Previous canvas are actions (Ctrl+PageDown / Ctrl+PageUp). The Canvases list (doc picker) still shows every canvas of the project.
Reference images (QA-0121, `references.rs`): pictures floating over the canvas area, one list per canvas, never part of the picture. Saved as `refs/<canvas>_<n>.img` (the imported file's bytes) with their place and width in state.json. Click one to pick a colour. Pictures over 4096 px a side are kept scaled down.
Board (QA-0121, `board.rs`): the Board button in the tab strip lays every open canvas side by side on one surface (positions in `Paint::board_pos`, saved). One view covers all; the current canvas keeps all the pointer maths through `board_offset` (its board position added to the pan), so every tool works on it unchanged. A press on another canvas makes it current before the frame's input is read (`board_pick`); strokes stop at the canvas edge. Drag a canvas header to move it. Flip view and the 3x3 preview only affect the current canvas.
Docks (QA-0125): the tool column holds only tools and colours. Which docks are shown is set in the top bar's Docks menu (`chrome.rs::docks_menu`, docks icon) or in each dock's own ≡ menu (its settings, such as the colour wheel's shape, and Hide; moving stays on the dock's arrows), as painting apps give each palette; the choice is saved by `keep_docks`. Not done: dragging a dock out to float it (docs/design.md asks docks to float), see docs/status/untested.md.
The shown/hidden choice is shared by every open Paint tab (one saved setting).

## Brush settings (QA-0126)
The Tool properties dock shows the current brush as a header (sample stroke, name, settings window, Reset, "Draws like" badges) and Tip, Stroke and Pen pressure groups of `theme::BarSlider` bars, folded with `forge_ui::fold_band` like Forge's inspector (`brush_props.rs`). Mirror X/Y, Wrap and Pen pressure are icon toggles under it. Not run in the real app yet.

Undo keys (QA-0147): holding Ctrl+Z or Ctrl+Y repeats undo or redo (the OS key repeat, input.rs); other keys ignore repeats. Other modules keep their own Ctrl+Z handling.

Toolbar and Layer colour (QA-0148, 0150, 0141): the Animate button is gone from the top bar (the anim panel code stays, unreachable, until the owner decides). The Tool properties dock has a Layer colour toggle next to Mirror/Wrap/Pen force; it switches the active layer's tint on or off (the colour is picked in the Layers dock) and pushes an undo step. The active layer's name field has a finite width so the Layers dock row is not wider than the dock.
## Alpha lock, eraser cursor, pen priority (QA-0138, 0144, 0153)
- The layer lock icon is an alpha lock for every paint tool (not Select, Lasso, Wand, Move): `PixBuf.lock_alpha` restores the old alpha (and clear pixels whole) after each move and at the end of a stroke, like the selection guard.
- The round brush/eraser cursor shrinks with pen pressure (`engine::pressure_size_factor`, same curve as the stroke); with no pressure it is the fixed full-size circle.
- While a pen touches (a Touch event with force), mouse or finger events more than 12 px from it are ignored for up to 400 ms after its last event, so a second input cannot draw a stray line.
- Not tested: the pressure cursor and the pen priority need a real pen; not run in the real app.

## Layer drag, reference board (QA-0137, QA-0136)
- Dragging a layer row moves the layer (`Stack::move_block`, see Layer folders). Only a release seen while the list is drawn moves it.
- "Open reference board" sits in the reference images menu, not as its own button, so Paint has one place for references.
## Layer folders (QA-0149)
`Stack::list` stays flat, bottom first. A folder is a `Layer` with `folder` set and an empty buffer; its contents sit right under it and name it as `parent` (uid, 0 = top level). `layers/folders.rs` reads that as a tree: a folder's contents are mixed on their own, then mixed in like one layer, so its opacity, blend mode, colour and visibility act on the whole folder. Structural changes call `tidy()` to repair parents. Folders can't be painted on, merged down or merged into; Convert to layer (right-click a folder row) bakes the folder into one layer and puts the folder in Bring back. Saved as `folder`, `parent` (index) and `open` in the layer metadata.

## Pen tilt (QA-0145)
`platform::tablet` keeps the pen's latest lean (`tilt()`, upright 0 to flat 1 plus its direction): the Wayland reader sets it from `zwp_tablet_tool_v2.tilt`, Windows from each pen message (`GetPointerPenInfo` in a window subclass), X11 from the XInput 2 "Abs Tilt X/Y" valuators of raw motion (root window; the tip-down grab belongs to winit) on Kiln's own x11rb connection, while the pen is over Kiln's window. Near upright (under about 4°) a stroke keeps its last direction, and the engine blends directions the short way round. Paint hands it to every soft-brush stroke copy (`soft::Stroke::lean`, mirrored with the copy) and the shared engine reads it as `Pt::tilt`/`Pt::az`. Tilt is one more dynamics source (`settings::TILT`, now for Kiln Paint too), so a dynamic can follow pressure and tilt at once, sharing one lowest value. The Tool properties dock has a Pen tilt group (size, opacity, flow, roundness, angle; `pressure_panel::tilt_rows`). Built-in group "Tilt": Tilt pencil, Tilt nib, Tilt shader; upright (and with a mouse) they draw like plain brushes. The brush previews lean the pen with the pressure.

## Layer menu, view rotation, tool icons (QA-0151, 0143, 0142)
- Right-click a layer row: Merge down, Merge selected (Ctrl+click marks layers, kept in `Paint::layer_marks`) and Merge visible (`Stack::merge_many` / `merge_visible`: into the lowest layer, bottom to top). "Convert to layer" waits for layer folders (QA-0149).
- View rotation (single canvas only: with several canvases on the board it stays upright): `Paint::rot` (radians, about the canvas centre) is applied in the shader (`U::turn`), in `to_texel_f` and in the overlay mapping `tp`; keys `,` and `.` turn by 15 degrees (no field habit: painting apps differ), the top bar Rotate view button turns right, right-click turns upright. Only the view turns, never the pixels.
- Tool icons: Brush, Wand, Smudge, Blur, Picker and Lasso were redrawn in `tool_icon` to read as a paintbrush, sparkle wand, finger smear, water drop, eyedropper and rope loop.
- Zoom keys (QA-0162): `=` zooms in and `-` zooms out about the canvas centre (actions `zoom_in` / `zoom_out` in `tabs/paint/actions.rs`, repeat while held). Plain keys only; Ctrl-based keys stay with QA-0156.

## Adjust card (QA-0169) and hover audit (QA-0168)
The Adjust card (`side_panels.rs`) is folded groups (`forge_ui::fold_band`) in group colours: Colour (BarSlider bars + Apply/Reset), Filters, Colours (quantize, snap, dither, poster), Flip and turn, Tiling. Buttons are `theme::btn_icon_wide`, so a row shares the card width, and `btn_drawn` centres icon and label when a button is wider than its content. `BarSlider` lights only the bar under the pointer, not its icon column. Tab hover uses `rect_contains_pointer`, so the close cross does not blank the tab. Not run in the real app.
## Colour mixing (QA-0166)
A brush's "mixing" setting (`gfx::brush::settings`, Kiln Paint only) is Digital (colours blend like light, plain opacity) or Pigment (colours mix like paint: yellow over blue gives green). Pigment is `gfx::pigment`, a port of spectral.js (MIT, credited in assets/licenses/credits.txt): a colour becomes a 38-band reflectance spectrum and spectra mix with Kubelka-Munk. It works where a stroke meets the layer (`live::onto`, Normal blend mode only; other modes, Behind, Clear and erasing are unchanged), per pixel against the colour under the whole stroke, so the stroke does not mix with itself. The stroke's opacity is the share of paint in the mix, so a full-opacity stroke still covers: lower the opacity or flow to see the mix. Over transparent pixels the paint goes down as it is. The Tool properties dock has a Colour mixing group with the Digital / Pigment switch. Defaults: Paint group brushes, Airbrush and Tilt shader are Pigment; pencils, inks and markers are Digital. Mixes outside sRGB are clamped (spectral.js's gamut mapping is not ported). Not run in the real app. Later batches (wet brush, Smudge and Blur in the engine) build on `pigment::mix` and `Mixer`.
## Dock and popup sizes (QA-0154, 0155, 0157)
Dock columns are 256 to 420 px wide and a stacked dock is at least 150 px tall (Colour 230), so a drag cannot cut buttons off (`DOCK_*` in paint.rs); the Colour row wraps instead of clipping. `steady_tip` shows no tip over a control whose own menu is open (More menu pushed off screen). The shortcuts window opens at 40% of the window width, resizes, and its list height follows the window; the brush settings list height follows the window too.

## Eraser, Duplicate, Adjust, docks (Paint gap review fixes 1 to 6, 2026-12-13)
- The eraser keeps its own settings in `Opts`: `eraser_brush` (the smooth eraser's brush; its Tool properties panel edits it through `eraser_brush_panel`, which swaps it in for the run), `eraser_size` and `eraser_round` (pixel eraser). `eff_opts`, `tool_brush`, `tool_size_mut` and the outline follow the current tool (card 140).
- Duplicate (More menu and the canvas picker) keeps the layers: `duplicate_canvas` stores `Stack::save` in `kept` beside the flat texture.
- Adjust sliders survive a canvas click; Escape or Reset clears them.
- The pixel grid is off by default.
- Colour docks start 260 px tall and Brushes 180 px, so Layers gets room at 1366x768 (`DOCK_START_H_*`).
- Tool panel: Mirror X/Y and Wrap show only for painting tools; Pen force only for pressure tools. Layer colour shows for every tool (it is the layer's state).
- Open: fix 7 of the gap review (duplicate controls), see docs/status/questions.md.
