# Playtest

- Tab ids: `playtest`
- Source: src/modules/playtest.rs
- Reference apps: GitHub Issues, Linear
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Report list left with status filters, report detail right.

## Code map
- `src/modules/playtest.rs`: `Playtest` (`fresh()`), `Tab::ui`; `shown()` filters (open_f, kind, status, search), `run()` new/send/sendall/md/csv/shot/paste/delete.
- Quick capture: `quick_parse()` (tokens `!sev` prefix, `#kind` (3+ letters) else tag, `@tester`, `v1.2` build; rest = title; defaults from the newest report), `quick_add()`. Field "Report a bug…" at the top of the list (id `pt_quick`); N (nothing focused) / Ctrl+Shift+B focus it; Enter adds and keeps focus; Esc clears; `Event::PasteImage` while it is focused (or with nothing focused and no report open) queues pictures for it, otherwise attaches to the open report. Reports have `tags` (search, list line, Tags field).
- Layout (GitHub Issues / Linear): top bar = segmented Open n / Closed n / All n, search, kind + status filters | Export (Markdown/CSV popup), ⋯ (send open reports to Artboards), New report (primary). Left: report list. Centre: title, steps, notes, screenshots; properties column on the right (status, kind, severity, build, tester, date, Send to Board, Delete); below 640 px the properties go on top.

## Status
- 2026-11-17: redesigned. Added Open/Closed/All (default Open); metadata moved into a Linear-style properties column.
- 2026-11-17 (later): quick capture line + tags; image paste now uses egui's PasteImage (the old Ctrl+V check never fired for images). Hand-test: N, type `Crash in shop !high #ui @Rae v0.4.2` + Enter, paste a screenshot into the field, Esc, Ctrl+Shift+B from a text field.
