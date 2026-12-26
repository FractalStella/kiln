use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

const SCREEN: egui::Vec2 = vec2(1024.0, 700.0);

/// A window of Kiln without a desktop: each `draw` is a frame.
struct Screen {
    ctx: Context,
    frame: usize,
    size: egui::Vec2,
}

impl Screen {
    fn new() -> Self {
        let ctx = Context::default();
        theme::apply(&ctx);
        Self { ctx, frame: 0, size: SCREEN }
    }

    fn draw<R>(&mut self, events: Vec<Event>, mut add: impl FnMut(&mut Ui) -> R) -> R {
        self.frame += 1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.frame as f64 / 60.0),
            events,
            ..Default::default()
        };
        let mut out = None;
        let _ = self.ctx.run_ui(input, |ui| {
            // A frame may be laid out twice; the first pass has the keys.
            let now = add(ui);
            out.get_or_insert(now);
        });
        out.unwrap()
    }

    /// Draws `add` until it stands still.
    fn settle<R>(&mut self, mut add: impl FnMut(&mut Ui) -> R) {
        for _ in 0..5 {
            self.draw(vec![], &mut add);
        }
    }
}

fn press(key: Key) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
}

fn typed(text: &str) -> Vec<Event> {
    vec![Event::Text(text.into())]
}

fn button(at: Pos2, pressed: bool) -> Vec<Event> {
    vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]
}

#[test]
fn typing_goes_into_the_open_dialog() {
    let mut s = Screen::new();
    let (mut behind, mut name) = (String::from("behind"), String::new());
    let mut heard = false;
    s.draw(vec![], |ui| ui.add(kit::TextEdit::singleline(&mut behind)).request_focus());
    let mut both = |s: &mut Screen, events| {
        s.draw(events, |ui| {
            heard |= ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Text(_) | Event::Key { .. })));
            ui.add(kit::TextEdit::singleline(&mut behind));
            ask_text(ui.ctx(), "Name it", &mut name, "Name", "Create")
        })
    };
    for _ in 0..5 {
        both(&mut s, vec![]);
    }
    both(&mut s, typed("rock"));
    both(&mut s, press(Key::Backspace));
    both(&mut s, vec![]);
    assert_eq!((behind.as_str(), name.as_str()), ("behind", "roc"));
    assert!(!heard, "a screen behind the dialog heard the keys");
}

/// A name that is filled in ("canvas_1") is replaced by what is typed, not added to; a text of several lines is kept.
#[test]
fn typing_replaces_the_name_that_was_filled_in() {
    let (mut s, mut name, mut story) = (Screen::new(), String::from("canvas_1"), String::from("Once"));
    let named = |ui: &mut Ui, name: &mut String| {
        let _ = Dialog::new("New canvas").show(ui, |ui, _| {
            kit::TextEdit::singleline(name).show(ui);
        });
    };
    s.settle(|ui| named(ui, &mut name));
    s.draw(typed("isle"), |ui| named(ui, &mut name));
    s.draw(typed("_2"), |ui| named(ui, &mut name));
    assert_eq!(name, "isle_2");
    s.settle(|_| ());
    let told = |ui: &mut Ui, story: &mut String| {
        let _ = Dialog::new("Description").show(ui, |ui, _| {
            kit::TextEdit::multiline(story).show(ui);
        });
    };
    s.settle(|ui| told(ui, &mut story));
    s.draw(typed("!"), |ui| told(ui, &mut story));
    assert!(story.contains("Once"), "{story}");
}

#[test]
fn esc_is_cancel_and_enter_is_the_main_button() {
    for (key, want) in [(Key::Escape, Answer::Cancel), (Key::Enter, Answer::Main)] {
        let mut s = Screen::new();
        let mut name = String::from("rock");
        let mut ask = |ui: &mut Ui| ask_text(ui.ctx(), "Name it", &mut name, "Name", "Create");
        s.settle(&mut ask);
        assert_eq!(s.draw(press(key), &mut ask), want, "{key:?}");
    }
}

