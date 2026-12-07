# Present

- Tab ids: `present`
- Source: src/modules/office/present.rs
- Reference apps: Keynote
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Slide strip left, slide canvas centre, format bar on top, presenter notes below; primary Play + Export.

## Code map
- `src/modules/office/present.rs`: `Present` (`new()`), `Tab::ui`; slides are objects (text boxes, shapes, lines, pictures) on a 16:9 canvas: `canvas()` (edit), `paint_slide()` (draw), `fit()`, `format_bar()`, `strip()` (thumbnail strip, right-click menu), `run()` (slide actions, play, exports); `import_markdown` / `from_markdown` turn a Markdown file into slides. Model in `present_model.rs`; exports in `present_export.rs` (`render`, `pdf`, `pptx`, `html`, `png_rgb`).
- Layout (Keynote): top bar = + New slide, T Text (R rectangle, O ellipse, L line; drop a picture), "Slide n of m" | Play, Export (primary popup: PDF, PowerPoint (.pptx), Pictures (one PNG per slide), Web page (.html)), More ⋯ (Play from this slide, presenter window while playing, duplicate / move / delete slide, show presenter notes). Format bar: Layout ▾, Theme ▾, Transition ▾, Master background ▾, font, bold/italic, size, colours, fill, line, bullets/numbers, alignment, Arrange ▾. Left: numbered slide strip. Centre: the slide. Below: presenter notes.
## Status
- 2026-11-17: redesigned. The row of slide buttons moved into ⋯ and the thumbnail context menu; layout/theme combos became an inspector; text editor moved from the bottom to the inspector, notes stay under the slide. Fixed thumbnails overlapping (draw() used to move the caller's cursor).
- 2026-11-17 (freeform slides): rebuilt as PowerPoint/Keynote. present_model.rs (Deck/Slide/Obj, themes, layouts, hit/snap/resize/align/distribute/reorder/duplicate, Markdown migration), present_export.rs (CPU renderer → PNG + PDF, .pptx writer, HTML), present.rs (editor: top bar undo/redo, + Slide ▾ layouts, Text/Shape/Picture insert tools, Export ▾, Play primary; contextual format bar for the selection or the slide; slide strip with drag reorder + context menu; canvas with move/resize/rotate/line ends, snapping guides, marquee, in-place text editing, drop pictures; notes panel; player with transitions + builds). Old decks: no "v" key → migrate. Hand-test: drag/resize/rotate feel, text editing, groups, play builds/transitions, PPTX in PowerPoint/LibreOffice, PDF.

## Changes from the 2026-11-29 sweeps

- G5: slide export reports failed saves.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.
