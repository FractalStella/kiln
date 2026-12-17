# Paint UI redesign (QA-0220)

- critique.md: the design critique of Fractal's screenshot (v0.32.0-beta.11) and the plan.
- crops/: pieces cut from that real screenshot, used by the mockup (appbar, tool column, colour wheel, canvas art, brush strokes, layer thumbs).
- Mockup: artifact "Paint UI redesign mockups" (https://claude.ai/artifact/6nRt4MUnhKaBHZtm3sQ8Ab), Before = the real screenshot, After = the plan composed from the crops.
- Code: first pass in src/modules/paint (one header row per dock, moves in the dock menu, compact Navigator, Import+References merged, Presets in the Palette menu, smaller rows, one 13 px type). Compiles, no tests or reviewers yet. Next: build the single right column of sections from the critique after Fractal picks the mockup.

Critique parts: 1 first pass, 2 element by element (measured), 3 windows and panels with the Ember cards, 4 modern direction (Procreate, Clip Studio, Photoshop), 5 code architecture (tokens, kit, DockHost, PanelSpec, lint ratchet, order of PRs), 6 trust and UX (risks of the Modern direction, states, feedback, flows to test), 8 what makes Clip Studio look professional (Pro board).
- Part 7, the whole workspace redesign with mockups at three sizes: redesign/README.md.

Critique parts: 1 first pass, 2 element by element (measured), 3 windows and panels with the Ember cards, 4 modern direction (Procreate, Clip Studio, Photoshop), 5 code architecture (tokens, kit, DockHost, PanelSpec, lint ratchet, order of PRs), 6 trust and UX (risks of the Modern direction, states, feedback, flows to test).
