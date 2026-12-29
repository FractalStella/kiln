//! Dialogs: who gets the keys, where they stand, what answers them.
mod common;

use common::{SCREEN, Screen, button, harness, press, typed};
use egui::{Event, Id, Key, Pos2, Rect, Ui, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::dialog::{Answer, Dialog, ask_text, confirm};
use kiln_controls::{Button, Field, Window, keyboard};
use kiln_look::Icon;

fn place_of(ui: &Ui, title: &str) -> Rect {
    ui.memory(|m| m.area_rect(Id::unique(("kiln_dialog", title)))).unwrap_or(Rect::NOTHING)
}

fn sure(ui: &mut Ui) -> Answer {
    confirm(ui.ctx(), "Delete rock?", "It is gone for good.", Icon::Delete, "Delete")
}

#[test]
fn typing_goes_into_the_open_dialog() {
    let mut screen = Screen::new();
    let (mut behind, mut name, mut heard) = (String::from("behind"), String::new(), false);
    screen.draw(vec![], |ui| Field::line(&mut behind, "Behind").show(ui).request_focus());
    let mut both = |screen: &mut Screen, events| {
        screen.draw(events, |ui| {
            heard |= ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Text(_) | Event::Key { .. })));
            Field::line(&mut behind, "Behind").show(ui);
            ask_text(ui.ctx(), "Name it", &mut name, "Name", "Create")
        })
    };
    for _ in 0..5 {
        both(&mut screen, vec![]);
    }
    both(&mut screen, typed("rock"));
    both(&mut screen, press(Key::Backspace));
    both(&mut screen, vec![]);
    assert_eq!((behind.as_str(), name.as_str()), ("behind", "roc"));
    assert!(!heard, "a screen behind the dialog heard the keys");
}

#[test]
fn typing_replaces_a_name_that_was_filled_in_and_keeps_longer_texts() {
    let (mut screen, mut name, mut story) = (Screen::new(), String::from("canvas_1"), String::from("Once"));
    let named = |ui: &mut Ui, name: &mut String| {
        Dialog::new("New canvas").show(ui.ctx(), |ui, _| drop(Field::line(name, "Name").show(ui)));
    };
    screen.settle(|ui| named(ui, &mut name));
    screen.draw(typed("isle"), |ui| named(ui, &mut name));
    screen.draw(typed("_2"), |ui| named(ui, &mut name));
    assert_eq!(name, "isle_2");
    screen.settle(|_| ());
    let told = |ui: &mut Ui, story: &mut String| {
        Dialog::new("Description").show(ui.ctx(), |ui, _| drop(Field::lines(story, 3, "Story").show(ui)));
    };
    screen.settle(|ui| told(ui, &mut story));
    screen.draw(typed("!"), |ui| told(ui, &mut story));
    assert!(story.contains("Once") && story.contains('!'), "{story}");
}

#[test]
fn esc_is_cancel_and_enter_is_the_main_button() {
    for (key, want) in [(Key::Escape, Answer::Cancel), (Key::Enter, Answer::Main)] {
        let (mut screen, mut name) = (Screen::new(), String::from("rock"));
        let mut ask = |ui: &mut Ui| ask_text(ui.ctx(), "Name it", &mut name, "Name", "Create");
        screen.settle(&mut ask);
        assert_eq!(screen.draw(press(key), &mut ask), want, "{key:?}");
    }
}

#[test]
fn enter_does_not_press_a_button_that_is_off_or_red() {
    let (mut screen, mut empty) = (Screen::new(), String::new());
    let mut ask = |ui: &mut Ui| ask_text(ui.ctx(), "Name it", &mut empty, "Name", "Create");
    screen.settle(&mut ask);
    assert_eq!(screen.draw(press(Key::Enter), &mut ask), Answer::Waiting);

    let mut screen = Screen::new();
    screen.settle(sure);
    assert_eq!(screen.draw(press(Key::Enter), sure), Answer::Waiting);
    assert_eq!(screen.draw(press(Key::Escape), sure), Answer::Cancel);
}

