# Settings

- Tab id and module `customize` (folder settings). An ordinary tab, opened by the gear in the top bar or Ctrl+, and never on the Home wall (`suite::is_panel`); no undo buttons (`shell.rs` `has_undo_buttons`).
- Source: src/modules/settings/mod.rs (`Page`, `open`, `open_keys`), tabs/customize.rs (list, search, column), tabs/customize/*.rs (a file per page).
- To lead somewhere from another module: `modules::settings::open(Page::…)`. The command palette lists every page.

## Pages
Every setting is a `kit::setting_row` (name and a line about it, the control in the right half). Every page must fit 1024 x 700, also at 150%: tests/unit/modules/settings/tabs/customize/tests.rs.

- Look (`look.rs`): the built-in picture and where it shows, own pictures per screen, the pattern and sparks on Home; "Reset this page" stands beside the title. Pattern tiles are still pictures (`backdrop::still`). `edit_look` in customize.rs saves and applies a change to `wallpaper::Config`.
- Text and size (`text.rs`): density, interface size (one drop-down; the size slider with its preview from QA-0054 went with UI plan 3.2), ligatures (only here; Story's menu lost its copy in 3.3). Density no longer changes the interface size.
- Panels and layout (`panels.rs`): how docks fit the window (`adaptive::Fit`), scene view quality.
- Keys (`keys.rs`): the only place that changes keys (`ui::shortcuts_window::KeyEditor`). The F1 window only shows them and leads here.
- Sound (`sound.rs`): volume, mute and a test sound, kept in `sfx::play`; the shell saves them (`remember_window`).
- Storage and Extra tools (`storage.rs`): what is on disk (`shelves`, `measure`); C# for Forge and Blender.
- This computer (`computer.rs`): who you are here, and your GitHub account.
- Privacy (`privacy.rs`): counting feature use (`ui::usage`) and its counts. The first-start question is src/app/shell/usage_question.rs.
- Updates (`updates.rs`): the channel; in test builds also the developer overlay and control names.
- About and licences (`about.rs`): the version and every component, from build/credits.rs and assets/licenses/credits.txt.

The accepted pictures (settings.png, settings-end.png) also show settings that Kiln does not have yet: panel brightness, contrast, warmth, main colour, bar behind numbers, icon colours, tool button names, tips, movement, pages for the Home screen, pen and mouse, and files and autosave, a live preview at the right.

## Pictures
- Built-in wallpapers live in `wallpaper::BUILTIN` (assets/backgrounds/*.jpg, 2560x1440). Pictures listed in `wallpaper::ADULT` only show with Settings > Look, "Show adult pictures" (off by default, `Config::show_adult`): they are left out of `choices()`, `builtin_texture` refuses them, and `Config::drop_adult` resets an earlier pick to the default. To add one, put it in BUILTIN and list its id in ADULT.
- 2026-12-10 QA-0017: Strength sliders (built-in and own pictures) are 0..1, 0 draws nothing, alpha capped (wallpaper::picture_alpha); field builtin_strength.
- 2026-12-12 QA-0095: a second adult background, "Ember by SweaterWeather" (ember_sweaterweather_nsfw.jpg, in `wallpaper::ADULT`). QA-0127: Paint shows the built-in background by default (`Config::show_paint_once`).
