# Scribe

- Tab ids: `scribe`
- Source: src/modules/office/scribe.rs, md.rs
- Reference apps: iA Writer, Google Docs
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Focused editor + page preview; formatting bar; outline; primary Export.

## Code map
- `src/modules/office/scribe.rs`: `Scribe` (`new()`), `Tab::ui`; `run()` does the format marks and exports (`md`, `html`, `import`); `page()` draws the paper preview; `headings()` feeds the outline. `md.rs` is the shared Markdown parser/renderer.
- Layout: top bar = title field + segmented Write / Split / Page | word count, Page setup popover (header, footer, page numbers), ⋯ (Import, show outline), Export (primary: Markdown / web page for PDF). Under it a Google-Docs-style formatting bar (hidden in Page view). Left: Outline (click = jump the cursor to that heading). Centre: writing column capped at 720 px (iA Writer), page preview on the right in Split.

## Status
- 2026-11-17: redesigned. Header/footer moved from the left panel into a Page setup popover; Import moved to ⋯; formatting buttons got their own bar; outline is clickable.

- 2026-11-17 (word processor): Markdown editor replaced by an on-page rich editor (Google Docs). Code: `office/rich/` doc.rs (model: blocks = Para/Table/Image/Rule, runs + Style), layout.rs (pagination, galleys), editor.rs (caret, selection, typing, IME, clipboard, undo, shortcuts, find), convert.rs (Markdown/HTML/text), docx.rs (Word writer + reader). scribe.rs = top bar (title, word count | Page setup, ⋯ open/replace/outline, Export: .docx / html-for-PDF / md / txt), formatting bar (undo/redo, zoom, style, font, size, B I U S, colour, highlight, link, align, spacing, lists, indent, Insert ▾, clear), find bar, outline. Old Markdown docs convert on load (`upgrade`). No native PDF yet (print the HTML). Hand-test: typing/selection/IME, tables, pictures (drop + resize), .docx round-trip in Word/LibreOffice.

- 2026-11-28: Proofreading (rich/proof.rs), system fonts (rich/faces.rs), menus, ruler, status bar (scribe_word.rs).

## Changes from the 2026-11-29 sweeps

- Card 263: Taller font list.
- Card 264: Changing the font keeps the selection box.
- Source: the board cards 238-290 and Plans/AimCheck, AimCheck2. Written 2026-11-30 from those lists; each line was not re-checked in the code.