#[test]
fn the_key_that_opens_a_dialog_does_not_answer_it() {
    for key in [Key::Enter, Key::Escape] {
        let mut screen = Screen::new();
        let ask = |ui: &mut Ui| Dialog::new("Restore?").main("Restore").show(ui.ctx(), |_, _| ());
        assert_eq!(screen.draw(press(key), ask), Answer::Waiting, "{key:?}");
        assert_eq!(screen.draw(vec![], ask), Answer::Waiting, "{key:?}");
    }
}

#[test]
fn esc_closes_one_at_a_time() {
    let mut screen = Screen::new();
    let mut two = |ui: &mut Ui| {
        let first = Dialog::new("First").show(ui.ctx(), |_, _| ());
        (first, Dialog::new("Second").show(ui.ctx(), |_, _| ()))
    };
    screen.settle(&mut two);
    assert_eq!(screen.draw(press(Key::Escape), &mut two), (Answer::Waiting, Answer::Cancel));

    let mut screen = Screen::new();
    let mut open = [true, true];
    let mut windows = |ui: &mut Ui| {
        for (name, open) in ["A", "B"].into_iter().zip(&mut open) {
            Window::new(name).open(open).show(ui.ctx(), |ui| ui.label(name));
        }
        open
    };
    screen.settle(&mut windows);
    screen.draw(press(Key::Escape), &mut windows);
    let left = screen.draw(vec![], &mut windows);
    assert_eq!(left.iter().filter(|open| **open).count(), 1, "{left:?}");
    screen.draw(press(Key::Escape), &mut windows);
    assert_eq!(screen.draw(vec![], &mut windows), [false, false]);
}

#[test]
fn esc_for_a_dialog_leaves_the_window_under_it() {
    let (mut screen, mut open) = (Screen::new(), true);
    let mut both = |ui: &mut Ui| {
        Window::new("Settings").open(&mut open).show(ui.ctx(), |ui| ui.label("Settings"));
        (open, Dialog::new("Sure?").show(ui.ctx(), |_, _| ()))
    };
    screen.settle(&mut both);
    assert_eq!(screen.draw(press(Key::Escape), &mut both), (true, Answer::Cancel));
}

#[test]
fn it_opens_in_the_middle_and_can_be_moved() {
    let mut screen = Screen::new();
    let ask = |ui: &mut Ui| {
        sure(ui);
        place_of(ui, "Delete rock?")
    };
    let at = screen.settle(ask);
    assert!((at.center() - (SCREEN / 2.0).to_pos2()).length() < 2.0, "{at:?}");
    let grip = pos2(at.center().x, at.top() + 10.0);
    screen.draw(vec![Event::PointerMoved(grip), button(grip, true)], ask);
    for step in 1..=5 {
        screen.draw(vec![Event::PointerMoved(grip + vec2(20.0, 10.0) * step as f32)], ask);
    }
    screen.draw(vec![button(grip + vec2(100.0, 50.0), false)], ask);
    let moved = screen.settle(ask);
    assert!((moved.center() - at.center() - vec2(100.0, 50.0)).length() < 12.0, "{at:?} went to {moved:?}");
}

#[test]
fn it_stays_in_the_middle_when_kiln_is_resized() {
    let mut screen = Screen::new();
    let ask = |ui: &mut Ui| {
        sure(ui);
        place_of(ui, "Delete rock?")
    };
    let grip = screen.settle(ask).center_top() + vec2(0.0, 10.0);
    // A click on the window is no move, and a move is forgotten with the size it was made for.
    for pull in [vec2(0.0, 0.0), vec2(60.0, 40.0)] {
        screen.draw(vec![Event::PointerMoved(grip), button(grip, true)], ask);
        screen.draw(vec![Event::PointerMoved(grip + pull)], ask);
        screen.draw(vec![button(grip + pull, false)], ask);
        screen.size += vec2(300.0, 200.0);
        let at = screen.settle(ask).center();
        assert!((at - (screen.size / 2.0).to_pos2()).length() < 2.0, "{at:?} on a window of {:?}", screen.size);
        screen.size = SCREEN;
        screen.settle(ask);
    }
}

