use super::*;

fn all_panels() -> Vec<String> {
    let mut v: Vec<String> = PANELS.iter().map(|p| p.0.to_string()).collect();
    v.sort();
    v
}

#[test]
fn every_preset_places_every_panel_once() {
    for w in presets() {
        let mut names = w.layout.panels();
        names.extend(w.layout.hidden.iter().cloned());
        names.sort();
        assert_eq!(names, all_panels(), "{}", w.name);
    }
}

#[test]
fn families_cover_every_panel_once() {
    let mut names: Vec<String> = FAMILIES.iter().flat_map(|f| f.iter().map(|p| p.to_string())).collect();
    names.sort();
    assert_eq!(names, all_panels());
}

#[test]
fn the_default_is_the_mockup() {
    let t = default_tree();
    assert_eq!(t.edge(Side::Left).unwrap().names(), ["brushes", "library", "props"]);
    assert_eq!(t.edge(Side::Right).unwrap().names()[0], "colour");
    assert!(t.floats.is_empty() && t.hidden.is_empty());
}

#[test]
fn a_hidden_panel_comes_back_beside_its_family() {
    let mut t = default_tree();
    t.hide("history");
    bring_back(&mut t, "history");
    let Some(Node::Tabs { tabs, .. }) = t.group_mut("layers") else { panic!() };
    assert!(tabs.contains(&"history".to_string()));
}

#[test]
fn a_hidden_family_comes_back_on_the_right() {
    let mut t = presets().into_iter().find(|w| w.name == "Review").unwrap().layout;
    bring_back(&mut t, "colour");
    assert!(t.edge(Side::Right).unwrap().names().contains(&"colour".to_string()));
}

#[test]
fn laptop_upper_dock_holds_colour_brushes_and_tool_properties() {
    let view = default_tree().laptop_view(&LAPTOP_UPPER);
    let Some(Node::Split { kids, .. }) = view.edge(Side::Right) else { panic!() };
    assert_eq!(kids.len(), 2);
    assert!(kids[0].1.names().iter().all(|p| LAPTOP_UPPER.contains(&p.as_str())));
    assert!(kids[1].1.names().iter().all(|p| !LAPTOP_UPPER.contains(&p.as_str())));
    assert!(view.edge(Side::Left).is_none());
}
