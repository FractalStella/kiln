# Translate
Translating a game into many languages, in one place. Today an empty placeholder (the user's request, 2026-12-09).
Files: none yet

## Architecture
The game's translations are Godot .po files in `res://kiln/i18n/`, listed in project.godot; Forge's Translations tab writes them today (`forge/core/studio.rs`, `project/po.rs`, `project/loc_extra.rs`). When this module is built, it reuses that code instead of a second copy, and Forge's tab either moves here or stays as a quick view.
