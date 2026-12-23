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

fn targets(t: &Tree) -> Vec<Target> {
    t.layout(area(), 260.0).0
}

/// The rectangle of the group whose first tab is `first`.
fn group(targets: &[Target], first: &str) -> Rect {
    targets.iter().find(|t| matches!(&t.aim, Aim::Group(tabs) if tabs[0] == first)).unwrap().rect
}

fn drop_at(targets: &[Target], p: Pos2) -> Drop {
    aim(area(), targets, p, [260.0, 380.0], [260.0, 260.0, 120.0, 120.0]).0
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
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
    t.move_panel("colour", Drop::beside("preview", Side::Bottom), 260.0);
    assert!(t.floats.is_empty());
    let mut out = Vec::new();
    t.edge(Side::Right).unwrap().panels(&mut out);
    assert_eq!(out, ["layers", "history", "preview", "colour"]);
}

#[test]
fn split_across_the_column_nests_a_row() {
    let mut t = mockup();
    t.move_panel("history", Drop::beside("layers", Side::Right), 260.0);
    let groups = targets(&t);
    let layers = group(&groups, "layers");
    let history = group(&groups, "history");
    assert_eq!(layers.min.y, history.min.y);
    assert!(history.min.x >= layers.max.x - 0.01);
}

#[test]
fn pulling_the_first_tab_beside_its_own_group_splits_it() {
    let mut t = mockup();
    t.move_panel("layers", Drop::Beside(strings(&["layers", "history"]), Side::Top), 260.0);
    let mut out = Vec::new();
    t.edge(Side::Right).unwrap().panels(&mut out);
    assert_eq!(out, ["colour", "layers", "history", "preview"]);
    assert!(matches!(t.group_mut("layers"), Some(Node::Tabs { tabs, .. }) if tabs.len() == 1));
}

#[test]
fn a_lone_panel_dropped_on_itself_stays() {
    let mut t = mockup();
    let before = t.clone();
    t.move_panel("props", Drop::beside("props", Side::Bottom), 260.0);
    t.move_panel("props", Drop::Into("props".into()), 260.0);
    t.move_panel("props", Drop::Between(strings(&["brushes", "library"]), strings(&["props"])), 260.0);
    assert_eq!(t, before);
}

#[test]
fn new_edge_column_goes_outside_and_widens_the_edge() {
    let mut t = mockup();
    t.move_panel("preview", Drop::Edge(Side::Right), 200.0);
    assert_eq!(t.size(Side::Right), 500.0);
    let (groups, work) = t.layout(area(), 260.0);
    let preview = group(&groups, "preview");
    assert_eq!(preview.max.x, 1600.0);
    assert_eq!(work.max.x, 1100.0);
}

#[test]
fn bottom_edge_fits_between_the_columns() {
    let mut t = mockup();
    t.move_panel("history", Drop::Edge(Side::Bottom), 120.0);
    let (groups, work) = t.layout(area(), 260.0);
    let history = group(&groups, "history");
    assert_eq!((history.min.x, history.max.x), (260.0, 1300.0));
    assert_eq!(work.max.y, 780.0);
}

#[test]
fn a_panel_taken_out_goes_back_where_it_was() {
    let mut t = mockup();
    t.put("lone", Drop::Float([10.0, 20.0, 300.0, 200.0]), 0.0);
    for panel in t.panels() {
        let was = t.clone();
        let place = t.place_of(&panel).expect("it is shown");
        t.take(&panel);
        assert_eq!(t.place_of(&panel), None);
        assert!(t.takes(&place), "{panel}: {place:?}");
        t.put(&panel, place, 300.0);
        let (mut now, mut then) = (t.panels(), was.panels());
        now.sort();
        then.sort();
        assert_eq!(now, then);
        // In the same edge (or float) as before.
        for side in Side::ALL {
            let has = |t: &Tree| t.edge(side).is_some_and(|n| n.names().contains(&panel));
            assert_eq!(has(&t), has(&was), "{panel} at {side:?}");
        }
        t = was;
    }
    assert_eq!(t.place_of("lone"), Some(Drop::Float([10.0, 20.0, 300.0, 200.0])));
    assert!(!t.takes(&Drop::Into("gone".into())));
}

