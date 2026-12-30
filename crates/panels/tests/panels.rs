//! What a user does with panels other than dragging them: tabs, the menu of a panel, cards, windows of their own,
//! workspaces.
mod module;

use egui::{Event, Key, Modifiers, Rect, vec2};
use egui_kittest::kittest::Queryable;
use kiln_look::colours::DOCK;
use kiln_look::see_through;
use kiln_panels::{Fit, Layout, Panels, Place, Side, hide};
use module::*;

fn on(size: egui::Vec2) -> Test {
    screen(size, Module::new())
}

/// Clicks what has this name.
fn press(test: &mut Test, name: &str) {
    let at = test.query_all_by_label(name).next().unwrap_or_else(|| panic!("no {name}")).rect().center();
    click(test, at);
}

fn in_sight(test: &Test, panel: &str) -> bool {
    test.state().panels.in_sight(panel)
}

fn place(test: &Test, panel: &str) -> Rect {
    test.state().panels.place(panel).unwrap()
}

#[test]
fn a_tab_opens_its_panel() {
    let mut test = on(SCREEN);
    assert!(in_sight(&test, "brushes") && !in_sight(&test, "sizes"));
    press(&mut test, "Sizes");
    assert!(!in_sight(&test, "brushes") && in_sight(&test, "sizes"));
    assert!(test.state_mut().panels.changed().is_some());
}

#[test]
fn the_arrow_folds_a_panel_and_its_tab_unfolds_it() {
    let mut test = on(SCREEN);
    press(&mut test, "Fold Layers");
    assert_eq!(place(&test, "layers").height(), 28.0);
    assert!(place(&test, "colour").height() > 700.0, "the other one gets its room");
    press(&mut test, "Layers");
    assert!(in_sight(&test, "layers"));
    press(&mut test, "Fold Layers");
    press(&mut test, "Unfold Layers");
    assert!(in_sight(&test, "layers"));
}

#[test]
fn the_menu_of_a_panel_moves_it() {
    let goes = [("Dock Layers at the left", Side::Left), ("Dock Layers at the bottom", Side::Bottom)];
    for (row, side) in goes {
        let mut test = on(SCREEN);
        press(&mut test, "Menu of Layers");
        assert!(test.query_by_label("Merge all").is_some(), "the module's own rows are there too");
        press(&mut test, row);
        assert!(test.state().panels.layout().at(side).contains(&"layers".into()), "{row}");
    }
    let mut test = on(SCREEN);
    press(&mut test, "Menu of Layers");
    press(&mut test, "Float Layers");
    assert_eq!(test.state().panels.layout().floating.len(), 1);
    assert_eq!(place(&test, "layers").size(), vec2(280.0, 420.0));
    press(&mut test, "Menu of Layers");
    assert!(test.query_by_label("Float Layers").is_none(), "it does already");
    press(&mut test, "Hide Layers");
    assert!(!test.state().panels.layout().is_open("layers"));
    none_lost(&test.state().panels);
    test.state_mut().panels.bring("layers");
    test.run_steps(2);
    assert!(in_sight(&test, "layers"));
}

#[test]
fn a_key_hides_a_panel_in_sight_and_brings_one_that_is_not() {
    let mut test = on(SCREEN);
    let before = place(&test, "layers");
    test.state_mut().panels.flip("layers");
    test.run_steps(3);
    assert!(!in_sight(&test, "layers"));
    test.state_mut().panels.flip("layers");
    test.run_steps(3);
    assert_eq!(place(&test, "layers"), before);
    // Behind another tab it is not in sight: it comes to the front.
    test.state_mut().panels.flip("swatches");
    test.run_steps(3);
    assert!(in_sight(&test, "swatches"));
}

#[test]
fn an_icon_opens_its_panel_as_a_card() {
    let mut test = on(SCREEN);
    Fit::Strips.apply(&test.ctx);
    test.run_steps(2);
    press(&mut test, "Layers");
    assert!(in_sight(&test, "layers"));
    let card = test.state().drawn.panels[0].1;
    assert!(card.right() < place(&test, "layers").left(), "beside its icon, toward the work");
    press(&mut test, "Colour");
    assert!(in_sight(&test, "colour") && !in_sight(&test, "layers"), "one at a time");
    key(&mut test, Key::Escape);
    test.run_steps(1);
    assert!(!in_sight(&test, "colour"));
    test.state_mut().panels.bring("layers");
    test.run_steps(3);
    assert!(in_sight(&test, "layers"), "a key opens it too");
    click(&mut test, egui::pos2(200.0, 700.0));
    test.run_steps(1);
    assert!(!in_sight(&test, "layers"), "a press on the work closes it");
}

#[test]
fn a_pinned_card_becomes_a_panel_that_can_be_moved() {
    let mut test = on(SCREEN);
    Fit::Strips.apply(&test.ctx);
    test.run_steps(2);
    press(&mut test, "Layers");
    let card = test.state().drawn.panels[0].1;
    press(&mut test, "Keep Layers open");
    assert_eq!(test.state().drawn.panels, [("layers".to_string(), card)], "nothing in it moves");
    key(&mut test, Key::Escape);
    test.run_steps(1);
    assert!(in_sight(&test, "layers"));
    assert_eq!(test.state().panels.layout().floating.len(), 1);
}

