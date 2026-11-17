# Mind

- Tab ids: `mind`
- Source: src/tabs/desk/mind.rs
- Reference apps: Miro, XMind
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Endless canvas, floating minimal toolbar.

## Code map
- `src/tabs/desk/mind.rs`: `Mind`, `Doc` (items, links, `tidy()`, `svg()`, `outline()`), `Tab::ui` (canvas), `floating()` (the floating bars), `run()`.
- Layout (Miro): top bar = hint (or the Connect prompt) | Tidy, ⋯ (import outline), Export (primary: SVG / Markdown outline). Canvas with floating bars: shape tools + Connect on the left edge, the selected item's bar above it (colour, shape, + Child, + Sibling, Delete), zoom − 100% + bottom right (zooms about the view centre).

## Status
- 2026-11-17: redesigned from a wrapped button row into Miro-style floating toolbars.
