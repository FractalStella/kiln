# Present

- Tab ids: `present`
- Source: src/modules/office/present.rs
- Reference apps: Keynote
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Slide strip left, slide centre, format inspector right; primary Play (present) + Export.

## Code map
- `src/modules/office/present.rs`: `Present` (`new()`), `Tab::ui`; `draw()` renders a slide (in a child Ui that takes no layout space), `fit()` 16:9 box, `run()` slide actions + play + `html` export, `slide_menu()` shared by ⋯ and the thumbnail right-click.
- Layout (Keynote): top bar = + Slide, "Slide n of m" | ⋯ (slide actions), Export…, Play (primary, F5). Left: numbered slide navigator (right-click: new/duplicate/move/delete; Up/Down keys pick). Centre: the slide. Below it: presenter notes. Right: inspector = slide text (Markdown), Layout segmented, deck Theme swatches.

## Status
- 2026-11-17: redesigned. The row of slide buttons moved into ⋯ and the thumbnail context menu; layout/theme combos became an inspector; text editor moved from the bottom to the inspector, notes stay under the slide. Fixed thumbnails overlapping (draw() used to move the caller's cursor).
- 2026-11-17 (freeform slides): rebuilt as PowerPoint/Keynote. present_model.rs (Deck/Slide/Obj, themes, layouts, hit/snap/resize/align/distribute/reorder/duplicate, Markdown migration), present_export.rs (CPU renderer → PNG + PDF, .pptx writer, HTML), present.rs (editor: top bar undo/redo, + Slide ▾ layouts, Text/Shape/Picture insert tools, Export ▾, Play primary; contextual format bar for the selection or the slide; slide strip with drag reorder + context menu; canvas with move/resize/rotate/line ends, snapping guides, marquee, in-place text editing, drop pictures; notes panel; player with transitions + builds). Old decks: no "v" key → migrate. Hand-test: drag/resize/rotate feel, text editing, groups, play builds/transitions, PPTX in PowerPoint/LibreOffice, PDF.

## Changes from the 2026-11-29 sweeps

- G5: slide export reports failed saves.
- Source: the board cards 238-290 and Plans/AimCheck, AimCheck2. Written 2026-11-30 from those lists; each line was not re-checked in the code.
