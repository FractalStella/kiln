# Settings

- Tab ids: `customize` · module `customize` (shelf KILN, title SETTINGS). A panel over your work, not a document module (`suite::is_panel`); no undo buttons (`shell.rs` `has_undo_buttons`).
- Source: src/modules/customize.rs, src/modules/customize/storage.rs
- See [[Design system]] · [[Kiln]]

## Code map
- `customize.rs`: `Customize` (`new`), `Page` = Look | Storage (`theme::segmented` switch).
- Look: heat lines, background pattern (strength, motion, "Also inside modules"), ligatures, Rising sparks on Home (`Config::sparks`, moved from Preferences by QA-0056; an old `Prefs::still` is carried over once at start), and which built-in wallpapers or effects are shown per area (home screen, Forge/UI/Scenes, writing, planning, sound, art, levels).
- Storage (`customize/storage.rs`): what you imported and the space it takes (`shelves`, `measure`, `size_of`, `human`). The examples card was removed 2026-12-05 (examples are built on the fly).
- Built-in wallpapers live in `wallpaper::BUILTIN` (assets/backgrounds/*.jpg, 2560x1440). Pictures listed in `wallpaper::ADULT` only show with Customize > "Show adult backgrounds" (off by default, `Config::show_adult`): they are left out of `choices()`, `builtin_texture` refuses them, and `Config::drop_adult` resets an earlier pick to the default. To add one, put it in BUILTIN and list its id in ADULT.
- 2026-12-10 QA-0017: Strength sliders (built-in and own pictures) are 0..1, 0 draws nothing, alpha capped (wallpaper::picture_alpha); field builtin_strength.
