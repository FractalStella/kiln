//! Sliders, numbers, ticks and text fields: what the mouse and the keyboard do to a value.
mod common;

use common::{Screen, button, harness, press, seen, typed};
use egui::{Event, Key, Modifiers, Pos2, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kiln_controls::choice::{self, Choice};
use kiln_controls::number::read_number;
use kiln_controls::{Field, Number, Round, Slider, Tick};
use kiln_look::colours::{ACCENT_FILL, SLIDER_FILL, TEXT};
use kiln_look::sizes::ROW;

const ROOM: egui::Vec2 = vec2(400.0, 300.0);

/// Presses at the first place, moves to the second and lets go there.
fn drag<S>(harness: &mut Harness<'_, S>, from: Pos2, to: Pos2, held: Modifiers) {
    harness.event(Event::ModifiersChanged(held));
    harness.hover_at(from);
    harness.step();
    harness.event(button(from, true));
    harness.step();
    for part in [0.5, 1.0] {
        harness.hover_at(from.lerp(to, part));
        harness.step();
    }
    harness.event(button(to, false));
    harness.step();
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
}

#[test]
fn a_slider_goes_where_the_pointer_is_and_stops_at_its_ends() {
    let mut harness =
        harness(ROOM, 5.0f32, |ui, value: &mut f32| drop(Slider::new(value, 0.0..=10.0, "Size").bare().without_number().show(ui)));
    let bar = harness.get_by_label("Size").rect();
    let at = |part: f32| egui::pos2(bar.left() + part * bar.width(), bar.center().y);
    drag(&mut harness, at(0.5), at(0.8), Modifiers::NONE);
    assert!((harness.state() - 8.0).abs() < 0.3, "{}", harness.state());
    drag(&mut harness, at(0.5), at(0.5) + vec2(900.0, 0.0), Modifiers::NONE);
    assert_eq!(*harness.state(), 10.0);
    drag(&mut harness, at(0.5), at(0.5) - vec2(900.0, 0.0), Modifiers::NONE);
    assert_eq!(*harness.state(), 0.0);
}

#[test]
fn shift_makes_a_slider_slower() {
    let mut harness =
        harness(ROOM, 50.0f32, |ui, value: &mut f32| drop(Slider::new(value, 0.0..=100.0, "Size").bare().without_number().show(ui)));
    let bar = harness.get_by_label("Size").rect();
    let middle = bar.center();
    drag(&mut harness, middle, middle + vec2(bar.width() * 0.3, 0.0), Modifiers::SHIFT);
    assert!((50.5..65.0).contains(harness.state()), "{}", harness.state());
}

#[test]
fn a_slider_keeps_to_its_steps_and_to_whole_numbers() {
    let mut harness = harness(ROOM, (0.0f32, 1u32), |ui, (half, whole): &mut (f32, u32)| {
        Slider::new(half, 0.0..=10.0, "Half").step(0.5).bare().without_number().show(ui);
        Slider::new(whole, 1..=9, "Whole").bare().without_number().show(ui);
    });
    for name in ["Half", "Whole"] {
        let bar = harness.get_by_label(name).rect();
        drag(&mut harness, bar.center(), bar.center() + vec2(bar.width() * 0.13, 0.0), Modifiers::NONE);
    }
    let (half, whole) = *harness.state();
    assert_eq!((half * 2.0).fract(), 0.0, "{half}");
    assert_eq!(whole, 6);
}

#[test]
fn arrow_keys_move_a_slider() {
    let mut harness = harness(ROOM, 5.0f32, |ui, value: &mut f32| drop(Slider::new(value, 0.0..=10.0, "Size").step(1.0).bare().show(ui)));
    harness.get_by_label("Size").focus();
    harness.run_steps(2);
    for (key, want) in [(Key::ArrowRight, 6.0), (Key::ArrowRight, 7.0), (Key::ArrowLeft, 6.0)] {
        harness.key_press(key);
        harness.run_steps(2);
        assert_eq!(*harness.state(), want, "{key:?}");
    }
}

#[test]
fn a_part_is_shown_and_typed_in_percent() {
    let mut screen = Screen::new();
    let mut part = 0.35f32;
    let shapes = screen.shapes(|ui| drop(Slider::new(&mut part, 0.0..=1.0, "Opacity").percent().show(ui)));
    assert!(seen::texts(&shapes).iter().any(|(words, _)| words == "35 %"), "{:?}", seen::texts(&shapes));
}

/// Draws a number at the top left and gives where it stands.
fn number(ui: &mut Ui, value: &mut f64) -> Pos2 {
    Number::new(value, "Width").range(0.0..=9999.0).show(ui).rect.center()
}

/// On a slow computer the first digits come in the frame of the click that opened the field.
#[test]
fn a_number_typed_in_the_frame_of_the_click_arrives() {
    let (mut screen, mut value) = (Screen::new(), 5.0);
    let at = screen.settle(|ui| number(ui, &mut value));
    let digits = |text: &str| Event::Text(text.into());
    for events in [
        vec![Event::PointerMoved(at)],
        vec![button(at, true)],
        vec![button(at, false), digits("1"), digits("9")],
        vec![digits("2")],
        vec![digits("0")],
        press(Key::Enter),
        vec![],
    ] {
        screen.draw(events, |ui| number(ui, &mut value));
    }
    assert_eq!(value, 1920.0);
}

#[test]
fn a_number_typed_past_its_range_stops_at_the_end() {
    let (mut screen, mut value) = (Screen::new(), 5.0);
    let at = screen.settle(|ui| number(ui, &mut value));
    screen.click(at, |ui| number(ui, &mut value));
    for events in [typed("123456"), press(Key::Enter), vec![], vec![]] {
        screen.draw(events, |ui| number(ui, &mut value));
    }
    assert_eq!(value, 9999.0);
}

#[test]
fn a_typed_number_may_have_a_comma_spaces_or_its_unit() {
    let read = ["12.5", "12,5", " - 3 ", "\u{2212}3", "1 000", "words", "", "1e999"].map(read_number);
    assert_eq!(read, [Some(12.5), Some(12.5), Some(-3.0), Some(-3.0), Some(1000.0), None, None, None]);
    let (mut screen, mut value) = (Screen::new(), 5.0f32);
    let mut width = |ui: &mut Ui| Number::new(&mut value, "Width").unit(" px").show(ui).rect.center();
    let at = screen.settle(&mut width);
    screen.click(at, &mut width);
    for events in [typed("7,5 px"), press(Key::Enter), vec![], vec![]] {
        screen.draw(events, &mut width);
    }
    assert_eq!(value, 7.5);
}

#[test]
fn a_number_can_always_show_its_decimals() {
    let mut value = 2.0f32;
    let mut shown = |fixed: bool| {
        let shapes = Screen::new().shapes(|ui| {
            let number = Number::new(&mut value, "Time");
            if fixed { number.decimals(2) } else { number.most_decimals(2) }.show(ui);
        });
        seen::texts(&shapes)[0].0.clone()
    };
    assert_eq!([shown(true), shown(false)], ["2.00", "2"]);
}

/// Two rows of On and Off stand under each other in every page of settings.
#[test]
fn equal_rows_of_choices_do_not_mix() {
    let mut harness = harness(ROOM, [0, 0], |ui, rows: &mut [usize; 2]| {
        for row in rows {
            choice::row(ui, row, &[Choice::new(0, "On"), Choice::new(1, "Off")]);
        }
    });
    let places: Vec<Pos2> = harness.get_all_by_label("Off").map(|node| node.rect().center()).collect();
    assert_eq!(places.len(), 2);
    drag(&mut harness, places[1], places[1], Modifiers::NONE);
    assert_eq!(*harness.state(), [0, 1]);
    drag(&mut harness, places[0], places[0], Modifiers::NONE);
    assert_eq!(*harness.state(), [1, 1]);
}

#[test]
fn a_number_keeps_its_width_while_it_changes() {
    let after = |mut value: f32| {
        Screen::new().settle(|ui| {
            ui.horizontal(|ui| {
                Number::new(&mut value, "Width").range(0.0..=5000.0).unit(" px").decimals(0).show(ui);
                ui.label("after").rect.left()
            })
            .inner
        })
    };
    assert_eq!([after(4999.0), after(20.0)], [after(1.0); 2]);
}

#[test]
fn a_click_and_the_space_bar_turn_a_tick_over() {
    let mut harness = harness(ROOM, (false, 'a'), |ui, (on, side): &mut (bool, char)| {
        Tick::new(on, "Loop").show(ui);
        Round::new(side, 'b', "Right").show(ui);
    });
    harness.get_by_label("Loop").click();
    harness.run_steps(2);
    assert_eq!(*harness.state(), (true, 'a'));
    harness.get_by_label("Loop").focus();
    harness.run_steps(2);
    harness.key_press(Key::Space);
    harness.run_steps(2);
    assert_eq!(*harness.state(), (false, 'a'));
    harness.get_by_label("Right").click();
    harness.run_steps(2);
    assert_eq!(*harness.state(), (false, 'b'));
}

#[test]
fn a_tick_is_filled_only_while_on() {
    let filled = |mut on: bool| !seen::fills(&Screen::new().shapes(|ui| drop(Tick::new(&mut on, "Loop").show(ui))), ACCENT_FILL).is_empty();
    assert!(filled(true) && !filled(false));
}

#[test]
fn what_is_off_does_not_answer() {
    let mut harness =
        harness(ROOM, (false, 0.5f32, String::from("old"), 'a'), |ui, (on, part, name, side): &mut (bool, f32, String, char)| {
            Tick::new(on, "Loop").on_if(false).show(ui);
            Slider::new(part, 0.0..=1.0, "Opacity").bare().without_number().on_if(false).show(ui);
            Field::line(name, "Name").on_if(false).show(ui);
            Round::new(side, 'b', "Right").on_if(false).show(ui);
        });
    let before = harness.state().clone();
    for name in ["Loop", "Opacity", "Name", "Right"] {
        let place = harness.get_by_label(name).rect();
        drag(&mut harness, place.center(), place.center() + vec2(3.0, 0.0), Modifiers::NONE);
        harness.event(Event::Text("x".into()));
        harness.run_steps(2);
    }
    assert_eq!(*harness.state(), before);
}

#[test]
fn a_choice_is_picked_by_a_click() {
    let list = [Choice::new('a', "First"), Choice::new('b', "Second")];
    let mut harness = harness(ROOM, ('a', 0), move |ui, (value, changes): &mut (char, usize)| {
        *changes += usize::from(choice::row(ui, value, &list));
    });
    for (name, want) in [("Second", ('b', 1)), ("Second", ('b', 1)), ("First", ('a', 2))] {
        harness.get_by_label(name).click();
        harness.run_steps(3);
        assert_eq!(*harness.state(), want, "{name}");
    }
}

#[test]
fn even_choices_share_the_room_only_when_the_longest_fits_its_share() {
    let widths = |names: [&'static str; 3]| {
        let harness = harness(vec2(300.0, 100.0), 0, move |ui, value: &mut usize| {
            choice::even_row(ui, value, &[Choice::new(0, names[0]), Choice::new(1, names[1]), Choice::new(2, names[2])]);
        });
        names.map(|name| harness.get_by_label(name).rect().width())
    };
    let [a, b, c] = widths(["One", "Two", "Three"]);
    assert!((a - b).abs() < 1.0 && (b - c).abs() < 1.0, "{a} {b} {c}");
    let [a, b, _] = widths(["One", "A name longer than its share", "Three"]);
    assert!(b > a + 50.0, "{a} {b}");
}

#[test]
fn a_search_field_empties_with_its_cross_and_a_secret_is_not_read() {
    let mut harness = harness(ROOM, (String::from("oak"), String::from("hush")), |ui, (words, secret): &mut (String, String)| {
        Field::search(words, "Search").show(ui);
        Field::line(secret, "Password").secret().show(ui);
    });
    let texts = seen::texts(&seen::flat(harness.output()));
    assert!(texts.iter().any(|(words, _)| words == "oak") && texts.iter().all(|(words, _)| !words.contains("hush")), "{texts:?}");
    let field = harness.get_by_label("Search").rect();
    let cross = field.right_center() - vec2(ROW / 2.0, 0.0);
    drag(&mut harness, cross, cross, Modifiers::NONE);
    harness.run_steps(2);
    assert_eq!(harness.state().0, "");
}

#[test]
fn a_text_selection_does_not_colour_the_next_chosen_row() {
    let mut screen = Screen::new();
    let mut name = String::from("Forest");
    let (before, after) = screen.settle(|ui| {
        let before = ui.visuals().selection.bg_fill;
        Field::line(&mut name, "Name").show(ui);
        (before, ui.visuals().selection.bg_fill)
    });
    assert_eq!(before, after);
    assert_ne!(before, TEXT);
}

/// A press alone is a whole drag: what keeps one undo step waits for its end.
#[test]
fn a_click_on_a_slider_sets_it_and_ends_a_drag() {
    let mut harness = harness(ROOM, (0.0f32, 0), |ui, (flow, ends): &mut (f32, usize)| {
        *ends += usize::from(Slider::new(flow, 0.0..=1.0, "Flow").bare().without_number().show(ui).drag_stopped());
    });
    let at = harness.get_by_label("Flow").rect().center();
    drag(&mut harness, at, at, Modifiers::NONE);
    let (flow, ends) = *harness.state();
    assert!((0.4..0.6).contains(&flow), "{flow}");
    assert_eq!(ends, 1);
}

#[test]
fn a_right_click_on_a_slider_is_for_a_menu_and_keeps_the_value() {
    let mut harness = harness(ROOM, (0.25f32, 0), |ui, (flow, clicks): &mut (f32, usize)| {
        *clicks += usize::from(Slider::new(flow, 0.0..=1.0, "Flow").bare().show(ui).secondary_clicked());
    });
    let pos = harness.get_by_label("Flow").rect().center();
    harness.hover_at(pos);
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        harness.step();
    }
    assert_eq!(*harness.state(), (0.25, 1));
}