/// A module with a button for the filter, which starts hidden, and one for the layers.
fn with_buttons() -> Test {
    screen(SCREEN, Module { buttons: vec!["filter", "layers"], ..Module::new() })
}

#[test]
fn a_button_opens_a_card_under_it_and_closes_it() {
    let mut test = with_buttons();
    press(&mut test, "Open filter");
    let button = test.get_by_label("Open filter").rect();
    let (name, card) = test.state().drawn.panels.last().unwrap().clone();
    assert_eq!(name, "filter");
    assert!(card.top() > button.bottom() && card.left() < button.right() && card.width() <= 240.0);
    press(&mut test, "Open filter");
    test.run_steps(1);
    assert!(!in_sight(&test, "filter"));
    press(&mut test, "Open filter");
    // Its button goes: another tool was taken.
    test.state_mut().buttons.clear();
    test.run_steps(4);
    assert!(!in_sight(&test, "filter"));
}

#[test]
fn a_card_dragged_by_its_header_becomes_a_panel_at_once() {
    let mut test = with_buttons();
    press(&mut test, "Open filter");
    let header = tab(&test, "Filter").unwrap();
    let from = header.right_center() + vec2(60.0, 0.0);
    drag(&mut test, from, from + vec2(300.0, 200.0), "filter");
    button(&mut test, from + vec2(300.0, 200.0), false);
    test.run_steps(2);
    assert_eq!(test.state().panels.layout().floating.len(), 1);
    let now = tab(&test, "Filter").unwrap();
    assert!((now.min - header.min - vec2(300.0, 200.0)).length() < 2.0, "{header:?} {now:?}");
    // The button now hides it, as it starts hidden; the one of the layers only brings them to the front.
    press(&mut test, "Open filter");
    test.run_steps(1);
    assert!(!test.state().panels.layout().is_open("filter"));
    press(&mut test, "Open layers");
    assert!(in_sight(&test, "layers"));
}

#[test]
fn a_panel_can_stay_in_sight_while_the_others_are_hidden() {
    let mut test = screen(SCREEN, Module { kept: Some("layers"), ..Module::new() });
    assert_eq!(test.state().drawn.panels.iter().filter(|(name, _)| name == "layers").count(), 1, "in its dock");
    hide(&test.ctx, true);
    test.run_steps(2);
    let names: Vec<&str> = test.state().drawn.panels.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["layers"]);
}

#[test]
fn a_panel_in_its_own_window_goes_back_where_it_was() {
    let mut test = on(SCREEN);
    let before = place(&test, "layers");
    press(&mut test, "Menu of Layers");
    press(&mut test, "Open Layers in its own window");
    assert!(test.state().panels.layout().in_window("layers") && in_sight(&test, "layers"));
    none_lost(&test.state().panels);
    press(&mut test, "Menu of Layers");
    assert!(test.query_by_label("Open Layers in its own window").is_none(), "it is there already");
    key(&mut test, Key::Escape);
    test.state_mut().panels.put_away("layers");
    test.state_mut().panels.bring("layers");
    test.run_steps(2);
    assert_eq!(place(&test, "layers"), before);
}

#[test]
fn a_tab_that_has_nothing_to_show_is_left_out_and_keeps_its_place() {
    let mut test = on(SCREEN);
    let before = test.state().panels.layout().clone();
    test.state_mut().drawn.without = vec!["brushes"];
    test.run_steps(2);
    assert!(tab(&test, "Brushes").is_none() && in_sight(&test, "sizes"));
    test.state_mut().drawn.without.clear();
    test.run_steps(2);
    assert!(tab(&test, "Brushes").is_some() && in_sight(&test, "brushes"));
    assert_eq!(*test.state().panels.layout(), before);
}

#[test]
fn tabs_without_room_are_in_the_menu() {
    let all = Layout::new().edge(Side::Left, 190.0, kiln_panels::Node::dock(LIST.map(|panel| panel.id)));
    let mut test = screen(SCREEN, Module::with(Panels::new(LIST, all).left(kiln_panels::Room::NARROW)));
    assert!(tab(&test, "Filter").is_none(), "seven do not fit");
    press(&mut test, "Menu of Brushes");
    press(&mut test, "Filter");
    assert!(in_sight(&test, "filter") && tab(&test, "Filter").is_some(), "the one in front always has its tab");
}

