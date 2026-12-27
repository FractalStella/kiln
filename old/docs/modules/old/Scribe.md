# Scribe

- Tab ids: `scribe`
- Source: src/modules/office/scribe.rs, md.rs
- Reference apps: iA Writer, Google Docs
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Word processor (Google Docs / Word): menu bar, formatting bar with ruler, page view, status bar; primary Export.

## Code map
- `src/modules/office/scribe.rs`: `Scribe` (`new()`), `Tab::ui`, `run()` (exports and open), `format_bar`, `find_bar`, `page_setup`, `upgrade` (old Markdown documents). The document model and editor are `office/rich/` (`doc.rs`, `editor.rs`, `layout.rs`, `docx.rs` read/write, `convert.rs`, `faces.rs`, `proof.rs` spell check with `Dictionary`). `md.rs` is the shared Markdown parser/renderer (Markdown export/import).
- `scribe_word.rs`: `menu_bar` (Document, Page setup, Edit, View, Insert, Table, Special character, Format, Paragraph style, Change case, Tools), `ruler`, `font_menu`, spell-check `panel`, `status_bar` (word count).
- Layout: top bar = title field | Export (primary: Word document (.docx), Web page (.html, print it to PDF), Markdown (.md), Plain text (.txt)), ☰ (the word processor menus; Open a document, Find and replace Ctrl+H, Show the outline, Page setup). Under it the formatting bar (and ruler); find bar when open; Outline on the left; status bar at the bottom.
## Status
- 2026-11-17: redesigned. Header/footer moved from the left panel into a Page setup popover; Import moved to ⋯; formatting buttons got their own bar; outline is clickable.

- 2026-11-17 (word processor): Markdown editor replaced by an on-page rich editor (Google Docs). Code: `office/rich/` doc.rs (model: blocks = Para/Table/Image/Rule, runs + Style), layout.rs (pagination, galleys), editor.rs (caret, selection, typing, IME, clipboard, undo, shortcuts, find), convert.rs (Markdown/HTML/text), docx.rs (Word writer + reader). scribe.rs = top bar (title, word count | Page setup, ⋯ open/replace/outline, Export: .docx / html-for-PDF / md / txt), formatting bar (undo/redo, zoom, style, font, size, B I U S, colour, highlight, link, align, spacing, lists, indent, Insert ▾, clear), find bar, outline. Old Markdown docs convert on load (`upgrade`). No native PDF yet (print the HTML). Hand-test: typing/selection/IME, tables, pictures (drop + resize), .docx round-trip in Word/LibreOffice.

- 2026-11-28: Proofreading (rich/proof.rs), system fonts (rich/faces.rs), menus, ruler, status bar (scribe_word.rs).

## Changes from the 2026-11-29 sweeps

- Card 263: Taller font list.
- Card 264: Changing the font keeps the selection box.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.