#[test]
fn it_opens_at_the_place_it_is_given() {
    let corner = pos2(120.0, 90.0);
    let at = Screen::new().settle(|ui| {
        Dialog::new("Breakpoint").at(corner).main("Save").show(ui.ctx(), |ui, _| drop(ui.label("Only when")));
        place_of(ui, "Breakpoint")
    });
    assert!((at.min - corner).length() < 2.0, "{at:?}");
}

#[test]
fn esc_in_a_field_of_a_window_leaves_the_field_first() {
    let (mut screen, mut open, mut text, mut focus) = (Screen::new(), true, String::new(), true);
    let mut window = |ui: &mut Ui| {
        Window::new("Settings").open(&mut open).show(ui.ctx(), |ui| {
            let field = Field::line(&mut text, "Name").show(ui);
            if std::mem::take(&mut focus) {
                field.request_focus();
            }
        });
        open
    };
    screen.settle(&mut window);
    assert!(screen.draw(press(Key::Escape), &mut window));
    screen.draw(vec![], &mut window);
    assert!(!screen.draw(press(Key::Escape), &mut window));
}

/// Tab in a field goes to the next one; a screen that also listens to Tab must not hear it.
#[test]
fn a_key_that_leaves_a_field_is_not_the_screens() {
    let (mut screen, mut name) = (Screen::new(), String::from("scene"));
    let mut screen_hears = |events, focus: bool| {
        screen.draw(events, |ui| {
            let taken = keyboard::is_taken(ui.ctx());
            let field = Field::line(&mut name, "Name").show(ui);
            if focus {
                field.request_focus();
            }
            !taken
        })
    };
    assert!(screen_hears(vec![], true));
    screen_hears(vec![], false);
    assert!(!screen_hears(press(Key::Tab), false), "Tab belongs to the field");
    screen_hears(vec![], true);
    screen_hears(vec![], false);
    assert!(!screen_hears(press(Key::Escape), false), "and Esc");
    screen_hears(vec![], false);
    assert!(screen_hears(vec![], false), "the field is left");
}

/// A field with a button of its own keeps its Enter.
#[test]
fn a_field_can_take_enter_for_itself() {
    let (mut screen, mut name, mut saved) = (Screen::new(), String::from("card"), 0);
    let mut ask = |ui: &mut Ui| {
        let answer = Dialog::new("New canvas").main("Create").show(ui.ctx(), |ui, _| {
            let field = Field::line(&mut name, "Name").show(ui);
            saved += usize::from(keyboard::submitted_here(&field));
        });
        (answer, saved)
    };
    screen.settle(&mut ask);
    assert_eq!(screen.draw(press(Key::Enter), &mut ask), (Answer::Waiting, 1));
}

#[test]
fn a_busy_dialog_cannot_be_left() {
    let mut screen = Screen::new();
    for (busy, want) in [(true, Answer::Waiting), (false, Answer::Cancel)] {
        let ask = |ui: &mut Ui| Dialog::new("Backup").show(ui.ctx(), |_, buttons| buttons.stay_while(busy, "Wait for the backup"));
        screen.settle(ask);
        assert_eq!(screen.draw(press(Key::Escape), ask), want);
    }
}

/// Kiln draws no frame while nothing happens, so the next key can come in the frame right after the dialog's last.
#[test]
fn the_first_key_after_a_dialog_is_not_lost() {
    let (mut screen, mut text) = (Screen::new(), String::new());
    let mut both = |ui: &mut Ui, dialog: bool| {
        let field = Field::line(&mut text, "Text").show(ui);
        // Lays the frame out twice, as a new window asks for.
        if ui.ctx().current_pass_index() == 0 {
            ui.ctx().request_discard("test");
        }
        if dialog {
            Dialog::new("Busy").show(ui.ctx(), |_, _| ());
        } else {
            field.request_focus();
        }
        text.clone()
    };
    screen.settle(|ui| both(ui, true));
    screen.draw(typed("a"), |ui| both(ui, false));
    screen.draw(typed("b"), |ui| both(ui, false));
    assert_eq!(screen.draw(vec![], |ui| both(ui, false)), "ab");
}

