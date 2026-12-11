# Paint

- Tab ids: `paint`
- Source: src/modules/paint.rs + paint/
- Reference apps: Krita, Procreate
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Procreate / Krita, no side panel: tool column left (colour pair at its foot), Tool properties dock on the right (QA-0027), canvas fills;
textures in a picker at the top left with + New beside it; palette + readout in the bar under the canvas; Adjust / Animate float
over the canvas; primary Export (PNG).

## Code map
- `paint.rs`: `Paint` (state), textures live in `cx.shared.textures`; the edited one is a `Doc` (CPU `PixBuf` + `GpuDoc`). `paint/tools.rs` tools + `Opts`, `ops.rs` filters/palettes, `anim.rs` quick texture animations, `canvas.rs`/`canvas.wgsl` GPU drawing, `buf.rs` undo.
- `Tab::ui` panels: `paint_top` (`top_bar`), `paint_status` (`palette_bar`), `paint_tools` (`tool_column`), `paint_opts` (`tool_options`), central `canvas_ui` (returns the empty state's button), then `float_card` (egui Area) and `dialogs` (New/Resize/Rename/Delete/Import).
- Top bar: `doc_picker` (thumb + name + size; click = `gallery` popover: New / Import cards, then every texture: click opens, double-click renames, right-click Open/Rename/Duplicate/Delete) · + New · undo/redo · Grid · Tile 3×3 · Fit … Adjust · Animate toggles (field `dock` 0/1/2) · ⋯ (new, import, rename, resize, duplicate, delete, open in Generate, animate in Anim nodes) · **Export** (ember, saves a PNG).
- Tool column: 11 tools (`tool_icon`/`tool_btn`), the colour pair (click = `colour_popover`: Primary/Secondary segmented (`edit2`), colour picker, hex, recent), Swap (X).
- Tool options strip: tool name + its options … Mirror X / Mirror Y / Wrap / Pressure.
- Bottom bar `palette_bar`: palette swatches (click primary, right-click secondary, Shift+click remove), +, Presets, ⋯ (import/export/clear/extract) … status, cursor x,y + hex, zoom.
- Floating card `float_card`: `adjust_panel` or `anim_panel`, top-right of the canvas, Close button.

## Status
- 2026-11-17 (2): right panel removed (owner: "move away from right panel UX"). Texture list became the top-left picker + New; colour became a popover; palette moved under the canvas; Adjust / Animate became floating cards; empty state has its own New texture / Import buttons.
- 2026-12-10 (QA-0005): New texture window (paint/new_texture.rs): sizes in px, mm, cm or in at a resolution (px/in); Game, Print (A3–A6, B5, US Letter/Legal, Postcard) and Screen sizes; sizes the user saves, kept Kiln-wide with the last size and choices in paint_new_texture.json in Kiln's data folder; colour space sRGB colour or Linear data; fills shown as swatches (transparent, white, black, brush colour, second colour, grey noise, any colour). Textures carry PictureTags (dpi, linear) saved in shared.json and written into exported PNGs (pHYs, sRGB or gamma 1.0). Largest side 8192 px, or the graphics card's limit if lower.
- 2026-12-10 (QA-0006): a Colour panel docked above Layers (paint/colour_panel.rs) with the shared colour wheel (ui::colour_wheel: hue ring around a square or a triangle, the shape kept in Paint's state), the two colours as swatches that pick which one the wheel edits, swap and hex; the popover on the tool column stays. Layers: previews (kept per layer uid and pixel version), an eye to show or hide, clip and lock as icon toggles, the buttons as icons under the list. New tools: Move layer (V; the selection when there is one), Magic wand (W; Fill's tolerance, holes and several parts allowed), Smudge (K) and Blur (N) with their own size and strength (paint/smudge.rs). "Primary" and "Secondary" are now called the brush colour and the second colour.
- 2026-12-10 (QA-0007): Paint's panels (top bar, tool options, tool column, palette bar, right panel) use the docked frames theme::dock / dock_bar: they touch each other and the window edges, each outlined with BORDER, with an 8 px inner margin (design.md rule added). The tool column is 48 px.
- 2026-12-10 (QA-0008): brush edges (soft.rs tip_cover): one-pixel anti-aliasing from a signed distance, 4 × 4 samples per pixel for tips under 2.5 px radius, and a soft band of (1 − hardness)² of the radius so hard brushes stay crisp when big. Flat tips: Soft::roundness and angle (Round and Angle in the options bar). Twelve ready-made brushes in five groups and a docked Brushes panel above the layers (paint/brush_panel.rs) with a sample stroke per brush; Save brush keeps the current settings in Mine, Kiln-wide in paint_brushes.json. The "Brushes ▾" menu is gone (the panel replaces it).
- 2026-12-10 (QA-0022): every visible word says canvas instead of texture (module, formats and code names unchanged). QA-0023: the top bar of an open canvas has an Import icon menu (paint/import_menu.rs): Image as new layer, Image resized to this canvas, Image as new canvas, Paste copied area; the button is just "Import". QA-0024: already covered by the New window's Game / Print / Screen presets (QA-0005). QA-0026: a new canvas starts white. QA-0028: already covered by the layer previews (QA-0006).
- 2026-12-10 (QA-0032): a moved selection floats (paint/float.rs: `Mv` holds the piece and the layer without it; `Paint::float` keeps it between drags while the layer's `version`, the selection and the layer stay the same), so moving it again puts back what was under it instead of cutting a new hole. QA-0033 / QA-0035: one `Paint::deselect` for Esc, Ctrl+D, the None button and a click away; a lasso click or a loop of 1 px or less now clears the selection. QA-0034: the Lasso (like Select) carries its selection when dragged inside it; the Copy, Cut, Paste, All, None and Turn / Wide / Tall row shows for Select, Lasso and Wand. QA-0036: Gradient lays its colours over the drawing by their alpha, and a new "Fade out" toggle fades the brush colour to clear (default off). QA-0037: `soft::smooth_shape` takes `round`: Square tip gives sharp rectangle corners and flat line ends, Round tip rounded corners and round ends. QA-0038: `tools::fill_fringe` runs after a flood fill: soft pixels touching the fill take the fill behind them (see-through) or are pulled toward it by how close they are to the filled colour.
- 2026-12-11 (QA-0027): the options row along the top is gone; its settings live in a docked Tool properties panel on the right (paint/tool_panel.rs, between the canvas and the colour/brushes/layers dock; a gear toggle in the top bar shows or hides it; open state is not kept between runs, like the layers dock, its width is egui's). Brush tools: Size, Round, Angle, Hard, Opacity, Flow, Steady and two pressure switches (the Pen menu became switches); other tools their own options; Mirror X/Y, Wrap and Pen pressure at the foot. Selection tools: Copy/Cut/Paste/Clear/All/None and Turn/Wide/Tall/Transform.
- Hand-test: picker popover (open, double-click rename, right-click menu, New/Import cards), colour popover (secondary, hex), palette bar Shift+click remove, Adjust live preview + Apply in the card, Animate preview in the card, 1280x720 top bar fit.

- 2026-11-28: Smooth brush (paint/soft.rs) and layers (paint/layers.rs).

## Changes from the 2026-11-29 sweeps

- G2: brush bar no longer overlaps at 1100 wide.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.
- 2026-12-11 (QA-0036 follow-up): Gradient presets Colours, To clear, From clear (gradient.rs; replaces the Fade out toggle) with a preview strip over a checkerboard in the Tool properties panel. The invisible end keeps the other end's RGB and ends mix in premultiplied alpha, so no grey fringe; the gradient is laid over the layer by alpha and stays inside the selection. Default is Colours (opaque, on top).
