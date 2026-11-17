# Paint

- Tab ids: `paint`
- Source: src/tabs/paint.rs + paint/
- Reference apps: Krita, Procreate
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Tool column left, tool options strip top, colour + layers right; canvas fills; primary Export.

## Code map
- `paint.rs`: `Paint` (state), textures live in `cx.shared.textures`; the edited one is a `Doc` (CPU `PixBuf` + `GpuDoc`). `paint/tools.rs` tools + `Opts`, `ops.rs` filters/palettes, `anim.rs` quick texture animations, `canvas.rs`/`canvas.wgsl` GPU drawing, `buf.rs` undo.
- `Tab::ui` panels: `paint_top` (`top_bar`), `paint_status` (`status_bar`), `paint_tools` (`tool_column`: 11 tools with own icons `tool_icon`/`tool_btn`, primary/secondary colour pair, click swaps), `paint_right` (`right_panel`), `paint_opts` (`tool_options` strip over the canvas), central `canvas_ui`; `dialogs` for New/Resize/Rename/Delete/Import.
- Top bar: texture name (double-click renames) + size · undo/redo · Grid · Tile 3×3 · Fit · ⋯ (import image, rename, resize, duplicate, delete, open in Generate, animate in Anim nodes) · **Export PNG** (ember).
- Tool options strip: tool name (hint in tooltip) + its options (size + square/round, filled, tolerance, dither pattern/density, spray density, gradient dither, selection actions) … Mirror X / Mirror Y / Wrap / Pressure.
- Right panel: Colour (primary/secondary + hex, swap, recent) · Palette (swatches, +, presets, ⋯ import/export/clear/extract) · tab bar Textures / Adjust / Animate (`texture_list`, `adjust_panel`, `anim_panel`; field `dock`).

## Status
- 2026-11-17: redesigned to the Krita layout. Hand-test: tool icons read well, ⋯ actions, Textures tab buttons.