/// A module's Show menu can put away a panel that is in a window of its own (`Host::put_away`).
#[test]
fn a_panel_in_its_own_window_has_the_place_it_came_from() {
    let mut t = mockup();
    for panel in t.panels() {
        let was = t.clone();
        let place = t.place_of(&panel).expect("it is shown");
        t.tear(&panel);
        assert_eq!(t.place_of(&panel), Some(place), "{panel}");
        assert!(!t.takes(&Drop::Into(panel.clone())), "{panel} is in no dock");
        assert!(t.shown(&panel) && !t.docked(&panel), "{panel}");
        t = was;
    }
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
    let groups = targets(&t);
    // Over a group only a GAP_M strip at the window edge makes a new edge dock (y 600 is inside "props", below its
    // header); a little further in, and on a group's header (below the seam above it), the drop lands in that group.
    assert_eq!(drop_at(&groups, pos2(5.0, 600.0)), Drop::Edge(Side::Left));
    let props = group(&groups, "props");
    assert_eq!(drop_at(&groups, pos2(20.0, props.min.y + SEAM_REACH + 4.0)), Drop::Into("props".into()));
    let layers = group(&groups, "layers");
    assert_eq!(drop_at(&groups, layers.center()), Drop::Into("layers".into()));
    let near_top = pos2(layers.center().x, layers.min.y + crate::theme::size::HEADER + 4.0);
    assert_eq!(drop_at(&groups, near_top), Drop::Beside(strings(&["layers", "history"]), Side::Top));
    assert!(matches!(drop_at(&groups, pos2(800.0, 450.0)), Drop::Float(_)));
}

#[test]
fn a_drop_on_the_seam_between_two_stacked_docks_goes_between_them() {
    let t = mockup();
    let groups = targets(&t);
    let layers = group(&groups, "layers");
    let seam = pos2(layers.center().x, layers.min.y);
    let (to, preview) = aim(area(), &groups, seam, [260.0, 380.0], [260.0, 260.0, 120.0, 120.0]);
    assert_eq!(to, Drop::Between(strings(&["colour"]), strings(&["layers", "history"])));
    // The preview straddles the seam: neither dock is covered whole.
    let colour = group(&groups, "colour");
    assert!(preview.min.y > colour.min.y && preview.max.y < layers.max.y && preview.contains(seam));
    let mut t = t;
    t.move_panel("brushes", to, 260.0);
    let mut out = Vec::new();
    t.edge(Side::Right).unwrap().panels(&mut out);
    assert_eq!(out, ["colour", "brushes", "layers", "history", "preview"]);
    // Colour and Layers both keep their docks, each a little smaller.
    let Some(Node::Split { kids, .. }) = t.edge(Side::Right) else { panic!() };
    assert_eq!(kids.len(), 4);
    assert!((kids.iter().map(|k| k.0).sum::<f32>() - 1.0).abs() < 1e-4);
    assert!(kids.iter().all(|k| k.0 > 0.1));
}

#[test]
fn seams_work_at_any_depth() {
    let mut t = mockup();
    // Layers and History side by side inside the right column, then a panel dropped in the seam between them.
    t.move_panel("history", Drop::beside("layers", Side::Right), 260.0);
    let groups = targets(&t);
    let (layers, history) = (group(&groups, "layers"), group(&groups, "history"));
    let seam = pos2(history.min.x, layers.center().y);
    let to = drop_at(&groups, seam);
    assert_eq!(to, Drop::Between(strings(&["layers"]), strings(&["history"])));
    t.move_panel("preview", to, 260.0);
    let groups = targets(&t);
    let (l, p, h) = (group(&groups, "layers"), group(&groups, "preview"), group(&groups, "history"));
    assert_eq!((l.min.y, p.min.y), (h.min.y, h.min.y));
    assert!(l.max.x <= p.min.x + 0.01 && p.max.x <= h.min.x + 0.01);
}

#[test]
fn a_drop_by_the_work_area_adds_a_column_to_that_edge() {
    let mut t = mockup();
    let groups = targets(&t);
    let colour = group(&groups, "colour");
    let to = drop_at(&groups, pos2(colour.min.x + 2.0, 450.0));
    assert_eq!(to, Drop::Beside(strings(&["colour", "layers", "history", "preview"]), Side::Left));
    t.move_panel("props", to, 260.0);
    let Some(Node::Split { axis: Axis::Row, kids }) = t.edge(Side::Right) else { panic!() };
    assert_eq!(kids[0].1.names(), ["props"]);
    // The edge grows by a column instead of squeezing the old one.
    assert_eq!(t.size(Side::Right), 600.0);
}

