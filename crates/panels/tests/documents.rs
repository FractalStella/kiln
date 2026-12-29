//! The tabs of what is open in a module.
#[path = "../../controls/tests/common/mod.rs"]
mod common;

use common::harness;
use egui::{Event, PointerButton, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_controls::Button;
use kiln_controls::menu::Item;
use kiln_look::Icon;
use kiln_panels::documents::{Asked, Look, Tabs, by_name, close, settle, step};

#[test]
fn things_with_the_same_name_have_their_own_tabs() {
    let keys = by_name(["Sky", "Tree", "Sky"]);
    assert_eq!(keys, [("Sky".into(), 0), ("Tree".into(), 0), ("Sky".into(), 1)]);
}

#[test]
fn a_renamed_thing_keeps_the_place_of_its_tab() {
    let mut open = vec!["a", "b", "c"];
    settle(&mut open, &["a", "new", "c"], Some(&"new"));
    assert_eq!(open, ["a", "new", "c"]);
    settle(&mut open, &["a", "c", "d"], Some(&"a"));
    assert_eq!(open, ["a", "c"]);
    settle(&mut open, &["a", "c", "d"], Some(&"d"));
    assert_eq!(open, ["a", "c", "d"]);
}

#[test]
fn closing_the_tab_that_shows_shows_its_neighbour() {
    let mut open = vec![1, 2, 3];
    assert_eq!(close(&mut open, &2, Some(&2)), Some(3));
    assert_eq!(close(&mut open, &3, Some(&1)), None);
    assert_eq!(close(&mut open, &1, Some(&1)), None);
    assert_eq!(open, [1], "the last one stays");
}

#[test]
fn stepping_goes_round() {
    assert_eq!((step(&[1, 2, 3], Some(&3), 1), step(&[1, 2, 3], Some(&1), -1)), (Some(1), Some(3)));
    assert_eq!((step(&[1], Some(&1), 1), step(&[1, 2], Some(&9), 1)), (None, None));
}

struct Module {
    open: Vec<&'static str>,
    current: &'static str,
    asked: Vec<Asked<&'static str>>,
}

fn tabs(open: &[&'static str]) -> Harness<'static, Module> {
    let state = Module { open: open.to_vec(), current: open[0], asked: vec![] };
    harness(vec2(700.0, 300.0), state, |ui, module| {
        let tabs = Tabs::new("canvases", "canvas", &mut module.open, Some(module.current)).renames();
        let look = |name: &&'static str| (*name != "Not now").then(|| Look::new(Icon::Image, *name).unsaved(*name == "Sky"));
        let rows = |ui: &mut egui::Ui, _: &&str| {
            Item::new("Own row").show(ui);
        };
        let end = |ui: &mut egui::Ui| {
            Button::icon(Icon::Plus, "New canvas").show(ui);
        };
        let asked = tabs.show(ui, look, rows, end);
        if let Some(Asked::Show(name)) = &asked {
            module.current = name;
        }
        module.asked.extend(asked);
    })
}

/// The menu of a tab.
fn menu(test: &mut Harness<'static, Module>, name: &str) {
    let pos = test.get_by_label(name).rect().left_center() + vec2(20.0, 0.0);
    test.event(Event::PointerMoved(pos));
    test.step();
    for pressed in [true, false] {
        test.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Default::default() });
        test.step();
    }
    test.run_steps(2);
}

#[test]
fn a_click_shows_a_tab_and_its_menu_closes_and_renames() {
    let mut test = tabs(&["Sky", "Tree", "House"]);
    test.get_by_label("Tree").click();
    test.run_steps(2);
    assert_eq!(test.state().current, "Tree");
    menu(&mut test, "House");
    assert!(test.query_by_label("Own row").is_some());
    test.get_by_label("Rename…").click();
    test.run_steps(2);
    assert_eq!(test.state().asked.last(), Some(&Asked::Rename("House")));
    menu(&mut test, "House");
    test.get_by_label("Close other tabs").click();
    test.run_steps(2);
    assert_eq!((test.state().open.as_slice(), test.state().current), (["House"].as_slice(), "House"));
    menu(&mut test, "House");
    assert!(test.get_by_label("Close other tabs").accesskit_node().is_disabled());
    assert!(test.query_by_label("New canvas").is_some());
}

#[test]
fn what_cannot_show_now_has_no_tab_and_stays_open() {
    let test = tabs(&["Sky", "Not now"]);
    assert!(test.query_by_label("Not now").is_none());
    assert_eq!(test.state().open.len(), 2);
}