#[test]
fn the_menu_of_panels_shows_hides_and_saves() {
    let mut test = screen(SCREEN, Module { menu: true, ..Module::new() });
    let start = test.state().panels.layout().clone();
    press(&mut test, "Panels");
    press(&mut test, "Filter");
    assert!(in_sight(&test, "filter"));
    let field = test.get_by_label("Name of a new workspace").rect().center();
    click(&mut test, field);
    test.event(egui::Event::Text("  With filter ".into()));
    test.step();
    press(&mut test, "Save");
    let saved = test.state_mut().panels.workspaces_changed().unwrap().clone();
    assert_eq!((saved.saved[0].name.as_str(), saved.current.as_deref()), ("With filter", Some("With filter")));
    press(&mut test, "Standard");
    assert_eq!(test.state().panels.layout().edges, start.edges);
    assert!(!in_sight(&test, "filter"));
    press(&mut test, "Panels");
    press(&mut test, "With filter");
    assert!(in_sight(&test, "filter"));
    test.state_mut().panels.put_away("layers");
    press(&mut test, "Panels");
    press(&mut test, "Reset \"With filter\"");
    assert!(test.state().panels.layout().is_open("layers"), "as it was saved");
    press(&mut test, "Panels");
    press(&mut test, "Delete With filter");
    assert!(test.state_mut().panels.workspaces_changed().unwrap().saved.is_empty());
    press(&mut test, "Panels");
    press(&mut test, "Reset \"Standard\"");
    assert_eq!(test.state().panels.layout().edges, start.edges);
}

#[test]
fn what_was_saved_is_used_when_the_module_opens_again() {
    let mut test = on(SCREEN);
    test.state_mut().panels.bring("filter");
    test.run_steps(2);
    let layout = test.state_mut().panels.changed().unwrap().clone();
    let mut again = on(SCREEN);
    again.state_mut().panels.open(Some(layout.clone()), None);
    again.run_steps(2);
    assert!(in_sight(&again, "filter"));
    assert!(again.state_mut().panels.changed().is_none(), "nothing new to save");
    assert_eq!(*again.state().panels.layout(), layout);
}

#[test]
fn a_module_comes_with_workspaces_of_its_own() {
    let wide = Layout::new().hide_at("layers", Place::Edge(Side::Left, 200.0));
    let panels = Panels::new(LIST, start()).workspaces("Draw", [("Only the work", wide)]);
    let mut test = screen(SCREEN, Module { menu: true, ..Module::with(panels) });
    press(&mut test, "Panels");
    press(&mut test, "Only the work");
    assert!(test.state().drawn.panels.is_empty());
    none_lost(&test.state().panels);
    test.state_mut().panels.bring("layers");
    press(&mut test, "Panels");
    press(&mut test, "Reset \"Only the work\"");
    assert!(test.state().drawn.panels.is_empty());
}

#[test]
fn two_modules_side_by_side_do_not_mix() {
    let state = (Module::new(), Module::new());
    let mut test = module::common::harness(SCREEN, state, |ui, (left, right)| {
        ui.columns(2, |uis| {
            left.panels.show(&mut uis[0], &mut left.drawn);
            right.panels.show(&mut uis[1], &mut right.drawn);
        });
    });
    test.state_mut().0.panels.bring("filter");
    test.run_steps(2);
    assert!(test.state().0.panels.in_sight("filter"));
    assert!(!test.state().1.panels.layout().is_open("filter"));
}

fn tab_key(test: &mut Test, modifiers: Modifiers) {
    test.event(Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers });
    test.run_steps(3);
}

#[test]
fn tab_hides_the_panels_although_a_button_is_drawn_first() {
    let mut test = with_buttons();
    for shown in [false, true] {
        tab_key(&mut test, Modifiers::NONE);
        assert_eq!(in_sight(&test, "layers"), shown);
        assert!(test.ctx.memory(|memory| memory.focused().is_none()), "the button did not take the key");
    }
}

#[test]
fn shift_tab_begins_with_the_controls_and_tab_goes_on() {
    let mut test = with_buttons();
    tab_key(&mut test, Modifiers::SHIFT);
    let first = test.ctx.memory(|memory| memory.focused());
    assert!(first.is_some());
    tab_key(&mut test, Modifiers::NONE);
    assert!(in_sight(&test, "layers"), "a control has the keyboard");
    assert_ne!(test.ctx.memory(|memory| memory.focused()), first);
}

#[test]
fn a_module_can_keep_tab_for_its_work() {
    let mut test = screen(SCREEN, Module::with(Panels::new(LIST, start()).keeps_tab()));
    test.event(Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    test.run_steps(3);
    assert!(in_sight(&test, "layers"));
    // Hidden in another module, they still show in this one.
    kiln_panels::hide(&test.ctx, true);
    test.run_steps(3);
    assert!(in_sight(&test, "layers"));
}

#[test]
fn a_panel_in_its_own_window_has_a_solid_ground() {
    let mut test = on(SCREEN);
    see_through::set(&test.ctx, true);
    test.run_steps(2);
    // Solid areas as large as a panel.
    let solid = |test: &Test| {
        let is_ground = |shape: &&egui::epaint::ClippedShape| matches!(&shape.shape, egui::Shape::Rect(r) if r.fill == DOCK && r.rect.width() > 100.0 && r.rect.height() > 100.0);
        test.output().shapes.iter().filter(is_ground).count()
    };
    assert_eq!(solid(&test), 0, "the wallpaper of the module shows through its panels");
    press(&mut test, "Menu of Layers");
    press(&mut test, "Open Layers in its own window");
    test.run_steps(2);
    assert_eq!(solid(&test), 1, "that window has no wallpaper");
}