#[test]
fn enter_does_not_press_a_button_that_is_off_or_red() {
    let mut s = Screen::new();
    let mut empty = String::new();
    let mut ask = |ui: &mut Ui| ask_text(ui.ctx(), "Name it", &mut empty, "Name", "Create");
    s.settle(&mut ask);
    assert_eq!(s.draw(press(Key::Enter), &mut ask), Answer::Waiting);

    let mut s = Screen::new();
    let ask = |ui: &mut Ui| confirm(ui.ctx(), "Delete rock?", "It is gone for good.", "Delete");
    s.settle(ask);
    assert_eq!(s.draw(press(Key::Enter), ask), Answer::Waiting);
    assert_eq!(s.draw(press(Key::Escape), ask), Answer::Cancel);
}

#[test]
fn the_key_that_opens_a_dialog_does_not_answer_it() {
    for key in [Key::Enter, Key::Escape] {
        let mut s = Screen::new();
        s.draw(vec![], |_| ());
        let ask = |ui: &mut Ui| Dialog::new("Restore?").main("Restore").show(ui.ctx(), |_, _| ());
        assert_eq!(s.draw(press(key), ask), Answer::Waiting, "{key:?}");
        assert_eq!(s.draw(vec![], ask), Answer::Waiting, "{key:?}");
    }
}

/// Two dialogs, then two windows: Esc takes the top one, and only that.
#[test]
fn esc_closes_one_at_a_time() {
    let mut s = Screen::new();
    let mut two = |ui: &mut Ui| {
        let first = Dialog::new("First").show(ui.ctx(), |_, _| ());
        (first, Dialog::new("Second").show(ui.ctx(), |_, _| ()))
    };
    s.settle(&mut two);
    assert_eq!(s.draw(press(Key::Escape), &mut two), (Answer::Waiting, Answer::Cancel));

    let mut s = Screen::new();
    let mut open = [true, true];
    let mut windows = |ui: &mut Ui| {
        for (name, open) in ["A", "B"].into_iter().zip(&mut open) {
            Window::new(name).open(open).show(ui.ctx(), |ui| ui.label(name));
        }
        open
    };
    s.settle(&mut windows);
    s.draw(press(Key::Escape), &mut windows);
    let left = s.draw(vec![], &mut windows);
    assert_eq!(left.iter().filter(|o| **o).count(), 1, "{left:?}");
    s.draw(press(Key::Escape), &mut windows);
    assert_eq!(s.draw(vec![], &mut windows), [false, false]);
}

/// A window that is open under a dialog keeps open when Esc answers the dialog.
#[test]
fn esc_for_a_dialog_leaves_the_window_under_it() {
    let mut s = Screen::new();
    let mut open = true;
    let mut both = |ui: &mut Ui| {
        Window::new("Settings").open(&mut open).show(ui.ctx(), |ui| ui.label("Settings"));
        (open, Dialog::new("Sure?").show(ui.ctx(), |_, _| ()))
    };
    s.settle(&mut both);
    assert_eq!(s.draw(press(Key::Escape), &mut both), (true, Answer::Cancel));
}

#[test]
fn it_opens_in_the_middle_and_can_be_moved() {
    let mut s = Screen::new();
    let ask = |ui: &mut Ui| {
        confirm(ui.ctx(), "Delete rock?", "It is gone for good.", "Delete");
        let id = Id::unique(("kiln_dialog", "Delete rock?"));
        ui.ctx().memory(|m| m.area_rect(id)).unwrap_or(Rect::NOTHING)
    };
    s.settle(ask);
    let at = s.draw(vec![], ask);
    assert!((at.center() - (SCREEN / 2.0).to_pos2()).length() < 2.0, "{at:?}");
    let grip = pos2(at.center().x, at.top() + 10.0);
    s.draw(button(grip, true), ask);
    for step in 1..=5 {
        s.draw(vec![Event::PointerMoved(grip + vec2(20.0, 10.0) * step as f32)], ask);
    }
    s.draw(button(grip + vec2(100.0, 50.0), false), ask);
    s.settle(ask);
    let moved = s.draw(vec![], ask);
    assert!((moved.center() - at.center() - vec2(100.0, 50.0)).length() < 12.0, "{at:?} went to {moved:?}");
}

