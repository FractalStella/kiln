# Jams

- Tab ids: `jams`
- Source: src/modules/jams.rs
- Reference apps: itch.io jam pages
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Focus card, jam list + timeline, detail.

## Code map
- `src/modules/jams.rs`: `Jams` (`fresh()`, saved in the data dir, not the project), `Tab::ui`; `timeline()`, `card()`, `detail()` (right panel), `ics()`. `jams/browse.rs`: the Browse page (`Browse::ui`, its own filter bar and detail).
- Layout (itch.io): top bar = segmented My jams / Browse jams; on My jams also Active/Upcoming/Past/All + sort | link box, ⋯ (add by hand, refresh all, export .ics), Add jam (primary). Body: focus card, timeline, jam cards; detail panel on the right.

## Status
- 2026-11-17: page switch, filters and add-link merged into one top bar; Add by hand / Refresh all / Calendar moved into ⋯. Detail panel date hints truncate instead of clipping.
