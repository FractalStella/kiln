//! Every module's keys and listed commands, in one table (docs/design.md, Shortcuts): what each tab lists for the F1 window, which shows
//! them for all modules, open or not. A new module adds its line here; the lists themselves stand in the module.
use super::model::screen::keys as modelling;
use crate::gfx::scene3d::{key_lists as scene, search_commands};
use crate::ui::key_list::KeyList;
use crate::ui::search::Source;

/// Tab id and its lists.
static TABLE: &[(&str, &[&KeyList])] = &[
    ("paint", &[&super::paint::tabs::paint::actions::KEYS, &super::paint::tabs::paint::actions::BOOKLET_KEYS]),
    ("rig2d", &[&super::rig::key_lists::RIG]),
    ("model", &[&scene::MODEL, &scene::UV, &scene::ANIMATE]),
    ("modelling", &[&modelling::BOTH, &modelling::OBJECT, &modelling::EDIT, &modelling::UV, &modelling::TEXTURE, &modelling::SCULPT]),
    ("level", &[&scene::LEVEL]),
    ("dialogue", &[&super::story::key_lists::STORY]),
    ("font", &[&super::fonts::key_lists::FONTS]),
    ("board", &[&super::board::tabs::board::actions::KEYS]),
    ("ref", &[&super::refboard::tabs::refboard::actions::KEYS]),
    ("notes", &[&super::notes::tabs::notes::actions::KEYS]),
    ("code", &[&super::code::key_lists::CODE]),
    #[cfg(feature = "m-engine")]
    ("engine", &[&super::forge::tabs::forge::keymap::KEYS]),
];

/// The lists of the tab `id`; none for a tab without keys of its own.
pub fn of(id: &str) -> &'static [&'static KeyList] {
    TABLE.iter().find(|(tab, _)| *tab == id).map_or(&[], |(_, lists)| lists)
}

/// The tabs whose commands the search can list without the tab open (`ui::search::Source`). A tab not here is asked
/// for them once it is built (`Tab::commands`).
static COMMANDS: &[&Source] = &[
    &search_commands::MODEL,
    &search_commands::LEVEL,
    #[cfg(feature = "m-engine")]
    &super::forge::tabs::forge::stage_cmds::SOURCE,
];

pub fn commands_of(id: &str) -> Option<&'static Source> {
    COMMANDS.iter().copied().find(|s| s.tab == id)
}

#[cfg(test)]
#[path = "../../tests/unit/modules/key_lists/tests.rs"]
mod tests;
