# Playtest

- Tab ids: `playtest`
- Source: src/tabs/playtest.rs
- Reference apps: GitHub Issues, Linear
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Report list left with status filters, report detail right.

## Code map
- `src/tabs/playtest.rs`: `Playtest` (`fresh()`), `Tab::ui`; `shown()` filters (open_f, kind, status, search), `run()` new/send/sendall/md/csv/shot/paste/delete.
- Layout (GitHub Issues / Linear): top bar = segmented Open n / Closed n / All n, search, kind + status filters | Export (Markdown/CSV popup), ⋯ (send open reports to Board), New report (primary). Left: report list. Centre: title, steps, notes, screenshots; properties column on the right (status, kind, severity, build, tester, date, Send to Board, Delete); below 640 px the properties go on top.

## Status
- 2026-11-17: redesigned. Added Open/Closed/All (default Open); metadata moved into a Linear-style properties column.