/// Half way on a bar from 1 to 500 pixels is a small size.
#[test]
fn a_logarithmic_slider_gives_small_values_more_room() {
    let mut harness = harness(ROOM, 400.0f32, |ui, size: &mut f32| {
        Slider::new(size, 1.0..=500.0, "Size").logarithmic().bare().without_number().show(ui);
    });
    let at = harness.get_by_label("Size").rect().center();
    drag(&mut harness, at, at, Modifiers::NONE);
    assert!((15.0..30.0).contains(harness.state()), "{}", harness.state());
}

#[test]
fn a_slider_shows_the_decimals_its_range_needs() {
    for (end, want) in [(1.0, "0.00"), (10.0, "0.0"), (100.0, "0")] {
        let mut value = 0.0f64;
        let texts = seen::texts(&Screen::new().shapes(|ui| drop(Slider::new(&mut value, 0.0..=end, "Part").bare().show(ui))));
        assert!(texts.iter().any(|(words, _)| words == want), "0 to {end}: {texts:?}");
    }
}

#[test]
fn a_range_through_zero_is_filled_from_zero() {
    let widest = |mut value: f32| {
        let shapes = Screen::new().shapes(|ui| drop(Slider::new(&mut value, -1.0..=1.0, "Angle").bare().show(ui)));
        seen::fills(&shapes, SLIDER_FILL).iter().map(|fill| fill.width()).fold(0.0, f32::max)
    };
    assert!(widest(0.0) < 10.0, "nothing but the handle at zero: {}", widest(0.0));
    assert!((widest(-1.0) - widest(1.0)).abs() < 1.0 && widest(1.0) > 50.0);
}

/// An empty or upside down range comes from the user's own things, such as a film of no length.
#[test]
fn an_empty_range_is_no_trouble() {
    let mut screen = Screen::new();
    for range in [5.0..=5.0, 5.0..=1.0] {
        let mut value = 5.0f32;
        let at = screen.settle(|ui| Slider::new(&mut value, range.clone(), "Frame").bare().show(ui).rect.center());
        screen.click(at, |ui| drop(Slider::new(&mut value, range.clone(), "Frame").bare().show(ui)));
        assert!(value.is_finite());
    }
}