#[test]
fn it_stays_in_the_middle_when_kiln_is_resized() {
    let mut s = Screen::new();
    let ask = |ui: &mut Ui| {
        confirm(ui.ctx(), "Delete rock?", "It is gone for good.", "Delete");
        ui.ctx().memory(|m| m.area_rect(Id::unique(("kiln_dialog", "Delete rock?")))).unwrap_or(Rect::NOTHING)
    };
    s.settle(ask);
    let grip = s.draw(vec![], ask).center_top() + vec2(0.0, 10.0);
    // A click on the window is no move, and a move is forgotten with the size it was made for.
    for pull in [vec2(0.0, 0.0), vec2(60.0, 40.0)] {
        s.draw(button(grip, true), ask);
        s.draw(vec![Event::PointerMoved(grip + pull)], ask);
        s.draw(button(grip + pull, false), ask);
        s.size += vec2(300.0, 200.0);
        s.settle(ask);
        let at = s.draw(vec![], ask).center();
        assert!((at - (s.size / 2.0).to_pos2()).length() < 2.0, "{at:?} on a window of {:?}", s.size);
        s.size = SCREEN;
        s.settle(ask);
    }
}

#[test]
fn it_opens_at_the_place_it_is_given() {
    let mut s = Screen::new();
    let corner = pos2(120.0, 90.0);
    let ask = |ui: &mut Ui| {
        Dialog::new("Breakpoint").at(corner).main("Save").show(ui.ctx(), |ui, _| {
            ui.label("Only when");
        });
        let id = Id::unique(("kiln_dialog", "Breakpoint"));
        ui.ctx().memory(|m| m.area_rect(id)).unwrap_or(Rect::NOTHING)
    };
    s.settle(ask);
    let at = s.draw(vec![], ask);
    assert!((at.min - corner).length() < 2.0, "{at:?}");
}

/// Esc in a field only leaves the field; the next one closes the window.
#[test]
fn esc_in_a_field_of_a_window_leaves_the_field_first() {
    let mut s = Screen::new();
    let (mut open, mut text, mut focus) = (true, String::new(), true);
    let mut window = |ui: &mut Ui| {
        Window::new("Settings").open(&mut open).show(ui.ctx(), |ui| {
            let field = ui.add(kit::TextEdit::singleline(&mut text));
            if std::mem::take(&mut focus) {
                field.request_focus();
            }
        });
        open
    };
    s.settle(&mut window);
    assert!(s.draw(press(Key::Escape), &mut window));
    s.draw(vec![], &mut window);
    assert!(!s.draw(press(Key::Escape), &mut window));
}

