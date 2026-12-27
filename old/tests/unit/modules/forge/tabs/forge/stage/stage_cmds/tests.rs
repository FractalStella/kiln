use super::*;
use std::collections::HashSet;

/// Every command Forge's search listed before it moved into the one search, as the id that does it now.
/// Maximize is gone on purpose: Focus mode is the one that hides the panels (owner, 2026-12-25).
const BEFORE: &str = "add_node new_scene play stop pause step frame grid gizmos ortho stats go:forge go:cast \
    go:moments go:flow go:ledger go:fire go:anvil clear_cache pseudoloc settings poly new_script script_part profiler \
    save save_as undo redo open_scene play_scene save_all quick_open close_scene reopen_scene next_tab prev_tab \
    project_find add_node instance_scene duplicate group rename delete lock unlock snap_floor ruler zoom_100 two_views \
    four_views screen_2d screen_3d screen_script screen_game library drawer focus_mode settings panel:library \
    assets panel:output panel:problems panel:debug panel:anim panel:tiles panel:frames panel:audio panel:git profiler \
    views:1 views:smart views:surface views:snap";

#[test]
fn no_command_is_lost_and_none_is_listed_twice() {
    let now = commands();
    let ids: HashSet<&str> = now.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), now.len(), "a command is listed twice");
    for id in BEFORE.split_whitespace() {
        assert!(ids.contains(id), "the search lost {id}");
    }
    let names: HashSet<&str> = now.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names.len(), now.len(), "two commands share a name");
}

#[test]
fn the_shared_keys_are_shown_as_they_are_pressed() {
    for (action, keys) in &super::super::keymap::FIXED {
        assert_eq!(action.keys.map(|k| crate::ui::keymap::label(&k)).as_deref(), Some(*keys), "{}", action.id);
    }
}
