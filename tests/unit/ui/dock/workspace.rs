use super::*;

fn layout(panel: &str, left: bool) -> Layout {
    use crate::ui::dock::tree::{Node, Side};
    let mut t = Layout::default();
    t.set_edge(if left { Side::Left } else { Side::Right }, Node::tabs(&[panel]), 200.0);
    t
}

fn presets() -> Vec<Workspace> {
    vec![
        Workspace { name: "Painting".into(), layout: layout("colour", false) },
        Workspace { name: "Pixel art".into(), layout: layout("colour", true) },
    ]
}

#[test]
fn names_are_trimmed_and_capped() {
    assert_eq!(clean_name("  Inking  ").as_deref(), Some("Inking"));
    assert_eq!(clean_name("   "), None);
    assert_eq!(clean_name(&"x".repeat(50)).map(|n| n.chars().count()), Some(NAME_MAX));
}

#[test]
fn built_in_workspaces_come_first_then_the_users() {
    let mut st = Store::default();
    st.save_as("Inking", &layout("layers", true));
    st.save_as("painting", &layout("layers", true));
    assert_eq!(st.names(&presets()), vec!["Painting", "Pixel art", "Inking"]);
}

#[test]
fn save_as_replaces_a_workspace_of_the_same_name_and_makes_it_current() {
    let mut st = Store::default();
    assert_eq!(st.save_as("Inking", &layout("a", true)).as_deref(), Some("Inking"));
    st.save_as("inking", &layout("b", false));
    assert_eq!(st.saved.len(), 1);
    assert_eq!(st.find(&presets(), "INKING"), Some(layout("b", false)));
    assert_eq!(st.current.as_deref(), Some("inking"));
    assert_eq!(st.save_as("  ", &layout("c", false)), None);
}

#[test]
fn pick_gives_the_users_copy_before_the_built_in_one() {
    let mut st = Store::default();
    assert_eq!(st.pick(&presets(), "Pixel art"), Some(layout("colour", true)));
    assert_eq!(st.current.as_deref(), Some("Pixel art"));
    st.save_as("Pixel art", &layout("layers", false));
    assert_eq!(st.pick(&presets(), "pixel art"), Some(layout("layers", false)));
    assert_eq!(st.pick(&presets(), "Missing"), None);
}

#[test]
fn reset_puts_a_built_in_workspace_back_and_drops_the_users_copy() {
    let mut st = Store::default();
    st.save_as("Painting", &layout("layers", true));
    assert_eq!(st.reset(&presets()), Some(layout("colour", false)));
    assert!(st.saved.is_empty());
    st.save_as("Inking", &layout("a", true));
    assert_eq!(st.reset(&presets()), Some(layout("a", true)));
    st.current = None;
    assert_eq!(st.reset(&presets()), None);
}

#[test]
fn only_the_users_own_workspaces_can_be_deleted() {
    let mut st = Store::default();
    st.save_as("Inking", &layout("a", true));
    assert!(!st.delete(&presets(), "Painting"));
    assert!(st.delete(&presets(), "inking"));
    assert!(st.saved.is_empty());
    assert_eq!(st.current, None);
}

#[test]
fn a_layout_survives_a_round_trip_through_json() {
    let mut st = Store::default();
    st.save_as("Inking", &layout("a", true));
    let back: Store = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
    assert_eq!(back, st);
}

#[test]
fn a_switcher_shows_the_first_built_in_until_one_is_picked() {
    let mut st = Store::default();
    assert_eq!(st.shown(&presets()), "Painting");
    st.pick(&presets(), "pixel art");
    assert_eq!(st.shown(&presets()), "Pixel art");
}
