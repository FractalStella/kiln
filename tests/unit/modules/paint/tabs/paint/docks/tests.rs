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
    assert!(t.edge(Side::Left).is_none());
    assert_eq!(t.edge(Side::Right).unwrap().names(), ["colour", "brushes", "layers", "history", "fill", "effects"]);
    assert!(t.floats.is_empty());
    assert_eq!(t.hidden, ["preview", "navigator", "timelapse"]);
}

#[test]
fn a_saved_layout_loses_the_panels_paint_no_longer_has() {
    let mut t = default_tree();
    t.put("props", Drop::Into("brushes".into()), DOCK_W);
    t.hidden.push("library".into());
    // What Host::load does with a saved tree.
    let known = PANELS.map(|p| p.0);
    assert!(t.forget_unknown(&known));
    assert!(!t.panels().iter().chain(t.hidden.iter()).any(|p| p == "props" || p == "library"));
    assert_eq!(t.panels(), default_tree().panels());
    assert!(!t.forget_unknown(&known));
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
fn laptop_shows_the_same_docks_as_a_wide_window() {
    // Every template's docks show in Laptop's one right column, in the user's own arrangement.
    for w in presets() {
        let view = w.layout.one_column();
        assert!(view.edge(Side::Left).is_none());
        let mut docked = Vec::new();
        for side in [Side::Right, Side::Left, Side::Top, Side::Bottom] {
            if let Some(n) = w.layout.edge(side) {
                docked.extend(n.names());
            }
        }
        assert_eq!(view.edge(Side::Right).map(|n| n.names()).unwrap_or_default(), docked, "{}", w.name);
    }
}
