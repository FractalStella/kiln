# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- The pixel grid shows from 4x zoom and inks dark on light pixels and light on dark ones.
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

## Brush settings (QA-0126)
The Tool properties dock shows the current brush as a header (sample stroke, name, settings window, Reset, "Draws like" badges) and Tip, Stroke and Pen pressure groups of `theme::BarSlider` bars, folded with `forge_ui::fold_band` like Forge's inspector (`brush_props.rs`). Mirror X/Y, Wrap and Pen pressure are icon toggles under it. Not run in the real app yet.

## Layer menu, view rotation, tool icons (QA-0151, 0143, 0142)
- Right-click a layer row: Merge down, Merge selected (Ctrl+click marks layers, kept in `Paint::layer_marks`) and Merge visible (`Stack::merge_many` / `merge_visible`: into the lowest layer, bottom to top). "Convert to layer" waits for layer folders (QA-0149).
- View rotation: `Paint::rot` (radians, about the canvas centre) is applied in the shader (`U::turn`), in `to_texel_f` and in the overlay mapping `tp`; keys `,` and `.` turn by 15 degrees (no field habit: painting apps differ), the top bar Rotate view button turns right, right-click turns upright. Only the view turns, never the pixels.
- Tool icons: Brush, Wand, Smudge, Blur, Picker and Lasso were redrawn in `tool_icon` to read as a paintbrush, sparkle wand, finger smear, water drop, eyedropper and rope loop.
