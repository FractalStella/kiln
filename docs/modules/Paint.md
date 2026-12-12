# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- The pixel grid shows from 4x zoom and inks dark on light pixels and light on dark ones.
- Layers (QA-0137): drag a row (anywhere but its buttons and the name field) to move the layer; `Stack::move_to` keeps the active layer the live one. Not undoable, like the up/down buttons.
- Ref board (QA-0136): the top bar's Ref button opens the Ref module in its own window beside Paint (`modules::request_beside`). Pictures dropped from a browser reach Ref and Paint through `platform::drops` (QA-0135).
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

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

## View and sizes (QA-0140, 0142, 0143)
- The view can be turned (`paint/view.rs`): `view_turn` radians about the canvas's middle, after the flip; the board shows canvases straight, so `turn_now()` is 0 while it is on. `screen_of` and `to_texel_f` are the only maps between screen points and pixels; overlays must use them. The shader gets the turn as the 2x2 matrix `m` and the middle `p0` (mode 0 only; other mode-0 draws pass the identity). Keys - and = (15° steps), Straighten view, Shift+Space drag, the Rotate view menu next to Flip view, and the angle in the status bar (click to straighten).
- Each tool keeps its own size (`Opts::sizes`, swapped by `Paint::set_tool`); change tools only through `set_tool`.
- Alpha lock has its own icon ("lock_alpha"), a mark on locked rows and the / key. The Layers button bar reserves its real height (QA-0141).
- Tool icons Fill, Picker, Lasso, Smudge, Blur and Pixel pencil are shared glyphs (`bucket`, `dropper`, `lasso`, `smudge`, `blur`, `pixel_pen`), also used by Pixel (and `bucket` by Fonts).
