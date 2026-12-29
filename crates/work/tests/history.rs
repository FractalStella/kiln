//! Tests of the history list, the undo buttons and pictures for the graphics card.
mod module;

use egui::vec2;
use egui_kittest::kittest::Queryable;
use kiln_look::Icon;
use kiln_undo::{Document, Limit, Step, Steps, Undo};
use kiln_work::history::{History, UndoKeys, undo_buttons};
use kiln_work::picture::prepare;
use module::common::harness;

/// Adds a number to a sum.
struct Add(i32);
impl Step<i32> for Add {
    fn undo(&mut self, sum: &mut i32) {
        *sum -= self.0;
    }
    fn redo(&mut self, sum: &mut i32) {
        *sum += self.0;
    }
    fn bytes(&self) -> usize {
        4
    }
}

struct Sum {
    steps: Steps<Add>,
    sum: i32,
}

fn sum() -> Sum {
    let mut state = Sum { steps: Steps::new(Limit::default()), sum: 0 };
    for (name, n) in [("Move node", 1), ("Delete wire", 2), ("Paste", 4)] {
        state.steps.add(name, Add(n));
        state.sum += n;
    }
    state
}

const KEYS: UndoKeys = UndoKeys { undo: "Ctrl+Z", redo: "Ctrl+Y" };

#[test]
fn a_click_in_the_list_goes_to_that_step() {
    let mut panel = harness(vec2(300.0, 400.0), sum(), |ui, s| {
        let list = History { start: "Opened", icon: &|_| Icon::Edit, keys: KEYS, unkept: None, kept: "The last 200 steps" };
        if let Some(to) = list.show(ui, s.steps.past()) {
            s.steps.go_to(&mut s.sum, to);
        }
    });
    panel.get_by_label("3 steps kept");
    for (step, sum) in [("Move node", 1), ("Paste", 7), ("Opened", 0), ("Delete wire", 3), ("Delete wire", 3)] {
        panel.get_by_label(step).click();
        panel.run_steps(3);
        assert_eq!(panel.state().sum, sum, "{step}");
    }
    panel.get_by_label("Undo: Delete wire").click();
    panel.run_steps(3);
    assert_eq!(panel.state().sum, 1);
}

#[test]
fn the_buttons_say_what_they_undo_and_redo() {
    let mut bar = harness(vec2(300.0, 100.0), sum(), |ui, s| {
        ui.horizontal(|ui| {
            if let Some(to) = undo_buttons(ui, s.steps.past(), None, KEYS) {
                s.steps.go_to(&mut s.sum, to);
            }
        });
    });
    bar.get_by_label("Redo");
    for (name, sum) in
        [("Undo: Paste", 3), ("Undo: Delete wire", 1), ("Redo: Delete wire", 3), ("Undo: Delete wire", 1), ("Undo: Move node", 0)]
    {
        bar.get_by_label(name).click();
        bar.run_steps(3);
        assert_eq!(bar.state().sum, sum, "{name}");
    }
    bar.get_by_label("Undo").click();
    bar.run_steps(3);
    assert_eq!(bar.state().sum, 0);
}

#[test]
fn only_a_picture_too_large_for_the_card_is_shrunk() {
    let strip = [7u8, 8, 9, 255].repeat(100 * 10);
    assert_eq!(prepare([100, 10], &strip, 100).resolution(), [100, 10]);
    let small = prepare([100, 10], &strip, 50);
    assert_eq!((small.resolution(), small.pixels().len(), small.pixels()[0].to_array()), ([50, 5], 250, [7, 8, 9, 255]));
    assert_eq!(prepare([1000, 1], &[0; 4000], 100).resolution(), [100, 1], "never without a row");
}

/// A document that is one number.
#[derive(Clone, PartialEq)]
struct Number(i32);
impl Document for Number {
    fn bytes_beside(&self, _: &Self) -> usize {
        4
    }
}

#[test]
fn a_change_that_is_no_step_yet_is_what_undo_takes_back() {
    let doc = Undo::new(&Number(0), Limit::default());
    let mut bar = harness(vec2(300.0, 100.0), (doc, Number(0)), |ui, (undo, number)| {
        let unkept = undo.has_unkept(number).then_some("Type a number");
        ui.horizontal(|ui| {
            if let Some(to) = undo_buttons(ui, undo.past(), unkept, KEYS) {
                undo.go_to(number, to);
            }
        });
    });
    let (undo, number) = bar.state_mut();
    for n in [1, 2] {
        number.0 = n;
        undo.keep(number, "Add");
    }
    undo.back(number);
    number.0 = 7;
    bar.run_steps(2);
    bar.get_by_label("Redo").click();
    bar.run_steps(3);
    assert_eq!(bar.state().1.0, 7, "nothing to redo after a change");
    for (name, left_over) in [("Undo: Type a number", 1), ("Undo: Add", 0)] {
        bar.get_by_label(name).click();
        bar.run_steps(3);
        assert_eq!(bar.state().1.0, left_over, "{name}");
    }
}
