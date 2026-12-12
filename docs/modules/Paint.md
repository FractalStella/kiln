# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- The pixel grid shows from 4x zoom and inks dark on light pixels and light on dark ones.
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

## Brush settings (QA-0126)
The Tool properties dock shows the current brush as a header (sample stroke, name, settings window, Reset, "Draws like" badges) and Tip, Stroke and Pen pressure groups of `theme::BarSlider` bars, folded with `forge_ui::fold_band` like Forge's inspector (`brush_props.rs`). Mirror X/Y, Wrap and Pen pressure are icon toggles under it. Not run in the real app yet.

## Alpha lock, eraser cursor, pen priority (QA-0138, 0144, 0153)
- The layer lock icon is an alpha lock for every paint tool (not Select, Lasso, Wand, Move): `PixBuf.lock_alpha` restores the old alpha (and clear pixels whole) after each move and at the end of a stroke, like the selection guard.
- The round brush/eraser cursor shrinks with pen pressure (`engine::pressure_size_factor`, same curve as the stroke); with no pressure it is the fixed full-size circle.
- While a pen touches (a Touch event with force), mouse or finger events more than 12 px from it are ignored for up to 400 ms after its last event, so a second input cannot draw a stray line.
- Not tested: the pressure cursor and the pen priority need a real pen; not run in the real app.