/// Tab in a field moves on to the next one; the 3D views once heard it as their own and switched to Edit.
#[test]
fn a_key_that_leaves_a_field_is_not_the_screens() {
    let (mut s, mut name) = (Screen::new(), String::from("scene"));
    let mut screen_hears = |events, focus: bool| {
        s.draw(events, |ui| {
            let taken = theme::keys_taken(ui.ctx());
            let field = ui.add(kit::TextEdit::singleline(&mut name));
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
    let mut s = Screen::new();
    let (mut name, mut saved) = (String::from("card"), 0);
    let mut ask = |ui: &mut Ui| {
        let answer = Dialog::new("New canvas").main("Create").show(ui.ctx(), |ui, _| {
            let field = ui.add(kit::TextEdit::singleline(&mut name));
            saved += usize::from(keys::takes_enter(&field));
        });
        (answer, saved)
    };
    s.settle(&mut ask);
    assert_eq!(s.draw(press(Key::Enter), &mut ask), (Answer::Waiting, 1));
}

#[test]
fn a_busy_dialog_cannot_be_left() {
    let mut s = Screen::new();
    let mut busy = true;
    for want in [Answer::Waiting, Answer::Cancel] {
        let ask = |ui: &mut Ui| Dialog::new("Backup").show(ui.ctx(), |_, buttons| buttons.stay_while(busy, "Wait for the backup"));
        s.settle(ask);
        assert_eq!(s.draw(press(Key::Escape), ask), want);
        busy = false;
    }
}

/// Kiln draws no frame while nothing happens, so the next key can come in the frame right after the dialog's last.
#[test]
fn the_first_key_after_a_dialog_is_not_lost() {
    let mut s = Screen::new();
    let mut text = String::new();
    let mut screen = |ui: &mut Ui, dialog: bool| {
        let field = ui.add(kit::TextEdit::singleline(&mut text));
        // A second pass in the same frame, as a new window asks for.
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
    s.settle(|ui| screen(ui, true));
    s.draw(typed("a"), |ui| screen(ui, false));
    s.draw(typed("b"), |ui| screen(ui, false));
    assert_eq!(s.draw(vec![], |ui| screen(ui, false)), "ab");
}

/// egui knows the size of a dialog that was open before, so its field is there in the frame of the click that opens it.
#[test]
fn a_dialog_opened_again_by_a_click_has_the_keyboard() {
    let mut s = Screen::new();
    let mut name = String::new();
    let mut ask = |ui: &mut Ui, open: bool| {
        if open {
            ask_text(ui.ctx(), "Name it", &mut name, "Name", "Create");
        }
        name.clone()
    };
    s.settle(|ui| ask(ui, true));
    s.settle(|ui| ask(ui, false));
    s.draw(button(pos2(5.0, 5.0), true), |ui| ask(ui, false));
    s.draw(button(pos2(5.0, 5.0), false), |ui| ask(ui, true));
    s.settle(|ui| ask(ui, true));
    s.draw(typed("rock"), |ui| ask(ui, true));
    assert_eq!(s.draw(vec![], |ui| ask(ui, true)), "rock");
}

/// The same for the dialog under the one that closed.
#[test]
fn the_dialog_below_hears_the_next_key() {
    let mut s = Screen::new();
    let two = |ui: &mut Ui, second: bool| {
        let first = Dialog::new("First").show(ui.ctx(), |_, _| ());
        if second {
            Dialog::new("Second").show(ui.ctx(), |_, _| ());
        }
        first
    };
    s.settle(|ui| two(ui, true));
    assert_eq!(s.draw(press(Key::Escape), |ui| two(ui, false)), Answer::Waiting);
    assert_eq!(s.draw(vec![], |ui| two(ui, false)), Answer::Cancel);
}

/// Where the control called `label` is, after drawing `add` once more.
fn find<R>(s: &mut Screen, label: &str, mut add: impl FnMut(&mut Ui) -> R) -> Pos2 {
    s.ctx.enable_accesskit();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..Default::default() };
    s.frame += 1;
    let mut out = s.ctx.run_ui(input, |ui| {
        add(ui);
    });
    let update = out.platform_output.accesskit_update.take().unwrap();
    let node = update.nodes.iter().find(|(_, n)| n.label() == Some(label)).unwrap_or_else(|| panic!("no {label}"));
    let b = node.1.bounds().unwrap();
    pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0)
}

#[test]
fn a_choice_under_more_is_counted_on_from_the_other_buttons() {
    let mut s = Screen::new();
    let mut ask = |ui: &mut Ui| {
        Dialog::new("Older")
            .main("Update")
            .other("Open there", "")
            .more("Skip the copy", "", None)
            .more("All versions", "", None)
            .show(ui.ctx(), |_, _| ())
    };
    s.settle(&mut ask);
    let more = find(&mut s, "More", &mut ask);
    s.draw(button(more, true), &mut ask);
    s.draw(button(more, false), &mut ask);
    s.settle(&mut ask);
    let row = find(&mut s, "All versions", &mut ask);
    s.draw(button(row, true), &mut ask);
    assert_eq!(s.draw(button(row, false), &mut ask), Answer::Other(2));
}

/// A click beside an open dialog, on a control behind it, does nothing (Rename conversation, 2026-12-25).
#[test]
fn clicks_stop_at_the_dialog() {
    let mut s = Screen::new();
    let mut hits = 0;
    let mut screen = |ui: &mut Ui, open: bool| {
        if theme::btn(ui, "Behind").clicked() {
            hits += 1;
        }
        let answer = if open { Dialog::new("Ask").main("Keep").show(ui.ctx(), |_, _| ()) } else { Answer::Waiting };
        (hits, answer)
    };
    let behind = find(&mut s, "Behind", |ui| screen(ui, false));
    s.settle(|ui| screen(ui, true));
    s.draw(button(behind, true), |ui| screen(ui, true));
    s.draw(button(behind, false), |ui| screen(ui, true));
    assert_eq!(s.draw(vec![], |ui| screen(ui, true)), (0, Answer::Waiting));
    let keep = find(&mut s, "Keep", |ui| screen(ui, true));
    s.draw(button(keep, true), |ui| screen(ui, true));
    assert_eq!(s.draw(button(keep, false), |ui| screen(ui, true)), (0, Answer::Main), "the dialog still hears its own");
    s.settle(|ui| screen(ui, false));
    s.draw(button(behind, true), |ui| screen(ui, false));
    s.draw(button(behind, false), |ui| screen(ui, false));
    assert_eq!(s.draw(vec![], |ui| screen(ui, false)).0, 1);
}
