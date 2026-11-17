# Present

- Tab ids: `present`
- Source: src/tabs/office/present.rs
- Reference apps: Keynote
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Slide strip left, slide centre, format inspector right; primary Play (present) + Export.

## Code map
- `src/tabs/office/present.rs`: `Present` (`new()`), `Tab::ui`; `draw()` renders a slide (in a child Ui that takes no layout space), `fit()` 16:9 box, `run()` slide actions + play + `html` export, `slide_menu()` shared by ⋯ and the thumbnail right-click.
- Layout (Keynote): top bar = + Slide, "Slide n of m" | ⋯ (slide actions), Export…, Play (primary, F5). Left: numbered slide navigator (right-click: new/duplicate/move/delete; Up/Down keys pick). Centre: the slide. Below it: presenter notes. Right: inspector = slide text (Markdown), Layout segmented, deck Theme swatches.

## Status
- 2026-11-17: redesigned. The row of slide buttons moved into ⋯ and the thumbnail context menu; layout/theme combos became an inspector; text editor moved from the bottom to the inspector, notes stay under the slide. Fixed thumbnails overlapping (draw() used to move the caller's cursor).
