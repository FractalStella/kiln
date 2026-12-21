use super::*;

#[test]
fn labels_lose_icons_keys_and_numbers() {
    assert_eq!(clean_label("\u{e001} Layer 12").as_deref(), Some("Layer #"));
    assert_eq!(clean_label("Duplicate   Ctrl+D").as_deref(), Some("Duplicate"));
    assert_eq!(clean_label("Undo (Ctrl+Z)").as_deref(), Some("Undo"));
    assert_eq!(clean_label("42%"), None);
    assert_eq!(clean_label("\u{e001}"), None);
}

#[test]
fn never_used_is_seen_minus_used() {
    let mut d = Data::new(10);
    d.see("paint", "Fill");
    d.see("paint", "Blur");
    d.record("paint", "Fill", How::Click, 20);
    d.record("paint", "Fill", How::Keys, 30);
    let p = &d.places["paint"];
    assert_eq!(p.never_used(), vec!["Blur"]);
    assert_eq!(p.used["Fill"].total(), 2);
    assert_eq!(p.used["Fill"].last, 30);
}

#[test]
fn merge_adds_counts_and_keeps_the_earliest_start() {
    let mut a = Data::new(100);
    a.record("paint", "Fill", How::Click, 120);
    let mut b = Data::new(50);
    b.record("paint", "Fill", How::Click, 60);
    b.see("code", "Run");
    a.merge(&b);
    assert_eq!(a.since, 50);
    assert_eq!(a.places["paint"].used["Fill"].clicks, 2);
    assert_eq!(a.places["code"].never_used(), vec!["Run"]);
}

#[test]
fn a_full_place_stops_taking_new_labels() {
    let mut d = Data::new(0);
    for i in 0..MAX_PER_PLACE + 5 {
        d.record("paint", &format!("f{i}"), How::Click, 0);
    }
    assert_eq!(d.places["paint"].used.len(), MAX_PER_PLACE);
}

#[test]
fn shown_controls_splits_kiln_windows_from_the_module() {
    use egui::accesskit::{Node, NodeId, Role};
    let mut window = Node::new(Role::Window);
    window.set_label("Preferences");
    window.set_children(vec![NodeId(2)]);
    let mut in_window = Node::new(Role::Slider);
    in_window.set_label("Interface size");
    let mut in_module = Node::new(Role::Button);
    in_module.set_label("Fill");
    let mut text = Node::new(Role::Label);
    text.set_label("Just words");
    let nodes = vec![(NodeId(1), window), (NodeId(2), in_window), (NodeId(3), in_module), (NodeId(4), text)];
    let found: Vec<(bool, String)> = shown_controls(&nodes, &["Preferences".to_string()]).into_iter().map(|(k, _, _, l)| (k, l)).collect();
    assert_eq!(found, vec![(true, "Interface size".to_string()), (false, "Fill".to_string())]);
}

#[test]
fn value_changes_count_as_uses() {
    let mut d = Data::new(0);
    d.record("paint", "Size", How::Change, 5);
    assert_eq!(d.places["paint"].used["Size"].changes, 1);
    assert_eq!(d.places["paint"].used["Size"].total(), 1);
}

#[test]
fn the_users_names_count_under_a_generic_name() {
    // Kiln's wording stays; a name Kiln never wrote (a layer called after the user's scene) does not.
    assert_eq!(feature_name(None, "Export counts", "Button").as_deref(), Some("Export counts"));
    assert_eq!(feature_name(None, "Background sky over Zorbleton", "Row").as_deref(), Some("Row (your names)"));
    assert_eq!(feature_name(Some("Layer row"), "Background sky over Zorbleton", "Row").as_deref(), Some("Layer row"));
    assert_eq!(feature_name(None, "42", "Button"), None);
}

#[test]
fn as_one_names_the_group_only_inside_it() {
    let inside = as_one("Layer row", || GROUP.with(|g| g.borrow().last().copied()));
    assert_eq!(inside, Some("Layer row"));
    assert!(GROUP.with(|g| g.borrow().is_empty()));
}
