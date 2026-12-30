use super::*;

/// The pop-outs and Filter are left out: a tool bar button or an open filter shows them.
fn all_panels() -> Vec<String> {
    let popouts = [drops::BRUSH, drops::SYMMETRY, adjust_panel::PANEL, letters::TEXT, letters::PANELS];
    let mut v: Vec<String> = PANELS.iter().map(|p| p.0.to_string()).filter(|p| !popouts.contains(&p.as_str())).collect();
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
    let right = ["colour", "palettes", "gradient", "layers", "brushes", "history", "navigator", "timelapse", "fill", "effects"];
    assert_eq!(t.edge(Side::Right).unwrap().names(), right);
    let Some(Node::Split { kids, .. }) = t.edge(Side::Right) else { panic!("one column") };
    assert_eq!(kids.len(), 2, "two docks");
    assert!(t.floats.is_empty());
    assert_eq!(t.hidden, ["preview", "quick", "frames"]);
}

#[test]
fn a_saved_layout_loses_the_panels_paint_no_longer_has() {
    let mut t = default_tree();
    t.put("props", crate::ui::dock::tree::Drop::Into("brushes".into()), crate::theme::size::DOCK_TOOLS.default);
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
fn brushes_hidden_and_shown_are_a_tab_of_the_lower_dock_again() {
    let mut t = default_tree();
    t.hide("brushes");
    bring_back(&mut t, "brushes");
    assert!(tabs_of(&mut t, "layers").contains(&"brushes".to_string()));
}

#[test]
fn a_hidden_family_comes_back_on_the_right() {
    let mut t = presets().into_iter().find(|w| w.name == "Review").unwrap().layout;
    bring_back(&mut t, "colour");
    assert!(t.edge(Side::Right).unwrap().names().contains(&"colour".to_string()));
}

/// The default layout as an older Kiln kept it: no Palettes or Gradients, the Navigator hidden with the preview.
fn old_tree() -> Tree {
    let mut t = default_tree();
    for p in ["palettes", "gradient", "navigator"] {
        t.take(p);
    }
    t.hidden.push("navigator".into());
    t
}

fn tabs_of(t: &mut Tree, panel: &str) -> Vec<String> {
    let Some(Node::Tabs { tabs, .. }) = t.group_mut(panel) else { panic!("{panel} is not docked") };
    tabs.clone()
}

#[test]
fn an_old_layout_gets_the_new_tabs_once() {
    let mut t = old_tree();
    assert!(settle_new_panels(&mut t));
    assert_eq!(tabs_of(&mut t, "colour"), ["colour", "palettes", "gradient"]);
    assert_eq!(tabs_of(&mut t, "layers"), LOWER_TABS);
    assert_eq!(t.fronts(), default_tree().fronts(), "the tabs in front stay in front");
    assert!(!settle_new_panels(&mut t));
    // Hidden or moved by the user afterwards, they stay so.
    t.hide("navigator");
    assert!(!settle_new_panels(&mut t));
    assert!(!t.shown("navigator"));
}

#[test]
fn an_old_layout_with_colour_hidden_hides_the_new_tabs_with_it() {
    let mut t = old_tree();
    t.hide("colour");
    assert!(settle_new_panels(&mut t));
    assert!(!t.shown("palettes") && !t.shown("gradient"));
    assert!(t.hidden.iter().any(|p| p == "palettes") && t.hidden.iter().any(|p| p == "gradient"));
}

#[test]
fn a_gradient_pinned_in_an_old_layout_stays_where_it_is() {
    let mut t = old_tree();
    t.put("gradient", crate::ui::dock::tree::Drop::Float([1.0, 2.0, 200.0, 200.0]), crate::theme::size::DOCK_TOOLS.default);
    assert!(settle_new_panels(&mut t));
    assert_eq!(t.floats.len(), 1);
    assert_eq!(tabs_of(&mut t, "colour"), ["colour", "palettes"]);
}

#[test]
fn no_template_shows_the_frames() {
    assert_eq!(FAMILIES[FRAMES], [super::super::frames_ui::PANEL]);
    for w in presets() {
        assert!(!w.layout.shown(super::super::frames_ui::PANEL), "{}", w.name);
    }
}

#[test]
fn the_frames_open_along_the_bottom() {
    let mut t = default_tree();
    bring_back(&mut t, super::super::frames_ui::PANEL);
    assert_eq!(t.edge(Side::Bottom).unwrap().names(), ["frames"]);
}

#[test]
fn six_brushes_and_four_layers_show_at_1600_by_900() {
    use crate::theme::size;
    use crate::ui::dock::open_height;
    use crate::ui::dock::tree::{Slot, share_out};
    let Some(Node::Split { kids, .. }) = default_tree().edge(Side::Right).cloned() else { panic!("one column") };
    // What the top bar, the tool bar and the status bar leave of the window.
    let room = 900.0 - size::TOP_BAR - size::BAR - size::STATUS;
    // The lower dock is as tall as its tallest tab needs.
    let lower = brushes_body(LEAST_BRUSH_ROWS).max(layers_body(LEAST_LIST_ROWS));
    let least = [super::super::colour_panel::least_body(), lower];
    let slots: Vec<Slot> =
        kids.iter().zip(least).map(|((share, _), body)| Slot { share: *share, least: open_height(body), fixed: None }).collect();
    assert!(least.iter().map(|b| open_height(*b)).sum::<f32>() <= room, "no dock folds");
    let tall = share_out(room, &slots);
    assert!(tall[0] >= open_height(least[0]), "the wheel, the colour row and a palette row show whole: {tall:?}");
    assert!(tall[1] >= open_height(brushes_body(6.0)), "six brushes: {tall:?}");
    assert!(tall[1] >= open_height(layers_body(4.0)), "four layers: {tall:?}");
}

#[test]
fn no_dock_folds_at_1024_by_700() {
    use crate::theme::size;
    use crate::ui::dock::open_height;
    // The seams between the bars take two points.
    let room = 700.0 - size::TOP_BAR - size::BAR - size::STATUS - 2.0;
    let lower = brushes_body(TIGHT_BRUSH_ROWS).max(layers_body(LEAST_LIST_ROWS));
    let tight = [super::super::colour_panel::tight_body(), lower];
    let tall = tight.iter().map(|b| open_height(*b)).sum::<f32>();
    assert!(tall <= room, "{tall} in {room}");
}
