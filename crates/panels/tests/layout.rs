//! The layout as a value: moving panels in it, putting them back, saving it.
mod module;

use kiln_panels::layout::{Axis, Dock};
use kiln_panels::{Layout, Node, Place, Side};
use module::start;

/// The names in every dock of an edge.
fn docks(layout: &Layout, side: Side) -> Vec<Vec<String>> {
    layout.edges.get(&side).map(|edge| edge.node.docks().iter().map(|dock| dock.tabs.clone()).collect()).unwrap_or_default()
}

fn with(name: &str) -> Place {
    Place::With(name.into())
}

fn beside(names: &[&str], side: Side) -> Place {
    Place::Beside(names.iter().map(|name| name.to_string()).collect(), side)
}

#[test]
fn a_panel_becomes_the_front_tab_of_a_dock() {
    let mut layout = start();
    layout.move_to("sizes", with("layers"));
    assert_eq!(docks(&layout, Side::Left), [["brushes"]]);
    assert_eq!(docks(&layout, Side::Right), [["colour", "swatches"], ["layers", "sizes"]]);
    assert_eq!(layout.dock_of("sizes").and_then(|dock| dock.front()).unwrap(), "sizes");
}

#[test]
fn a_panel_goes_beside_a_dock_at_any_depth() {
    let mut layout = start();
    layout.move_to("sizes", beside(&["layers"], Side::Left));
    layout.move_to("brushes", beside(&["sizes"], Side::Bottom));
    let Node::Split { axis: Axis::Column, parts } = &layout.edges[&Side::Right].node else { panic!("a column") };
    let Node::Split { axis: Axis::Row, parts } = &parts[1].node else { panic!("a row in it") };
    let Node::Split { axis: Axis::Column, parts } = &parts[0].node else { panic!("a column in that") };
    assert_eq!(parts[1].node, Node::dock(["brushes"]));
    assert!(!layout.edges.contains_key(&Side::Left), "the edge it left is gone");
}

#[test]
fn a_column_beside_a_whole_edge_makes_the_edge_wider_once() {
    let mut layout = start();
    layout.move_to("sizes", beside(&["brushes", "sizes"], Side::Right));
    assert_eq!(layout.edges[&Side::Left].size, 520.0);
    // The two columns change places: nothing new comes in.
    layout.move_to("brushes", beside(&["sizes"], Side::Right));
    assert_eq!((layout.at(Side::Left), layout.edges[&Side::Left].size), (vec!["sizes".to_string(), "brushes".into()], 520.0));
}

#[test]
fn a_new_column_at_the_edge_is_the_outer_one() {
    let mut layout = start();
    layout.move_to("frames", Place::Edge(Side::Left, 200.0));
    layout.move_to("layers", Place::Edge(Side::Right, 300.0));
    assert_eq!(layout.at(Side::Left), ["frames", "brushes", "sizes"]);
    assert_eq!(layout.at(Side::Right), ["colour", "swatches", "layers"]);
    assert_eq!((layout.edges[&Side::Left].size, layout.edges[&Side::Right].size), (460.0, 644.0));
}

#[test]
fn a_panel_goes_between_two_docks() {
    let mut layout = start();
    layout.move_to("brushes", Place::Between(vec!["colour".into(), "swatches".into()], vec!["layers".into()]));
    assert_eq!(docks(&layout, Side::Right), [vec!["colour", "swatches"], vec!["brushes"], vec!["layers"]]);
}

#[test]
fn a_panel_moved_to_where_it_is_changes_nothing() {
    let places = [
        ("layers", beside(&["layers"], Side::Left)),
        ("brushes", with("sizes")),
        ("layers", Place::Between(vec!["colour".into(), "swatches".into()], vec!["layers".into()])),
    ];
    for (panel, to) in places {
        let mut layout = start();
        layout.move_to(panel, to.clone());
        assert_eq!(layout, start(), "{panel} to {to:?}");
    }
}

#[test]
fn a_hidden_panel_comes_back_where_it_was() {
    for panel in start().panels() {
        for away in [Layout::hide, Layout::open_window] {
            let mut layout = start();
            layout.put_back(&panel, &[]);
            let was: Vec<_> = Side::ALL.map(|side| docks(&layout, side)).into();
            away(&mut layout, &panel);
            assert!(!layout.is_docked(&panel));
            layout.put_back(&panel, &[]);
            let sorted = |mut all: Vec<Vec<Vec<String>>>| {
                all.iter_mut().flatten().for_each(|tabs| tabs.sort());
                all
            };
            let now = Side::ALL.map(|side| docks(&layout, side)).into();
            assert_eq!(sorted(now), sorted(was), "{panel}");
        }
    }
}

