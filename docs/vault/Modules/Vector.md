# Vector

src/modules/vector.rs (on `canvas2d::View2D`), vector/model.rs, vector/svg.rs, vector/geom.rs, vector/letters.rs.
- Combine shapes (side panel): Combine, Cut, Overlap, Exclude (`geom::Op`, `geom::boolean`, `Art` in model.rs).
- Gradient fill: a shape's `fade` ("Fades to" colour, linear or radial), exported as an SVG gradient (svg.rs).
- Letters to outlines: `letters::outline` / `width`.

## Changes from the 2026-11-29 sweeps

- G8: toolbars no longer hide tools at 1100 wide.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one. The lines above the sweep list were checked against the code on 2026-12-05.
