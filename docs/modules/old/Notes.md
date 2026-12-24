# Notes

- Tab ids: `notes`
- Reference apps: Obsidian
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Code map (src/modules/notes/tabs/)
- `notes.rs`: the saved `Doc` (`notes.json`, pictures as `img/<id>`), text helpers (`links`, `tags`, `format_at`, `continue_list`, `snippet`), the `Tab`, the bar, the editor and preview panes.
- `notes/docks.rs`: the panels on `ui::dock::host`: Notes and Tags tabbed at the left, Links above Properties at the right.
- `notes/actions.rs`: every action and key.

## Layout (UI plan 7.5)
- Bar over the note: format icons | Write, Both, Read. Both stands one over the other when narrow. No bar while there is no note. In Read a `#tag` is a neutral chip (`formats::md::tag_marks` says what a tag is, for the preview and the Tags list alike).
- New note (Ctrl+N, `Tab::claims_new_key`; a new file: ☰ > File) and New folder: icons beside the search field. Delete: the row's menu or Del. Rename: the Name row in Properties (F2); while that panel is out of sight the field has a card of its own.
- Import and Export: the File menu. Panels: ☰ > Panels. Status bar: words, folders, notes.
- A note's title is its own saved field, not the first line of its text.

## Changes from the 2026-11-29 sweeps

- F1: deleting a note asks first or can be undone.
- F2: same for Team people, Sound FX sounds and Particle emitters.
- G12: one way to do each thing on empty screens.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one.