#[test]
fn a_panel_whose_dock_is_gone_comes_back_near_it() {
    let mut layout = start();
    layout.hide("swatches");
    layout.move_to("colour", with("brushes"));
    layout.put_back("swatches", &[]);
    assert!(docks(&layout, Side::Left).concat().contains(&"swatches".into()), "with Colour, wherever that went");
    layout.hide("layers");
    layout.put_back("layers", &[]);
    assert_eq!(docks(&layout, Side::Right), [["layers"]], "the edge is empty: it is made again");
    assert_eq!(layout.edges[&Side::Right].size, 344.0);
}

#[test]
fn a_place_that_is_gone_makes_a_panel_float() {
    let mut layout = start();
    layout.move_to("layers", with("nothing"));
    assert_eq!(layout.floating.len(), 1);
    assert!(layout.is_docked("layers"));
}

#[test]
fn a_saved_layout_comes_back_the_same() {
    let mut layout = start();
    layout.move_to("sizes", beside(&["layers"], Side::Left));
    layout.move_to("frames", Place::Floating([10.0, 20.0, 300.0, 200.0]));
    layout.open_window("colour");
    layout.bring_to_front("layers");
    layout.dock_of("swatches").unwrap().folded = true;
    let text = serde_json::to_string(&layout).unwrap();
    assert_eq!(serde_json::from_str::<Layout>(&text).unwrap(), layout, "{text}");
}

#[test]
fn a_saved_layout_is_made_to_fit_the_panels_of_now() {
    let mut layout =
        Layout::new().edge(Side::Left, 200.0, Node::row([Node::dock(["old", "layers"]), Node::dock(["layers", "colour"]), Node::dock([])]));
    layout.used = vec!["old".into()];
    layout.settle(&start());
    let mut there = layout.panels();
    there.sort();
    assert_eq!(there, ["brushes", "colour", "filter", "frames", "layers", "sizes", "swatches"]);
    assert!(!layout.is_open("filter"), "one that starts hidden stays so");
    assert_eq!(layout.dock_of("swatches").unwrap().tabs, ["colour", "swatches"]);
    assert_eq!(layout.dock_of("colour").and_then(|dock| dock.front()).unwrap(), "colour", "a new tab is not put in front");
    assert!(layout.used.is_empty());
}

#[test]
fn numbers_of_a_file_changed_by_hand_do_no_harm() {
    let text = r#"{"edges": {"left": {"size": -5, "node": {"split": {"axis": "row", "parts": [
        {"share": -1, "node": {"dock": {"tabs": ["layers"], "front": 9}}}, {"share": 0, "node": {"dock": {"tabs": ["colour"]}}}]}}}}}"#;
    let mut layout: Layout = serde_json::from_str(text).unwrap();
    layout.settle(&start());
    let mut test = module::screen(module::SCREEN, module::Module::new());
    test.state_mut().panels.open(Some(layout), None);
    test.run_steps(3);
    module::none_lost(&test.state().panels);
    let place = |name: &str| test.state().panels.place(name).unwrap();
    assert!(place("layers").width() > 180.0 && place("colour").width() > 180.0, "{:?} {:?}", place("layers"), place("colour"));
}

#[test]
fn a_size_that_is_lent_is_given_back() {
    let mut layout = start();
    layout.lend(Side::Bottom, Some(300.0));
    layout.lend(Side::Bottom, Some(280.0));
    assert_eq!(layout.edges[&Side::Bottom].size, 280.0);
    layout.lend(Side::Bottom, None);
    layout.lend(Side::Bottom, None);
    assert_eq!(layout, start());
}

#[test]
fn the_tab_in_front_stays_in_front_when_another_leaves() {
    let mut layout =
        Layout::new().edge(Side::Left, 200.0, Node::Dock(Dock { tabs: ["a", "b", "c"].map(String::from).into(), front: 1, folded: false }));
    layout.hide("a");
    assert_eq!(layout.dock_of("b").and_then(|dock| dock.front()).unwrap(), "b");
    layout.hide("b");
    assert_eq!(layout.dock_of("c").and_then(|dock| dock.front()).unwrap(), "c");
}
