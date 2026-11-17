# Scribe

- Tab ids: `scribe`
- Source: src/tabs/office/scribe.rs, md.rs
- Reference apps: iA Writer, Google Docs
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Focused editor + page preview; formatting bar; outline; primary Export.

## Code map
- `src/tabs/office/scribe.rs`: `Scribe` (`new()`), `Tab::ui`; `run()` does the format marks and exports (`md`, `html`, `import`); `page()` draws the paper preview; `headings()` feeds the outline. `md.rs` is the shared Markdown parser/renderer.
- Layout: top bar = title field + segmented Write / Split / Page | word count, Page setup popover (header, footer, page numbers), ⋯ (Import, show outline), Export (primary: Markdown / web page for PDF). Under it a Google-Docs-style formatting bar (hidden in Page view). Left: Outline (click = jump the cursor to that heading). Centre: writing column capped at 720 px (iA Writer), page preview on the right in Split.

## Status
- 2026-11-17: redesigned. Header/footer moved from the left panel into a Page setup popover; Import moved to ⋯; formatting buttons got their own bar; outline is clickable.
