# Paint

Module-scope exceptions (docs/design.md, "Two scopes"):
- Colours: the wheel, the Colour popover and the hex field always edit the brush colour (left mouse). The second colour is changed by swapping it in (second swatch, swap button or X), editing, and swapping back. A highlighted swatch is therefore always the colour that paints (QA-0066, 0067, 0089).
- Back: over the canvas, a pen's Back button (Alt+Left, Browser Back or the mouse's Back button) undoes, and the Shell's Alt+Left (go Home) stays off for that frame (`modules::set_back_is_undo`; QA-0070).
- The pixel grid shows from 4x zoom and inks dark on light pixels and light on dark ones.
- A selection started in any copy of the 3x3 preview belongs to the middle copy; hidden layers take no paint.
- Brushes panel: the "Tilt" group is named for the pen input, not a kind of brush (QA-0145), so the tilt samples are found in one place.

Keys (QA-0119): every key except the fixed ones (Ctrl+Z/Y, Ctrl+C/X/V, Esc, Backspace) is an action in `tabs/paint/actions.rs`; the user changes them in More > Keyboard shortcuts (`ui/shortcuts_window.rs`, saved by `ui/keymap.rs`). Tooltips and menu labels must read keys through `actions::tip/keys/menu_label`, never hard-code them.

## Brush settings (QA-0126)
The Tool properties dock shows the current brush as a header (sample stroke, name, settings window, Reset, "Draws like" badges) and Tip, Stroke and Pen pressure groups of `theme::BarSlider` bars, folded with `forge_ui::fold_band` like Forge's inspector (`brush_props.rs`). Mirror X/Y, Wrap and Pen pressure are icon toggles under it. Not run in the real app yet.

## Pen tilt (QA-0145)
`platform::tablet` keeps the pen's latest lean (`tilt()`, upright 0 to flat 1 plus its direction): the Wayland reader sets it from `zwp_tablet_tool_v2.tilt`, Windows from each pen message (`GetPointerPenInfo` in a window subclass), X11 from the XInput 2 "Abs Tilt X/Y" valuators of raw motion (root window; the tip-down grab belongs to winit) on Kiln's own x11rb connection, while the pen is over Kiln's window. Near upright (under about 4°) a stroke keeps its last direction, and the engine blends directions the short way round. Paint hands it to every soft-brush stroke copy (`soft::Stroke::lean`, mirrored with the copy) and the shared engine reads it as `Pt::tilt`/`Pt::az`. Tilt is one more dynamics source (`settings::TILT`, now for Kiln Paint too), so a dynamic can follow pressure and tilt at once, sharing one lowest value. The Tool properties dock has a Pen tilt group (size, opacity, flow, roundness, angle; `pressure_panel::tilt_rows`). Built-in group "Tilt": Tilt pencil, Tilt nib, Tilt shader; upright (and with a mouse) they draw like plain brushes. The brush previews lean the pen with the pressure.
