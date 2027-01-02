//! The colour picker and the calendar.
mod common;

use common::{Screen, harness, press, seen, typed};
use egui::{Color32, Event, Key, PointerButton, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::colour::wheel::{Layout, Shape, follow, hsv_from_rgb, rgb_from_hsv, wheel};
use kiln_controls::colour::{self, Colour, Press, Swatches};
use kiln_controls::date;
use kiln_look::colours::CONTROL;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn every_kind_of_colour_takes_and_gives_the_same_colour() {
    fn round<C: Colour>(mut colour: C, rgba: [u8; 4]) -> Option<[u8; 4]> {
        colour.set(Some(rgba));
        colour.rgba()
    }
    let (see_through, solid) = ([12, 200, 90, 128], [12, 200, 90, 255]);
    assert_eq!(round([0u8; 4], see_through), Some(see_through));
    assert_eq!(round([0f32; 4], see_through), Some(see_through));
    assert_eq!(round([0u8; 3], see_through), Some(solid), "a colour without opacity drops it");
    assert_eq!(round([0f32; 3], solid), Some(solid));
    assert_eq!(round(Color32::BLACK, solid), Some(solid));
    assert_eq!(round(None::<[u8; 3]>, solid), Some(solid));
}

#[test]
fn only_an_optional_colour_can_be_none() {
    let (mut cover, mut plain) = (Some([1, 2, 3]), [1u8, 2, 3]);
    cover.set(None);
    plain.set(None);
    assert_eq!((cover, plain), (None, [1, 2, 3]));
}

/// The colour after a click on its button and typing `words` in the hex field, then `last`.
fn after_hex<C: Colour + Copy + 'static>(colour: C, words: &str, last: Key) -> C {
    let mut harness = harness(vec2(800.0, 600.0), colour, |ui, colour: &mut C| drop(colour::button(ui, colour, "Paint")));
    harness.get_by_label("Paint").click();
    harness.run_steps(6);
    harness.get_by_label("Hex").click();
    harness.run_steps(3);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    for event in typed(words) {
        harness.event(event);
    }
    harness.run_steps(2);
    for event in press(last) {
        harness.event(event);
    }
    harness.run_steps(5);
    *harness.state()
}

#[test]
fn a_typed_hex_sets_the_colour() {
    assert_eq!(after_hex([255u8, 122, 46], "#0a141e", Key::Enter), [10, 20, 30]);
    assert_eq!(after_hex([255u8, 122, 46], "fff", Key::Enter), [255, 255, 255], "a short one waits for Enter");
    assert_eq!(after_hex([255u8, 122, 46], "nope", Key::Enter), [255, 122, 46]);
    assert_eq!(after_hex([255u8, 122, 46], "fff", Key::Escape), [255, 122, 46], "Esc drops it");
}

#[test]
fn a_hex_sets_the_opacity_only_with_eight_digits() {
    assert_eq!(after_hex([255u8, 122, 46, 90], "#0a141e", Key::Enter), [10, 20, 30, 90]);
    assert_eq!(after_hex([255u8, 122, 46, 90], "#0a141e80", Key::Enter), [10, 20, 30, 128]);
}

#[test]
fn a_click_opens_the_card_and_a_click_outside_closes_it() {
    let (mut screen, mut paint) = (Screen::new(), [10u8, 20, 30]);
    let mut add = |ui: &mut egui::Ui| colour::button(ui, &mut paint, "Paint").rect.center();
    let at = screen.settle(&mut add);
    assert!(!egui::Popup::is_any_open(&screen.ctx));
    screen.click(at, &mut add);
    screen.settle(&mut add);
    assert!(egui::Popup::is_any_open(&screen.ctx), "a click opens it");
    screen.click(pos2(1000.0, 690.0), &mut add);
    screen.settle(&mut add);
    assert!(!egui::Popup::is_any_open(&screen.ctx), "a click outside closes it");
    assert_eq!(paint, [10, 20, 30], "opening and closing it changes nothing");
}

/// What was done to swatches that can be changed, after this.
fn done_to_swatches(modifiers: egui::Modifiers, words: Option<&str>) -> Option<Press> {
    let list = [[200, 30, 20], [0, 0, 0]];
    let mut harness = harness(vec2(800.0, 600.0), None, move |ui, done| {
        let press = Swatches::new(&list, 24.0).edits(&[[200, 30, 20], [9, 9, 9]]).show(ui);
        *done = press.or(*done);
    });
    harness.get_by_label("#000000").click_modifiers(modifiers);
    harness.run_steps(6);
    if let Some(words) = words {
        harness.get_by_label("Hex").click();
        harness.run_steps(3);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        harness.run_steps(2);
        typed(words).into_iter().chain(press(Key::Enter)).for_each(|event| harness.event(event));
        harness.run_steps(5);
    }
    *harness.state()
}

