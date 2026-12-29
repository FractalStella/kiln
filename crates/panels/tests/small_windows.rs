//! What shows when there is little room, and that nothing is cut or on something else at any size.
mod module;

use egui::{Key, Vec2, vec2};
use kiln_look::Density;
use kiln_panels::{Fit, Layout, Node, Panels, Room, Side};
use module::common::seen;
use module::*;

fn width(test: &Test, name: &str) -> f32 {
    test.state().panels.place(name).unwrap().width()
}

fn sized(size: Vec2) -> Test {
    screen(size, Module::new())
}

/// Whether what is in a panel is drawn.
fn in_sight(test: &Test, name: &str) -> bool {
    test.state().panels.in_sight(name)
}

#[test]
fn panels_get_narrower_then_become_icons_the_left_ones_first() {
    let wide = sized(vec2(1700.0, 800.0));
    assert_eq!((width(&wide, "brushes"), width(&wide, "colour")), (258.0, 342.0), "as wide as they were made, with a line beside them");
    let less = sized(vec2(1300.0, 800.0));
    assert!(width(&less, "brushes") < 258.0 && width(&less, "colour") < 342.0);
    let icon = |test: &Test, name: &str| width(test, name) == 30.0;
    let small = sized(vec2(1000.0, 800.0));
    assert!(icon(&small, "brushes") && !icon(&small, "colour"));
    let smaller = sized(vec2(600.0, 800.0));
    assert!(icon(&smaller, "brushes") && icon(&smaller, "colour") && icon(&smaller, "frames"));
    assert_eq!(small.state().panels.layout(), wide.state().panels.layout(), "the layout is not changed by the window");
}

#[test]
fn the_setting_decides_over_the_window() {
    let mut test = sized(vec2(600.0, 800.0));
    Fit::Docks.apply(&test.ctx);
    test.run_steps(2);
    assert!(width(&test, "brushes") >= 198.0 && width(&test, "colour") >= 254.0);
    let mut test = sized(vec2(1900.0, 1000.0));
    Fit::Strips.apply(&test.ctx);
    test.run_steps(2);
    assert_eq!((width(&test, "brushes"), width(&test, "frames")), (30.0, 30.0));
}

#[test]
fn the_work_keeps_its_share() {
    for x in (300..2000).step_by(50) {
        let test = sized(vec2(x as f32, 900.0));
        let work = test.state().drawn.work.0.width();
        // The screen of a test has a border of 8.
        assert!(work >= (x - 16) as f32 * 0.6 - 1.0 || width(&test, "colour") == 30.0, "{work} of {x}");
    }
    let panels = Panels::new(LIST, start()).work_share(0.3);
    let test = screen(vec2(800.0, 800.0), Module::with(panels));
    assert!(width(&test, "brushes") > 100.0, "a module can give its panels more");
}

/// Four docks under each other at the right.
fn column() -> Module {
    let docks = ["brushes", "colour", "layers", "frames"].map(|panel| Node::dock([panel]));
    Module::with(Panels::new(LIST, Layout::new().edge(Side::Right, 344.0, Node::column(docks))))
}

#[test]
fn in_a_short_window_the_panels_used_longest_ago_fold() {
    let open = |test: &Test| ["brushes", "colour", "layers", "frames"].map(|name| in_sight(test, name));
    assert_eq!(open(&screen(vec2(1400.0, 900.0), column())), [true; 4]);
    let mut test = screen(vec2(1400.0, 330.0), column());
    let before = open(&test);
    assert!(before.contains(&false) && before.contains(&true), "{before:?}");
    // Its header opens it, and it was used last from then on.
    for name in ["Frames", "Brushes", "Layers", "Colour"] {
        let at = tab(&test, name).unwrap().center();
        click(&mut test, at);
        assert!(in_sight(&test, &name.to_lowercase()), "{name}: {:?}", open(&test));
    }
    assert!(test.state().panels.layout().edges[&Side::Right].node.docks().iter().all(|dock| !dock.folded), "only for want of room");
    test.set_size(vec2(1400.0, 900.0));
    test.run_steps(3);
    assert_eq!(open(&test), [true; 4], "they open again with the room");
}