/// egui knows the size of a dialog that was open before, so its field is there in the frame of the click that opens it.
#[test]
fn a_dialog_opened_again_by_a_click_has_the_keyboard() {
    let (mut screen, mut name) = (Screen::new(), String::new());
    let mut ask = |ui: &mut Ui, open: bool| {
        if open {
            ask_text(ui.ctx(), "Name it", &mut name, "Name", "Create");
        }
        name.clone()
    };
    screen.settle(|ui| ask(ui, true));
    screen.settle(|ui| ask(ui, false));
    let corner = pos2(5.0, 5.0);
    screen.draw(vec![Event::PointerMoved(corner), button(corner, true)], |ui| ask(ui, false));
    screen.draw(vec![button(corner, false)], |ui| ask(ui, true));
    screen.settle(|ui| ask(ui, true));
    screen.draw(typed("rock"), |ui| ask(ui, true));
    assert_eq!(screen.draw(vec![], |ui| ask(ui, true)), "rock");
}

#[test]
fn the_dialog_below_hears_the_next_key() {
    let mut screen = Screen::new();
    let two = |ui: &mut Ui, second: bool| {
        let first = Dialog::new("First").show(ui.ctx(), |_, _| ());
        if second {
            Dialog::new("Second").show(ui.ctx(), |_, _| ());
        }
        first
    };
    screen.settle(|ui| two(ui, true));
    assert_eq!(screen.draw(press(Key::Escape), |ui| two(ui, false)), Answer::Waiting);
    assert_eq!(screen.draw(vec![], |ui| two(ui, false)), Answer::Cancel);
}

#[test]
fn a_choice_under_more_is_counted_on_from_the_other_buttons() {
    let mut harness = harness(SCREEN, Answer::Waiting, |ui, answer: &mut Answer| {
        let ask =
            Dialog::new("Older").main("Update").other("Open there", "").more("Skip the copy", "", None).more("All versions", "", None);
        let now = ask.show(ui.ctx(), |_, _| ());
        if !now.waiting() {
            *answer = now;
        }
    });
    harness.get_by_label("More").click();
    harness.run_steps(5);
    harness.get_by_label("All versions").click();
    harness.run_steps(5);
    assert_eq!(*harness.state(), Answer::Other(2));
}

#[test]
fn clicks_stop_at_the_dialog() {
    /// How often the button behind was clicked, whether the dialog is open, and its answer.
    type State = (usize, bool, Answer);
    let mut harness = harness(SCREEN, (0, true, Answer::Waiting), |ui, (hits, open, answer): &mut State| {
        *hits += usize::from(Button::new("Behind").show(ui).clicked());
        if *open {
            let now = Dialog::new("Ask").main("Keep").show(ui.ctx(), |_, _| ());
            if !now.waiting() {
                (*open, *answer) = (false, now);
            }
        }
    });
    let click = |harness: &mut egui_kittest::Harness<'_, State>, at: Pos2| {
        harness.hover_at(at);
        harness.step();
        for pressed in [true, false] {
            harness.event(button(at, pressed));
            harness.step();
        }
        harness.run_steps(3);
        *harness.state()
    };
    let (behind, keep) = (harness.get_by_label("Behind").rect().center(), harness.get_by_label("Keep").rect().center());
    assert_eq!(click(&mut harness, behind), (0, true, Answer::Waiting));
    assert_eq!(click(&mut harness, keep), (0, false, Answer::Main), "the dialog still hears its own");
    assert_eq!(click(&mut harness, behind).0, 1);
}

#[test]
fn a_question_that_deletes_has_the_bin_on_its_red_button() {
    let harness = harness(SCREEN, (), |ui, _| {
        sure(ui);
    });
    let button = harness.get_by_label("Delete").rect().width();
    let bare = common::harness(SCREEN, (), |ui, _| drop(Button::main("Delete").removes().show(ui))).get_by_label("Delete").rect().width();
    assert!(button >= bare + kiln_look::sizes::ICON, "{button} has no room for an icon beside {bare}");
}
