# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- The pixel grid shows from 4x zoom and inks dark on light pixels and light on dark ones.
- Layers (QA-0137): drag a row (anywhere but its buttons and the name field) to move the layer; `Stack::move_to` keeps the active layer the live one. Not undoable, like the up/down buttons.
- Ref board (QA-0136): the top bar's Ref button opens the Ref module in its own window beside Paint (`modules::request_beside`). Pictures dropped from a browser reach Ref and Paint through `platform::drops` (QA-0135).
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

## Brush settings (QA-0126)
The Tool properties dock shows the current brush as a header (sample stroke, name, settings window, Reset, "Draws like" badges) and Tip, Stroke and Pen pressure groups of `theme::BarSlider` bars, folded with `forge_ui::fold_band` like Forge's inspector (`brush_props.rs`). Mirror X/Y, Wrap and Pen pressure are icon toggles under it. Not run in the real app yet.

## Layer folders (QA-0149)
`Stack::list` stays flat, bottom first. A folder is a `Layer` with `folder` set and an empty buffer; its contents sit right under it and name it as `parent` (uid, 0 = top level). `layers/folders.rs` reads that as a tree: a folder's contents are mixed on their own, then mixed in like one layer, so its opacity, blend mode, colour and visibility act on the whole folder. Structural changes call `tidy()` to repair parents. Folders can't be painted on, merged down or merged into; Convert to layer (right-click a folder row) bakes the folder into one layer and puts the folder in Bring back. Saved as `folder`, `parent` (index) and `open` in the layer metadata.