#[test]
fn a_column_too_short_for_one_open_panel_becomes_icons() {
    let test = screen(vec2(1400.0, 190.0), column());
    assert_eq!(width(&test, "layers"), 30.0);
}

#[test]
fn a_row_folds_in_a_short_window_and_opens_when_asked() {
    let mut test =
        screen(vec2(1800.0, 240.0), Module::with(Panels::new(LIST, Layout::new().edge(Side::Bottom, 120.0, Node::dock(["frames"])))));
    assert!(!in_sight(&test, "frames"));
    let at = tab(&test, "Frames").unwrap().center();
    click(&mut test, at);
    assert!(in_sight(&test, "frames"));
    click(&mut test, egui::pos2(900.0, 40.0));
    assert!(in_sight(&test, "frames"), "it stays while the work is used");
}

#[test]
fn a_strip_with_no_room_for_all_its_icons_has_two_columns() {
    let test = screen(vec2(500.0, 120.0), Module::new());
    let places: Vec<_> = ["colour", "swatches", "layers", "frames"].map(|name| test.state().panels.place(name).unwrap()).into();
    assert!(places.iter().all(|icon| icon.bottom() <= 120.0 && icon.right() <= 500.0), "{places:?}");
}

#[test]
fn the_tab_key_hides_every_panel_and_shows_them_again() {
    let mut test = sized(SCREEN);
    let work = test.state().drawn.work.0;
    key(&mut test, Key::Tab);
    assert!(test.state().drawn.panels.is_empty());
    assert!(test.state().drawn.work.0.width() > work.width());
    key(&mut test, Key::Tab);
    assert_eq!(test.state().drawn.work.0, work);
}

#[test]
fn a_side_goes_out_of_sight_and_keeps_its_panels() {
    let mut test = sized(SCREEN);
    let before = test.state().panels.layout().clone();
    test.state_mut().panels.show_side(Side::Right, false);
    test.run_steps(2);
    assert!(!in_sight(&test, "layers") && in_sight(&test, "brushes"));
    test.state_mut().panels.show_side(Side::Right, true);
    test.run_steps(2);
    assert!(in_sight(&test, "layers"));
    assert_eq!(*test.state().panels.layout(), before);
}

#[test]
fn a_module_says_how_wide_its_panels_start_and_go() {
    let mut test = screen(vec2(1900.0, 900.0), Module::with(Panels::new(LIST, start()).left(Room::NARROW).row(Room::MEDIUM)));
    assert_eq!(width(&test, "brushes"), 258.0);
    let edge = test.state().panels.place("brushes").unwrap().right_center() + vec2(1.0, 0.0);
    drag(&mut test, edge, edge + vec2(300.0, 0.0), "brushes");
    button(&mut test, edge, false);
    assert_eq!(test.state().panels.layout().edges[&Side::Left].size, Room::NARROW.most);
}

/// No text is cut off or on another one, at any size of the window and in the three densities.
#[test]
fn nothing_is_cut_or_on_something_else_at_any_size() {
    for density in [Density::Compact, Density::Comfortable, Density::Large] {
        for size in
            [vec2(320.0, 240.0), vec2(500.0, 900.0), vec2(800.0, 300.0), vec2(1024.0, 700.0), vec2(1500.0, 500.0), vec2(2560.0, 1400.0)]
        {
            for fit in Fit::ALL {
                let mut test = sized(size);
                density.apply(&test.ctx);
                fit.apply(&test.ctx);
                test.run_steps(4);
                let out = test.output();
                let wrong = [seen::overlaps(out), seen::cut_off(out)].concat();
                assert!(wrong.is_empty(), "{density:?} {size:?} {fit:?}: {wrong:#?}");
            }
        }
    }
}
