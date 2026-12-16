use super::*;

/// Paint's mockup layout: Brushes over Brush settings on the left; Colour, Layers and Preview stacked on the right.
fn mockup() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Left, Node::split(Axis::Column, vec![Node::tabs(&["brushes", "library"]), Node::tabs(&["props"])]), 260.0);
    t.set_edge(
        Side::Right,
        Node::split(Axis::Column, vec![Node::tabs(&["colour"]), Node::tabs(&["layers", "history"]), Node::tabs(&["preview"])]),
        300.0,
    );
    t
}

fn area() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0))
}

#[test]
fn every_panel_once() {
    let t = mockup();
    assert_eq!(t.panels(), ["brushes", "library", "props", "colour", "layers", "history", "preview"]);
}

#[test]
fn dropping_into_a_group_adds_a_tab_in_front() {
    let mut t = mockup();
    t.move_panel("colour", Drop::Into("layers".into()), 260.0);
    let Some(Node::Tabs { tabs, active, .. }) = t.group_mut("layers") else { panic!() };
    assert_eq!(tabs, &["layers", "history", "colour"]);
    assert_eq!(*active, 2);
    // Colour's old dock is gone and the right column is now two docks.
    let Some(Node::Split { kids, .. }) = t.edge(Side::Right) else { panic!() };
    assert_eq!(kids.len(), 2);
    assert!((kids.iter().map(|k| k.0).sum::<f32>() - 1.0).abs() < 1e-4);
}

#[test]
fn a_dock_returns_where_it_is_dropped_not_to_its_old_slot() {
    let mut t = mockup();
    t.move_panel("colour", Drop::Float([400.0, 200.0, 260.0, 380.0]), 260.0);
    assert_eq!(t.floats.len(), 1);
    t.move_panel("colour", Drop::Beside("preview".into(), Side::Bottom), 260.0);
    assert!(t.floats.is_empty());
    let mut out = Vec::new();
    t.edge(Side::Right).unwrap().panels(&mut out);
    assert_eq!(out, ["layers", "history", "preview", "colour"]);
}

#[test]
fn split_across_the_column_nests_a_row() {
    let mut t = mockup();
    t.move_panel("history", Drop::Beside("layers".into(), Side::Right), 260.0);
    let (groups, _) = t.layout(area());
    let layers = groups.iter().find(|g| g.0 == "layers").unwrap().1;
    let history = groups.iter().find(|g| g.0 == "history").unwrap().1;
    assert_eq!(layers.min.y, history.min.y);
    assert!(history.min.x >= layers.max.x - 0.01);
}

#[test]
fn pulling_the_first_tab_beside_its_own_group_splits_it() {
    let mut t = mockup();
    t.move_panel("layers", Drop::Beside("layers".into(), Side::Top), 260.0);
    let mut out = Vec::new();
    t.edge(Side::Right).unwrap().panels(&mut out);
    assert_eq!(out, ["colour", "layers", "history", "preview"]);
    assert!(matches!(t.group_mut("layers"), Some(Node::Tabs { tabs, .. }) if tabs.len() == 1));
}

#[test]
fn a_lone_panel_dropped_on_itself_stays() {
    let mut t = mockup();
    let before = t.clone();
    t.move_panel("props", Drop::Beside("props".into(), Side::Bottom), 260.0);
    t.move_panel("props", Drop::Into("props".into()), 260.0);
    assert_eq!(t, before);
}

#[test]
fn new_edge_column_goes_outside_and_widens_the_edge() {
    let mut t = mockup();
    t.move_panel("preview", Drop::Edge(Side::Right), 200.0);
    assert_eq!(t.size(Side::Right), 500.0);
    let (groups, work) = t.layout(area());
    let preview = groups.iter().find(|g| g.0 == "preview").unwrap().1;
    assert_eq!(preview.max.x, 1600.0);
    assert_eq!(work.max.x, 1100.0);
}

#[test]
fn bottom_edge_fits_between_the_columns() {
    let mut t = mockup();
    t.move_panel("history", Drop::Edge(Side::Bottom), 120.0);
    let (groups, work) = t.layout(area());
    let history = groups.iter().find(|g| g.0 == "history").unwrap().1;
    assert_eq!((history.min.x, history.max.x), (260.0, 1300.0));
    assert_eq!(work.max.y, 780.0);
}