#[test]
fn beside_a_whole_column_goes_at_its_end() {
    let mut t = mockup();
    t.move_panel("props", Drop::Beside(strings(&["colour", "layers", "history", "preview"]), Side::Top), 260.0);
    let Some(Node::Split { axis: Axis::Column, kids }) = t.edge(Side::Right) else { panic!() };
    assert_eq!(kids.len(), 4);
    assert_eq!(kids[0].1.names(), ["props"]);
}

#[test]
fn preview_matches_the_landing_spot() {
    let t = mockup();
    let groups = targets(&t);
    let layers = group(&groups, "layers");
    let below = pos2(layers.center().x, layers.max.y - SEAM_REACH - 10.0);
    let (to, half) = aim(area(), &groups, below, [260.0, 380.0], [260.0, 260.0, 120.0, 120.0]);
    assert_eq!(to, Drop::Beside(strings(&["layers", "history"]), Side::Bottom));
    assert_eq!(half.min.y, layers.center().y);
    let (to, strip) = aim(area(), &groups, pos2(5.0, 700.0), [240.0, 380.0], [240.0, 240.0, 120.0, 120.0]);
    assert_eq!(to, Drop::Edge(Side::Left));
    assert_eq!(strip.width(), 240.0);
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
    t.move_panel("colour", Drop::beside("preview", Side::Bottom), 260.0);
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
    for (p, to) in together(&whole, Drop::beside("colour", Side::Top)) {
        t.move_panel(&p, to, 300.0);
    }
    assert!(t.floats.is_empty());
    let Some(Node::Tabs { tabs, .. }) = t.group_mut("navigator") else { panic!() };
    assert_eq!(tabs, &["navigator", "timelapse"]);
    assert!(together(&[], Drop::Edge(Side::Left)).is_empty());
}

#[test]
fn a_drop_on_a_tab_bar_at_the_window_edge_adds_a_tab() {
    let t = mockup();
    let groups = targets(&t);
    let colour = group(&groups, "colour");
    // The top group's tab bar touches the window's top edge, and its right side the right edge.
    assert_eq!(drop_at(&groups, pos2(colour.center().x, colour.min.y + 6.0)), Drop::Into("colour".into()));
    let inside_right = pos2(colour.max.x - 20.0, colour.center().y);
    assert!(!matches!(drop_at(&groups, inside_right), Drop::Edge(_)));
    assert_eq!(drop_at(&groups, pos2(colour.max.x - 2.0, colour.center().y)), Drop::Edge(Side::Right));
}

#[test]
fn a_float_over_a_dock_takes_the_drop() {
    let t = mockup();
    let mut groups = targets(&t);
    let layers = group(&groups, "layers");
    // Floats are listed after the docks, as the host draws them.
    groups.push(Target { rect: layers, aim: Aim::Group(strings(&["navigator"])) });
    assert_eq!(drop_at(&groups, layers.center()), Drop::Into("navigator".into()));
}

#[test]
fn a_float_is_kept_inside_the_screen_with_its_grip_reachable() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 700.0));
    let mut f = Float { node: Node::tabs(&["navigator"]), rect: [1500.0, 600.0, 300.0, 900.0] };
    f.fit(screen, vec2(200.0, 112.0));
    assert_eq!(f.rect, [900.0, 0.0, 300.0, 700.0]);
    let mut tiny = Float { node: Node::tabs(&["navigator"]), rect: [-50.0, 10.0, 20.0, 20.0] };
    tiny.fit(screen, vec2(200.0, 112.0));
    assert_eq!(tiny.rect, [0.0, 10.0, 200.0, 112.0]);
}