/// What was done to swatches of a palette, after a click with these keys.
fn done_to_a_palette(modifiers: egui::Modifiers) -> Option<Press> {
    let list = [[200, 30, 20], [0, 0, 0]];
    let mut harness = harness(vec2(800.0, 600.0), None, move |ui, done| {
        let press = Swatches::new(&list, 24.0).second().removable().changes().gives(true).moves().show(ui);
        *done = press.or(*done);
    });
    harness.get_by_label("#000000").click_modifiers(modifiers);
    harness.run_steps(3);
    *harness.state()
}

#[test]
fn a_click_on_a_palette_picks_and_the_keys_change_it() {
    assert_eq!(done_to_a_palette(egui::Modifiers::NONE), Some(Press::Pick([0; 3])));
    assert_eq!(done_to_a_palette(egui::Modifiers::SHIFT), Some(Press::Remove(1)));
    assert_eq!(done_to_a_palette(egui::Modifiers::COMMAND | egui::Modifiers::CTRL), Some(Press::Give(1)));
    assert_eq!(done_to_a_palette(egui::Modifiers::ALT), None, "the picker alone changes nothing");
}

#[test]
fn a_swatch_that_is_dragged_past_another_changes_places_with_it() {
    let list = [[200, 30, 20], [0, 0, 0], [9, 9, 9]];
    for (from, to, side, wanted) in [(0, 2, 8.0, Press::Move(0, 2)), (0, 2, -8.0, Press::Move(0, 1)), (2, 0, -8.0, Press::Move(2, 0))] {
        let mut harness = harness(vec2(800.0, 600.0), None, move |ui, done| {
            let press = Swatches::new(&list, 24.0).moves().show(ui);
            *done = press.or(*done);
        });
        let place = |n: usize| ["#c81e14", "#000000", "#090909"][n];
        let from = harness.get_by_label(place(from)).rect().center();
        let to = harness.get_by_label(place(to)).rect().center() + vec2(side, 0.0);
        harness.event(Event::PointerMoved(from));
        harness.run_steps(1);
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        harness.event(button(from, true));
        harness.run_steps(1);
        for part in [0.5, 1.0] {
            harness.event(Event::PointerMoved(from + (to - from) * part));
            harness.run_steps(1);
        }
        harness.event(button(to, false));
        harness.run_steps(2);
        assert_eq!(*harness.state(), Some(wanted));
    }
}

#[test]
fn a_swatch_that_can_be_changed_opens_the_picker_and_alt_picks_it() {
    assert_eq!(done_to_swatches(egui::Modifiers::NONE, None), None, "the picker alone changes nothing");
    assert_eq!(done_to_swatches(egui::Modifiers::NONE, Some("00ff10")), Some(Press::Change(1, [0, 255, 16])));
    assert_eq!(done_to_swatches(egui::Modifiers::ALT, None), Some(Press::Pick([0; 3])));
}

#[test]
fn colours_go_to_hsv_and_back() {
    for colour in [[255, 0, 0], [12, 200, 90], [128, 128, 128], [0, 0, 0], [255, 255, 255]] {
        assert_eq!(rgb_from_hsv(hsv_from_rgb(colour)), colour);
    }
}

#[test]
fn the_ring_reads_hue_anticlockwise_from_the_right() {
    let wheel = Layout::new(pos2(100.0, 100.0), 200.0);
    assert!(close(wheel.hue_at(pos2(190.0, 100.0)), 0.0));
    assert!(close(wheel.hue_at(pos2(100.0, 10.0)), 0.25), "up is a quarter turn");
    assert!(close(wheel.hue_at(pos2(10.0, 100.0)), 0.5));
}

#[test]
fn only_the_ring_and_what_is_in_it_take_a_press() {
    const SIDE: f32 = 200.0;
    let (mut screen, mut hsv) = (Screen::new(), [0.5, 0.5, 0.5]);
    let corner = screen.settle(|ui| {
        let at = ui.cursor().min;
        wheel(ui, &mut hsv, Shape::Square, SIDE);
        at
    });
    let lay = Layout::new(corner + vec2(SIDE, SIDE) / 2.0, SIDE);
    screen.click(corner + vec2(4.0, 4.0), |ui| wheel(ui, &mut hsv, Shape::Square, SIDE));
    assert_eq!(hsv, [0.5; 3], "the corner is free for other controls");
    screen.click(lay.centre - vec2(0.0, (lay.inner + lay.outer) / 2.0), |ui| wheel(ui, &mut hsv, Shape::Square, SIDE));
    assert!(close(hsv[0], 0.25) && hsv[1..] == [0.5, 0.5], "the ring turns the hue only: {hsv:?}");
    screen.click(lay.sv_point(Shape::Square, 1.0, 1.0), |ui| wheel(ui, &mut hsv, Shape::Square, SIDE));
    assert!(close(hsv[0], 0.25) && close(hsv[1], 1.0) && close(hsv[2], 1.0), "right after the ring, the square sets the shade: {hsv:?}");
}

