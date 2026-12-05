# Mind

- Tab ids: `mind`
- Source: src/modules/desk/mind.rs
- Reference apps: Miro, XMind
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Endless canvas, floating minimal toolbar.

## Code map
- `src/modules/desk/mind.rs`: `Mind`, `Doc` (items, links, `tidy()`, `svg()`, `outline()`), `Tab::ui` (canvas), `floating()` (the floating bars), `run()`.
- Layout (Miro): top bar = hint (or the Connect prompt) | Tidy, ⋯ (import outline), Export (primary: SVG / Markdown outline). Canvas with floating bars: shape tools + Connect on the left edge, the selected item's bar above it (Colour, Shape ▾, Border, text size A− / A+ / Auto, Bold, + Child (Enter adds a sibling), Arrange menu: front/back, align, distribute, group, lock, duplicate, delete; a frame can be exported as PNG), zoom − 100% + bottom right (zooms about the view centre).

## Status
- 2026-11-17: redesigned from a wrapped button row into Miro-style floating toolbars.
- 2026-11-17 (whiteboard): Miro-style board. mind/model.rs (Obj kinds Sticky/Text/Shape/Node/Pen/Image/Frame/Stamp, Conn with anchored ends + routes + heads + labels, frames/groups/lock, tidy/outline, migration of old items/links), mind/draw.rs (egui shapes, shared by canvas + PNG; SVG writer), mind/render.rs (offscreen PNG via egui_wgpu), mind/templates.rs. mind.rs: floating tool rail (V H N T S M C P E F + highlighter, stamp, picture, templates, tool colour), contextual bar over the selection (colour, shape, border, text size, bold, align, + Child, ⋯ order/align/distribute/group/lock/duplicate; connector route/ends/colour/width/dash/label), zoom + minimap + frame list bottom right, in-place editing, Tab/Enter mind-map growth, anchor dots drag-to-connect or grow a sticky, drop/paste pictures. Pictures saved as img/<id>. Hand-test: all tools, PNG export (GPU path), old Mind files.