#[test]
fn a_split_left_with_one_child_joins_a_parent_going_the_same_way() {
    // Row[Column[B, Row[C, D]], A] minus B is one row of three columns, not a row inside a row.
    let mut t = Tree::default();
    let inner = Node::split(Axis::Column, vec![Node::tabs(&["b"]), Node::split(Axis::Row, vec![Node::tabs(&["c"]), Node::tabs(&["d"])])]);
    t.set_edge(Side::Right, Node::split(Axis::Row, vec![inner, Node::tabs(&["a"])]), 600.0);
    t.hide("b");
    let Some(Node::Split { axis: Axis::Row, kids }) = t.edge(Side::Right) else { panic!() };
    assert_eq!(kids.len(), 3);
    assert_eq!(t.edge(Side::Right).unwrap().across(Side::Right), 3.0);
    assert!((kids.iter().map(|k| k.0).sum::<f32>() - 1.0).abs() < 1e-4);
}

fn slot(share: f32, least: f32) -> Slot {
    Slot { share, least, fixed: None }
}

#[test]
fn room_is_shared_by_the_shares_when_every_child_has_enough() {
    let lens = share_out(300.0, &[slot(1.0, 50.0), slot(2.0, 50.0)]);
    assert_eq!(lens, vec![100.0, 200.0]);
}

#[test]
fn a_child_never_drops_below_its_least_and_takes_the_room_from_the_others() {
    // The first would get 60 of 300, but needs 120: the second keeps what is left.
    let lens = share_out(300.0, &[slot(1.0, 120.0), slot(4.0, 50.0)]);
    assert_eq!(lens, vec![120.0, 180.0]);
}

#[test]
fn a_folded_child_keeps_its_header_and_the_rest_share_the_remainder() {
    let lens = share_out(300.0, &[Slot { share: 1.0, least: 0.0, fixed: Some(30.0) }, slot(1.0, 50.0), slot(1.0, 50.0)]);
    assert_eq!(lens, vec![30.0, 135.0, 135.0]);
}

#[test]
fn when_the_leasts_do_not_fit_the_free_children_shrink_together() {
    let lens = share_out(100.0, &[slot(1.0, 80.0), slot(1.0, 80.0)]);
    assert_eq!(lens, vec![50.0, 50.0]);
    assert!((lens.iter().sum::<f32>() - 100.0).abs() < 1e-3);
}

#[test]
fn a_node_needs_the_header_and_its_tallest_panel_and_a_column_adds_its_children() {
    let body = |p: &str| if p == "layers" { 200.0 } else { 40.0 };
    let one = Node::tabs(&["colour", "layers"]);
    assert_eq!(one.least(Axis::Column, 100.0, &body), super::super::open_height(200.0));
    let col = Node::split(Axis::Column, vec![Node::tabs(&["colour"]), Node::tabs(&["layers"])]);
    assert_eq!(col.least(Axis::Column, 100.0, &body), super::super::open_height(40.0) + super::super::open_height(200.0));
    // Across a column the widest child counts, not the sum.
    assert_eq!(col.least(Axis::Row, 100.0, &body), 100.0);
    let folded = Node::Tabs { tabs: vec!["layers".into()], active: 0, folded: true };
    assert_eq!(folded.least(Axis::Column, 100.0, &body), super::super::folded_height());
}

#[test]
fn docks_fold_whole_when_a_column_is_too_short_for_all() {
    // (room, the children to keep open first) -> which are folded.
    let folded = |room: f32, order: &[usize]| {
        let mut slots = [slot(0.5, 300.0), slot(0.2, 200.0), slot(0.3, 250.0)];
        fold_to_fit(room, &mut slots, 30.0, order);
        slots.map(|s| s.fixed.is_some())
    };
    assert_eq!(folded(750.0, &[0, 2, 1]), [false, false, false]);
    assert_eq!(folded(600.0, &[0, 2, 1]), [false, true, false]);
    // 300 + 250 + 30 does not fit, 300 + 200 + 30 does: the last one opens instead.
    assert_eq!(folded(540.0, &[0, 2, 1]), [false, false, true]);
    // The one used last stays open whatever the room.
    assert_eq!(folded(300.0, &[1, 0, 2]), [true, false, true]);
}

#[test]
fn docks_give_way_before_one_folds() {
    let after = |room: f32| {
        let mut slots = [slot(0.4, 300.0), slot(0.2, 200.0), Slot { fixed: Some(30.0), ..slot(0.4, 250.0) }];
        squeeze(room, &mut slots, &[220.0, 260.0, 100.0]);
        slots.map(|s| s.least)
    };
    assert_eq!(after(530.0), [300.0, 200.0, 250.0], "all fit: nothing gives way");
    assert_eq!(after(500.0), [220.0, 200.0, 250.0], "a tight size is never more than the least, a folded dock stays");
}

