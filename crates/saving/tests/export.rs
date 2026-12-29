//! The Export button and its card, used as a user does.
mod common;

use common::*;
use egui::accesskit::Role;
use egui::{Align, Key, Layout, Rect, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_controls::{Property, property};
use kiln_look::Density;
use kiln_saving::export::{self, ExportCard, Format, close, is_open, open};

/// A module with the card at the end of its bar.
#[derive(Default)]
struct Bar {
    nothing: bool,
    stays: bool,
    off: bool,
    hidden: bool,
    name: String,
    picked: usize,
    /// The formats that cannot be exported.
    not: Vec<usize>,
    used: usize,
    pressed: usize,
}

fn bar(state: Bar) -> Harness<'static, Bar> {
    harness(vec2(800.0, 600.0), state, |ui, bar: &mut Bar| {
        if bar.hidden {
            return;
        }
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let list = [
                Format::new(
                    0,
                    "PNG",
                    "Every colour stays as it is, and the parts that are see-through stay so, in every program there is.",
                ),
                Format::new(1, "JPG", "Small."),
                Format::new(2, "Video", "Moves.").group("Moving"),
            ];
            let list = list.map(|format| format.off_when(bar.not.contains(&format.value), "Nothing moves"));
            let card = ExportCard::new("draw", "Exports the drawing").nothing_when(bar.nothing, "Draw something first.");
            let pressed = card.show(ui, |ui, end| {
                export::name(ui, &mut bar.name, "Hero");
                bar.used = export::formats(ui, &mut bar.picked, &list);
                end.main("Export it");
                end.off_when(bar.off, "Not now");
                end.off_when(bar.off, "Another reason");
                if bar.stays {
                    end.stays();
                }
            });
            bar.pressed += usize::from(pressed);
        });
    })
}

fn click(harness: &mut Harness<'_, Bar>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

fn toggle(harness: &mut Harness<'_, Bar>) {
    harness.get_by_role_and_label(Role::Button, "Export").click();
    harness.run_steps(4);
}

fn shown(harness: &Harness<'_, Bar>) -> bool {
    let shown = harness.query_by_label("Where").is_some();
    assert_eq!(shown, is_open(&harness.ctx, "draw"));
    shown
}

#[test]
fn the_button_opens_the_card_and_closes_it_again() {
    let mut harness = bar(Bar::default());
    assert!(!shown(&harness));
    toggle(&mut harness);
    assert!(shown(&harness));
    toggle(&mut harness);
    assert!(!shown(&harness));
}

#[test]
fn it_opens_and_closes_by_name_and_with_esc() {
    let mut harness = bar(Bar::default());
    for by_key in [false, true] {
        open(&harness.ctx, "draw");
        harness.run_steps(3);
        assert!(shown(&harness) && !is_open(&harness.ctx, "other"));
        if by_key {
            harness.key_press(Key::Escape)
        } else {
            close(&harness.ctx, "draw")
        }
        harness.run_steps(3);
        assert!(!shown(&harness));
    }
}

#[test]
fn a_press_beside_it_closes_it_and_one_inside_does_not() {
    let mut harness = bar(Bar::default());
    toggle(&mut harness);
    click(&mut harness, "Where");
    assert!(shown(&harness));
    let at = egui::pos2(60.0, 500.0);
    harness.event(egui::Event::PointerMoved(at));
    harness.event(button(at, true));
    harness.event(button(at, false));
    harness.run_steps(3);
    assert!(!shown(&harness));
}

#[test]
fn it_stays_in_the_window() {
    let mut harness = bar(Bar::default());
    toggle(&mut harness);
    let main = harness.get_by_label("Export it").rect();
    let name = harness.get_by_role_and_label(Role::TextInput, "Name").rect();
    assert!(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0)).contains_rect(main.union(name)), "{main} {name}");
}

#[test]
fn the_main_button_answers_once_and_closes_the_card_unless_it_stays() {
    for stays in [false, true] {
        let mut harness = bar(Bar { stays, ..Bar::default() });
        toggle(&mut harness);
        click(&mut harness, "Export it");
        assert_eq!((harness.state().pressed, shown(&harness)), (1, stays));
    }
    let mut harness = bar(Bar { off: true, ..Bar::default() });
    toggle(&mut harness);
    click(&mut harness, "Export it");
    assert_eq!((harness.state().pressed, shown(&harness)), (0, true), "it is off");
}

#[test]
fn with_nothing_to_export_it_says_how_to_go_on() {
    let mut harness = bar(Bar { nothing: true, ..Bar::default() });
    toggle(&mut harness);
    assert!(is_open(&harness.ctx, "draw"));
    assert!(harness.query_by_label("Draw something first.").is_some() && harness.query_by_label("Export it").is_none());
}

#[test]
fn another_module_closes_it() {
    let mut harness = bar(Bar::default());
    toggle(&mut harness);
    harness.state_mut().hidden = true;
    harness.run_steps(3);
    harness.state_mut().hidden = false;
    harness.run_steps(3);
    assert!(!shown(&harness));
}

#[test]
fn a_format_is_picked_and_the_rows_below_stay_in_place() {
    let mut harness = bar(Bar::default());
    toggle(&mut harness);
    let main = harness.get_by_label("Export it").rect();
    harness.get_by_role_and_label(Role::ComboBox, "Format").click();
    harness.run_steps(4);
    click(&mut harness, "JPG");
    assert_eq!((harness.state().picked, harness.state().used), (1, 1));
    assert!(shown(&harness), "picking keeps the card open");
    assert!(harness.query_by_label("Small.").is_some());
    assert_eq!(harness.get_by_label("Export it").rect(), main);
}

#[test]
fn a_format_that_cannot_be_exported_gives_way_and_the_choice_is_kept() {
    let mut harness = bar(Bar { picked: 2, not: vec![0, 2], ..Bar::default() });
    toggle(&mut harness);
    assert_eq!((harness.state().picked, harness.state().used), (2, 1));
    harness.state_mut().not.clear();
    harness.run_steps(3);
    assert_eq!(harness.state().used, 2);
    harness.state_mut().not = vec![0, 1, 2];
    harness.run_steps(3);
    assert_eq!(harness.state().used, 0, "with none left it is the first");
}

#[test]
fn kept_rows_are_as_high_as_rows_in_every_density() {
    for density in [Density::Compact, Density::Comfortable, Density::Large] {
        let height = |rows: usize| {
            let mut harness = harness(vec2(800.0, 600.0), (), |ui, ()| {
                ExportCard::new("draw", "").keep_rows(2 - rows).show(ui, |ui, _| {
                    for _ in 0..rows {
                        Property::new("Size").show(ui, |ui| property::shown_value(ui, "90", false));
                    }
                });
            });
            density.apply(&harness.ctx);
            open(&harness.ctx, "draw");
            harness.run_steps(6);
            harness.get_by_label("Export…").rect().bottom()
        };
        assert_eq!(height(0), height(2), "{density:?}");
    }
}
