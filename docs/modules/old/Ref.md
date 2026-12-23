# Ref

- Tab ids: `ref`
- Source: src/modules/refboard.rs
- Reference apps: PureRef
- See [[Design system]] · [[Workflow]] · [[Kiln]]

## Target layout
Chrome-less canvas; minimal floating bar; right-click menu for everything.

## Code map
- `refboard.rs`: `RefBoard` (state: `doc.items` pictures + notes, `pics` pixels/textures, `pan`/`zoom`, `sel`), actions in `run()`.
- No panels: the board fills the tab. Floating pills are `egui::Area`s (so they swallow their own clicks):
  - the module bar (`ref_bar`): Keep on top · Fit · ☰ (paste, note, arrange) · **Add pictures** (ember).
  - top left `ref_sel`, only with a selection: Flip, Turn, Grey, Lock, opacity, remove.
  - bottom left `ref_picks`: colours picked with I (click copies the hex).
- Right-click anywhere: `board_menu` (the picture under the pointer: edit note, flip, turn, grey, lock, opacity, front/back, remove; then add/paste/note, fit, arrange, keep on top).
- Keys: H flip, R turn, G grey, Del, F fit, Ctrl+V paste, hold I to pick a colour.

## Status
- 2026-11-17: redesigned chrome-less. "Send to back" was in code but had no button; now in the right-click menu. Hand-test: right-click on a picture selects it and opens its menu; Keep on top.

## PureRef boards (.pur) — 2026-12-02
- `src/modules/refboard/pur.rs` reads PureRef 2.x boards (a SQLite database hidden behind a header; the first H bytes were moved to the end of the file). Spec from FyorDev/pur-2-file-format. Gives pictures (original bytes), notes (HTML to text), position, free rotation, mirror, non-uniform scale, crop, z order, opacity, lock, greyscale flag, name/comment (hover text). Groups are flattened with their transforms.
- Ref `Item` gained `angle`, `crop`, `stretch`, `comment`; drawing, hit test and the colour picker honour them.
- Not imported: drawings (reported), note colours and fonts, animation state, linked pictures that are gone (reported). PureRef 1.x boards are refused with the reason.
- Tests: tests/unit/modules/refboard/pur_tests.rs (synthetic board; an ignored test reads ~/Downloads/sabu.pur).
