# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- The pixel grid shows from 4x zoom and inks dark on light pixels and light on dark ones.
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

## Brush settings (QA-0126)
The Tool properties dock shows the current brush as a header (sample stroke, name, settings window, Reset, "Draws like" badges) and Tip, Stroke and Pen pressure groups of `theme::BarSlider` bars, folded with `forge_ui::fold_band` like Forge's inspector (`brush_props.rs`). Mirror X/Y, Wrap and Pen pressure are icon toggles under it. Not run in the real app yet.

## View, sizes and alpha lock (QA-0138 to QA-0144)
- The view can be turned (`paint/view.rs`): `turn` radians about the canvas's middle, after the flip. `screen_of` and `to_texel_f` are the only maps between screen points and pixels; overlays must use them. The shader gets the turn as the 2x2 matrix `m` and the middle `p0` (mode 0 only). Keys - and = (15° steps), Straighten view, Shift+Space drag, the Rotate view menu next to Flip view, and the angle in the status bar (click to straighten).
- Each tool keeps its own size (`Opts::sizes`, swapped by `Paint::set_tool`); change tools only through `set_tool`.
- Alpha lock is the layer's `keep_alpha` ("lock_alpha" glyph, key /): the smooth brush keeps alpha while blending, every other painting tool through `PixBuf::lock_alpha`, applied with the selection guard.
- While the pen presses, the brush outline shows the pressure's size (`gfx::brush::engine::pressed_size`), the full size otherwise.