#[test]
fn a_shade_put_in_a_shape_reads_back_the_same_and_the_rest_is_held_on_the_edge() {
    let wheel = Layout::new(pos2(50.0, 50.0), 100.0);
    for shape in [Shape::Square, Shape::Triangle] {
        for (s, v) in [(0.0, 1.0), (1.0, 1.0), (0.5, 0.5), (0.3, 0.8), (1.0, 0.2)] {
            let (s2, v2) = wheel.sv_at(shape, wheel.sv_point(shape, s, v));
            assert!(close(s, s2) && close(v, v2), "{shape:?} {s},{v} came back as {s2},{v2}");
        }
        let (s, v) = wheel.sv_at(shape, pos2(-500.0, 900.0));
        assert!((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&v), "{shape:?}");
    }
}

#[test]
fn a_grey_picked_elsewhere_keeps_the_hue() {
    let mut hsv = [0.6, 1.0, 1.0];
    follow(&mut hsv, [128, 128, 128]);
    assert_eq!((hsv[0], rgb_from_hsv(hsv)), (0.6, [128, 128, 128]));
    follow(&mut hsv, [255, 0, 0]);
    assert_eq!(rgb_from_hsv(hsv), [255, 0, 0]);
}

#[test]
fn a_date_reads_day_first_and_names_another_year() {
    assert_eq!(date::short("2026-12-03", "2026-11-20"), "3 Dec");
    assert_eq!(date::short("2027-01-09", "2026-12-23"), "9 Jan 2027");
    assert_eq!(date::short("next week", "2026-12-23"), "next week");
    assert_eq!(date::shift("2026-12-30", 3), "2027-01-02");
}

#[test]
fn a_month_shows_only_the_weeks_it_needs() {
    // February 2027 starts on a Monday and has 28 days.
    assert_eq!([(2027, 2), (2026, 12), (2026, 8)].map(|month| date::page(month).1), [4, 5, 6]);
    assert!(
        [(2027, 2), (2026, 12), (2026, 8)].iter().all(|month| date::weekday(date::page(*month).0) == 0),
        "every page starts on a Monday"
    );
    assert_eq!((date::month_after((2026, 12)), date::month_before((2027, 1))), ((2027, 1), (2026, 12)));
}

#[test]
fn a_span_takes_one_date_as_that_day_and_puts_two_in_order() {
    assert_eq!(date::span("2026-11-05", ""), date::span("", "2026-11-05"));
    assert_eq!(date::span("2026-11-09", "2026-11-05").map(|(start, end)| end - start), Some(4));
    assert_eq!(date::span("soon", ""), None);
}

#[test]
fn a_click_on_a_day_sets_it() {
    let mut harness =
        harness(vec2(500.0, 500.0), String::from("2026-12-23"), |ui, due: &mut String| drop(date::field(ui, due, "Due", "No date")));
    harness.get_by_label("Due").click();
    harness.run_steps(6);
    harness.get_by_label("Thursday 24 December").click();
    harness.run_steps(6);
    assert_eq!(harness.state(), "2026-12-24");
}

/// The date after its card opened, `words` were typed over what its field held, and then this key.
fn after_typing(words: &str, last: Key) -> String {
    let mut harness =
        harness(vec2(500.0, 500.0), String::from("2026-12-23"), |ui, due: &mut String| drop(date::field(ui, due, "Due", "No date")));
    harness.get_by_label("Due").click();
    harness.run_steps(6);
    harness.get_by_role(egui::accesskit::Role::TextInput).click();
    harness.run_steps(3);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.event(egui::Event::Text(words.into()));
    harness.run_steps(2);
    harness.key_press(last);
    harness.run_steps(6);
    harness.state().clone()
}

#[test]
fn a_typed_date_counts_when_it_is_one() {
    assert_eq!(after_typing("2026-12-30", Key::Enter), "2026-12-30");
    assert_eq!(after_typing("2026-12-30", Key::Escape), "2026-12-23", "Esc drops it");
    for words in ["2026-02-31", "2026-1", "soon"] {
        assert_eq!(after_typing(words, Key::Enter), "2026-12-23", "{words}");
    }
}

/// egui takes the ground away from every number in a menu, and the card of a colour opens like one.
#[test]
fn the_numbers_of_a_colour_card_look_like_fields() {
    let (mut screen, mut paint) = (Screen::new(), [10u8, 20, 30]);
    let mut add = |ui: &mut egui::Ui| colour::button(ui, &mut paint, "Paint").rect.center();
    let at = screen.settle(&mut add);
    screen.click(at, &mut add);
    // The card fades in.
    for _ in 0..5 {
        screen.settle(&mut add);
    }
    let shapes = screen.shapes(|ui| {
        add(ui);
    });
    // Hue, saturation, value and the hex.
    assert_eq!(seen::fills(&shapes, CONTROL).len(), 4);
}