#[test]
fn emptied_edges_and_floats_disappear() {
    let mut t = mockup();
    for p in ["brushes", "library", "props"] {
        t.hide(p);
    }
    assert!(t.edge(Side::Left).is_none());
    assert_eq!(t.size(Side::Left), 0.0);
    assert_eq!(t.hidden, ["brushes", "library", "props"]);
    t.move_panel("brushes", Drop::Edge(Side::Left), 240.0);
    assert!(t.shown("brushes") && !t.hidden.contains(&"brushes".to_string()));
}

#[test]
fn drop_zones_edge_then_split_then_tab_then_float() {
    let t = mockup();
    let (groups, _) = t.layout(area());
    assert_eq!(drop_at(area(), &groups, pos2(5.0, 450.0), [260.0, 380.0]), Drop::Edge(Side::Left));
    let layers = groups.iter().find(|g| g.0 == "layers").unwrap().1;
    assert_eq!(drop_at(area(), &groups, layers.center(), [260.0, 380.0]), Drop::Into("layers".into()));
    let near_top = pos2(layers.center().x, layers.min.y + 4.0);
    assert_eq!(drop_at(area(), &groups, near_top, [260.0, 380.0]), Drop::Beside("layers".into(), Side::Top));
    assert!(matches!(drop_at(area(), &groups, pos2(800.0, 450.0), [260.0, 380.0]), Drop::Float(_)));
}

#[test]
fn preview_matches_the_landing_spot() {
    let t = mockup();
    let (groups, _) = t.layout(area());
    let layers = groups.iter().find(|g| g.0 == "layers").unwrap().1;
    let half = preview(area(), &groups, &Drop::Beside("layers".into(), Side::Bottom), 260.0).unwrap();
    assert_eq!(half.min.y, layers.center().y);
    assert_eq!(preview(area(), &groups, &Drop::Edge(Side::Left), 240.0).unwrap().width(), 240.0);
}

#[test]
fn round_trips_through_serde() {
    let t = mockup();
    let s = serde_json::to_string(&t).unwrap();
    assert_eq!(serde_json::from_str::<Tree>(&s).unwrap(), t);
}

#[test]
fn a_drop_beside_a_float_splits_the_float_and_keeps_both() {
    let mut t = mockup();
    t.move_panel("preview", Drop::Float([100.0, 100.0, 260.0, 380.0]), 260.0);
    t.move_panel("colour", Drop::Beside("preview".into(), Side::Bottom), 260.0);
    assert_eq!(t.floats.len(), 1);
    assert!(matches!(t.floats[0].node, Node::Split { axis: Axis::Column, .. }));
    assert_eq!(t.floats[0].node.names(), ["preview", "colour"]);
    assert!(t.shown("colour") && t.shown("preview"));
}

#[test]
fn panels_a_module_no_longer_has_are_dropped_from_a_saved_tree() {
    // An older layout with Swatches and Sliders tabs beside Colour, and a hidden Swatches copy.
    let mut t = mockup();
    t.move_panel("swatches", Drop::Into("colour".into()), 300.0);
    t.floats.push(Float { node: Node::tabs(&["sliders"]), rect: [0.0, 0.0, 300.0, 200.0] });
    t.hidden.push("old".into());
    let known = ["brushes", "library", "props", "colour", "layers", "history", "preview"];
    assert!(t.forget_unknown(&known));
    assert_eq!(t.panels(), ["brushes", "library", "props", "colour", "layers", "history", "preview"]);
    assert!(t.floats.is_empty() && t.hidden.is_empty());
    assert!(!t.forget_unknown(&known));
}

#[test]
fn a_whole_float_docks_as_tabs_of_one_group() {
    let mut t = mockup();
    t.floats.push(Float { node: Node::split(Axis::Column, vec![Node::tabs(&["navigator"]), Node::tabs(&["timelapse"])]), rect: [0.0; 4] });
    let whole = t.floats[0].node.names();
    for (p, to) in together(&whole, Drop::Beside("colour".into(), Side::Top)) {
        t.move_panel(&p, to, 300.0);
    }
    assert!(t.floats.is_empty());
    let Some(Node::Tabs { tabs, .. }) = t.group_mut("navigator") else { panic!() };
    assert_eq!(tabs, &["navigator", "timelapse"]);
    assert!(together(&[], Drop::Edge(Side::Left)).is_empty());
}
