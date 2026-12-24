use super::*;
use crate::ui::search::rank;

/// The project's commands and Model's, as listed while neither is on screen.
fn from_anywhere() -> Vec<Entry> {
    let model = suite::MODULES.iter().find(|m| m.id == "model").unwrap();
    let source = crate::modules::key_lists::commands_of("model");
    let lists: Vec<&'static KeyList> = crate::modules::key_lists::of("model").iter().copied().filter(|l| l.id == "model").collect();
    let mut items = project_items();
    items.extend(tab_items(model, "model", source, vec![], &lists, true));
    items.into_iter().map(|i| i.entry).collect()
}

fn first(query: &str, entries: &[Entry]) -> String {
    rank(query, entries).first().map_or_else(String::new, |&i| entries[i].name.clone())
}

#[test]
fn normal_map_project_settings_and_geometry_nodes_are_found() {
    let entries = from_anywhere();
    assert_eq!(first("Normal map", &entries), "Bake normal map…");
    assert_eq!(first("project settings", &entries), "Project settings");
    assert_eq!(first("Geometry nodes", &entries), "Geometry nodes");
}

#[test]
fn a_closed_module_lists_its_commands_once_and_only_on_typing() {
    let entries = from_anywhere();
    let triangulate = entries.iter().filter(|e| e.name == "Triangulate faces").count();
    assert_eq!(triangulate, 1);
    assert!(entries.iter().any(|e| e.kind == "Model tool"));
    let shown = rank("", &entries);
    assert!(shown.iter().all(|&i| entries[i].kind == "Project"), "only what is at hand shows before typing");
}

#[test]
fn keys_in_brackets_stand_apart_from_the_name() {
    assert_eq!(split_bracket("Go to file (Ctrl+P)"), ("Go to file", "Ctrl+P"));
    assert_eq!(split_bracket("Export brush (.kbrush)"), ("Export brush (.kbrush)", ""));
}

/// Forge's commands, listed while Forge is not on screen: names alone, keys apart, the best name first.
#[cfg(feature = "m-engine")]
#[test]
fn forge_is_found_from_anywhere_with_its_keys_apart() {
    let forge = suite::MODULES.iter().find(|m| m.id == "engine").unwrap();
    let source = crate::modules::key_lists::commands_of("engine");
    let lists = crate::modules::key_lists::of("engine");
    let entries: Vec<Entry> = tab_items(forge, "engine", source, vec![], lists, true).into_iter().map(|i| i.entry).collect();
    assert_eq!(first("save", &entries), "Save");
    let keys = |name: &str| entries.iter().find(|e| e.name == name).map(|e| e.keys.clone());
    assert_eq!(keys("Save"), Some("Ctrl+S".into()));
    assert_eq!(keys("Quick open a file"), Some("Ctrl+Shift+O".into()));
    assert_eq!(keys("Frame the selection"), Some("F".into()));
    assert!(entries.iter().all(|e| e.kind == "Forge" && !e.name.contains("   ")));
}
