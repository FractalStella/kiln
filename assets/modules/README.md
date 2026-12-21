# Module pictures

Hand-drawn pictures for the module cards on the home screen, one per module. None are drawn yet; until then each card shows the module's mark in its colour.

- File name: the module id plus `.png`, `.jpg` or `.webp` (for example `paint.png`). Drop the file here and rebuild: `build.rs` picks up every image in this folder, no code change needed.
- Shape: 16:10 (the card shows it at 112 x 70). Draw at 720 x 450 or larger so it stays sharp on high-density screens.
- Module ids (32, from `src/app/suite.rs`): `rig`, `model`, `level`, `paint`, `texture`, `story`, `fonts`, `audio`, `assets`, `scribe`, `present`, `cut`, `pixel`, `board`, `notes`, `mind`, `particles`, `brushes`, `customize`, `ref`, `tiles`, `photo`, `vector`, `team`, `playtest`, `jams`, `projects`, `engine`, `code`, `ui`, `scenes`, `database`.