#[test]
fn a_dock_the_user_folded_keeps_its_header_and_the_others_get_its_room() {
    let mut slots = [slot(0.5, 300.0), Slot { fixed: Some(30.0), ..slot(0.2, 30.0) }, slot(0.3, 250.0)];
    fold_to_fit(580.0, &mut slots, 30.0, &[0, 2]);
    assert_eq!(slots.map(|s| s.fixed), [None, Some(30.0), None]);
}

#[test]
fn the_tightest_column_is_its_tallest_dock_and_the_headers_of_the_rest() {
    let body = |p: &str| if p == "layers" { 200.0 } else { 40.0 };
    let col = Node::split(Axis::Column, vec![Node::tabs(&["colour"]), Node::tabs(&["layers"])]);
    let least = super::super::open_height(200.0) + super::super::folded_height();
    assert_eq!(col.tightest(&body), least);
    let row = Node::split(Axis::Row, vec![Node::tabs(&["colour"]), col]);
    assert_eq!(row.tightest(&body), least);
}

#[test]
fn a_panel_from_a_window_of_its_own_goes_back_where_it_was() {
    // A tab of a group, a dock below another, a first dock and a whole edge.
    for panel in ["library", "preview", "colour", "props"] {
        let mut t = mockup();
        let before: Vec<Vec<String>> = Side::ALL.iter().map(|s| t.edge(*s).map(|n| n.names()).unwrap_or_default()).collect();
        t.tear(panel);
        assert!(t.shown(panel) && t.fronts().contains(&panel.to_string()));
        assert!(!t.edges.iter().flatten().any(|n| n.has(panel)));
        t.untear(panel, |_| 260.0);
        assert!(t.windows.is_empty());
        let after: Vec<Vec<String>> = Side::ALL.iter().map(|s| t.edge(*s).map(|n| n.names()).unwrap_or_default()).collect();
        assert_eq!(after, before, "{panel}");
    }
    // The only dock of an edge, and a float.
    let mut t = Tree::default();
    t.set_edge(Side::Bottom, Node::tabs(&["log"]), 120.0);
    t.put("notes", Drop::Float([50.0, 60.0, 260.0, 380.0]), 260.0);
    // A width the user chose, not the 260 a new column gets.
    let mut alone = t.clone();
    alone.sizes[Side::Bottom.index()] = 190.0;
    alone.tear("log");
    alone.untear("log", |_| 260.0);
    assert_eq!(alone.size(Side::Bottom), 190.0);
    for (panel, back) in [("log", Drop::Edge(Side::Bottom)), ("notes", Drop::Float([50.0, 60.0, 260.0, 380.0]))] {
        t.tear(panel);
        assert_eq!(t.windows.last().unwrap().back, [back]);
    }
    // Its neighbours may leave too: it still goes back to its edge, wherever the others went.
    let mut t = Tree::default();
    t.set_edge(Side::Bottom, Node::tabs(&["files", "animate", "log"]), 120.0);
    for panel in ["files", "animate", "log"] {
        t.tear(panel);
    }
    t.untear("animate", |_| 120.0);
    t.untear("files", |_| 120.0);
    t.hide("log");
    assert!(t.floats.is_empty() && t.windows.is_empty());
    assert_eq!(t.edge(Side::Bottom).unwrap().names(), ["animate", "files"]);
}

#[test]
fn an_edge_gets_its_own_size_back_after_a_restart_too() {
    let mut t = mockup();
    let own = t.sizes;
    assert!(!t.lend(Side::Right, None));
    assert!(t.lend(Side::Right, Some(900.0)));
    assert!(!t.lend(Side::Right, Some(900.0)), "a second call must not take the lent size for its own");
    assert_eq!(t.size(Side::Right), 900.0);
    let mut t: Tree = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert!(t.lend(Side::Right, None));
    assert_eq!(t.sizes, own);
}

#[test]
fn a_layout_saved_before_windows_existed_still_loads() {
    let mut old = serde_json::to_value(mockup()).unwrap();
    for field in ["windows", "lent"] {
        old.as_object_mut().unwrap().remove(field);
    }
    assert_eq!(serde_json::from_value::<Tree>(old).unwrap(), mockup());
}
