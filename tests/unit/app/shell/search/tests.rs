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
