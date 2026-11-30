# Database

- Tab ids: `database`
- Source: src/modules/office/database.rs, csv.rs
- Reference apps: Airtable, Apple Numbers
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Sheet tabs, formula bar, grid; primary Export CSV.

## Code map
- `src/modules/office/database.rs`: `Database` (`new()`), `Sheet` (cells, `shown()` evaluates formulas via `Calc`), `Tab::ui`; `run()` row/col/sort/sheet/import/export. `csv.rs` parse/write.
- Layout (Numbers/Airtable): top bar = sheet tabs (+, right-click rename/delete) | ⋯ (row/column/sheet actions), Import CSV…, Export CSV (primary). Formula bar: cell ref, column name, fx field, Sort ▾, Filter. Grid with right-click menus on cells, row numbers and headers, a + header cell (new column) and a "+ New row" line.

## Status
- 2026-11-17: redesigned. Six row/column buttons replaced by right-click menus, + cells and ⋯; sheet tabs moved from the bottom bar to the top bar; sample data formulas fixed (they were off by one row).
