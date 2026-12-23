# Foley

- Tab ids: `foley` (a tab in the Audio workspace)
- Source: src/modules/foley.rs (uses `src/modules/studio/kit.rs` widgets and `studio::rec::Recorder`)
- Reference apps: Soundly, Splice
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Search + tag filter on top, sound list, waveform + trim editor; primary Export.

## Code map
- `Foley` (`impl Tab`), data `Doc { sounds: Vec<Sound> }`, audio in `clips` (original bytes + decoded PCM), `processed()` = trim/fade/gain.
- `ui` → `top_bar` (search field, Add sounds…, round record + timer | sound count, ☰ send to sound bank / delete, **Export**) →
  `filter_row` (Splice-style kind chips with counts + rating filter) → left `list` (rows with cached mini waveform `peaks`, playhead,
  stars) + centre `editor` (play, name, big trim `waveform` with playhead, Sound: gain/normalise/fades, Organise: kind, rating, tags,
  notes). Empty library → `theme::empty_state` (Add sounds / Record).
- Export: `export_sheet` modal → "Save as WAV files…" (`run("export")`) or "Send to the project's sound bank" (`run("bank")`).
- Actions go through `todo` → `run(what)`; `commands()` exposes them to the command palette. `test_scenario` = 7 synthetic sounds.

## Status
- 2026-11-17: redesigned (search-first bar, kind chips, waveform thumbnails, one Export sheet). Hand-test: Record from the mic, WAV export.

- 2026-11-28: Now a tab inside Audio.
