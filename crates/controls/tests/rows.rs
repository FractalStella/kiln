//! Property rows, vectors, folds and cards: one column of names, nothing cut, nothing that jumps.
mod common;

use common::{Screen, harness, seen};
use egui::{Rect, Shape, Ui, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::colour;
use kiln_controls::property::names_width;
use kiln_controls::section::{self, Fold};
use kiln_controls::{Button, DropDown, Field, Number, Property, Slider, Tick, Vector, tip};
use kiln_look::Icon;
use kiln_look::colours::{AXIS_X, AXIS_Y, AXIS_Z, BAR, CONTROL, DOCK, FIELD, HOVER, TEXT};
use kiln_look::sizes;

fn panel(width: f32) -> Screen {
    Screen::sized(vec2(width, 600.0))
}

#[test]
fn every_kind_of_row_keeps_its_words_on_one_line() {
    let (mut part, mut text, mut empty, mut place) = (0.5f32, String::from("crate"), String::new(), [1.25f32, 2.5, 3.75]);
    let check = |words: &[&str], add: &mut dyn FnMut(&mut Ui)| {
        let texts = seen::texts(&panel(300.0).shapes(add));
        let middle = |word: &&str| {
            texts.iter().find(|(text, _)| text.contains(*word)).unwrap_or_else(|| panic!("no {word} in {texts:?}")).1.center().y
        };
        let middles: Vec<f32> = words.iter().map(middle).collect();
        assert!(middles.iter().all(|y| (y - middles[0]).abs() <= 1.0), "{words:?} stand at {middles:?}");
    };
    check(&["Opacity", "0.50"], &mut |ui| drop(Slider::new(&mut part, 0.0..=1.0, "Opacity").show(ui)));
    check(&["Label", "crate"], &mut |ui| drop(Property::new("Label").show(ui, |ui| Field::line(&mut text, "Label").show(ui))));
    check(&["Label", "Find it"], &mut |ui| drop(Property::new("Label").show(ui, |ui| Field::search(&mut empty, "Find it").show(ui))));
    check(&["Height", "0.5"], &mut |ui| drop(Property::new("Height").show(ui, |ui| Number::new(&mut part, "Height").unit(" m").show(ui))));
    check(&["Position", "1.25", "2.5", "3.75"], &mut |ui| drop(Vector::new("Position", &mut place).unit("m").show(ui)));
    check(&["Follows", "Straight"], &mut |ui| {
        drop(Property::new("Follows").show(ui, |ui| DropDown::new("Follows", "Straight").show(ui, |_| ()).response))
    });
}

#[test]
fn values_start_in_one_column_and_stay_inside_the_panel() {
    for width in [180.0, 260.0, 344.0, 900.0] {
        let (mut a, mut b, mut text) = (0.5f32, 20.0f32, String::new());
        let shapes = panel(width).shapes(|ui| {
            Slider::new(&mut a, 0.0..=1.0, "One").show(ui);
            Slider::new(&mut b, 0.0..=100.0, "A much longer name").show(ui);
            Property::new("Three").show(ui, |ui| Field::line(&mut text, "Three").show(ui));
        });
        let bars = seen::fills(&shapes, CONTROL);
        assert!(bars.len() >= 3, "{width}: {bars:?}");
        for bar in &bars {
            assert!((bar.left() - bars[0].left()).abs() <= 1.0, "{width}: fields start at {bars:?}");
            assert!(bar.right() <= width + 0.5, "{width}: {bar:?} is cut");
        }
    }
}

#[test]
fn a_button_after_a_slider_gets_its_room() {
    let mut part = 0.5f32;
    let end = panel(260.0).settle(|ui| {
        Property::new("Height").show(ui, |ui| {
            Slider::new(&mut part, 0.0..=1.0, "Height").bare().show(ui);
            Button::new("Reset").show(ui).rect.right()
        })
    });
    assert!(end <= 260.5, "the button ends at {end} in a panel of 260");
}

#[test]
fn a_field_as_wide_as_its_column_is_drawn_once() {
    let mut text = String::new();
    let mut page = panel(700.0);
    let drawn = |page: &mut Screen, text: &mut String| {
        let add = |ui: &mut Ui| Property::new("Name").wide().show(ui, |ui| Field::line(text, "Name").width(f32::INFINITY).show(ui).rect);
        let (rect, output) = page.output(vec![], add);
        assert!(output.platform_output.request_discard_reasons.is_empty(), "{:?}", output.platform_output.request_discard_reasons);
        rect
    };
    let first = drawn(&mut page, &mut text);
    assert!(first.width() > 400.0 && drawn(&mut page, &mut text) == first);
}

#[test]
fn a_vector_row_has_an_edge_in_each_axis_colour_and_sets_one_number() {
    let mut place = [0.0f32; 3];
    let shapes = panel(300.0).shapes(|ui| drop(Vector::new("Scale", &mut place).show(ui)));
    let edges: Vec<f32> = [AXIS_X, AXIS_Y, AXIS_Z].iter().map(|colour| seen::fills(&shapes, *colour)[0].left()).collect();
    assert!(edges[0] < edges[1] && edges[1] < edges[2], "{edges:?}");
}

#[test]
fn no_field_is_darker_than_what_it_stands_on() {
    let light = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    for ground in [DOCK, BAR, HOVER] {
        assert!(light(FIELD) > light(ground), "{ground:?}");
    }
}

#[test]
fn the_names_give_way_first_in_a_narrow_panel() {
    assert_eq!(names_width(1000.0), names_width(2000.0), "never wider than it needs");
    assert!(names_width(260.0) > 80.0);
    assert!(names_width(200.0) < names_width(260.0));
    assert_eq!(names_width(100.0), 0.0);
}

#[test]
fn a_changed_setting_has_a_dot_and_its_value_stays_in_place() {
    let [plain, changed] = [false, true].map(|changed| {
        let mut part = 0.5f32;
        let shapes = panel(300.0).shapes(|ui| {
            Property::new("A very long name of a setting")
                .changed(changed)
                .show(ui, |ui| Slider::new(&mut part, 0.0..=1.0, "It").bare().show(ui));
        });
        let dots = shapes.iter().filter(|shape| matches!(shape, Shape::Circle(_))).count();
        (dots, seen::texts(&shapes).into_iter().find(|(text, _)| text == "0.50").expect("the value").1)
    });
    assert_eq!(changed.0, plain.0 + 1);
    assert_eq!(changed.1, plain.1);
}

#[test]
fn a_row_with_a_line_about_it_keeps_to_its_width() {
    let (high, past) = panel(400.0).settle(|ui| {
        let (right, top) = (ui.max_rect().right(), ui.cursor().top());
        let about = "A line about it that is long enough to wrap in half of a narrow page";
        Property::new("A name").about(about).show(ui, |ui| ui.label("On"));
        (ui.cursor().top() - top, ui.min_rect().right() - right)
    });
    assert!(high >= 2.0 * sizes::CONTROL && past <= 0.5, "{high} high, {past} past");
}

#[test]
fn a_fold_opens_on_a_click_and_remembers_it() {
    let mut harness = harness(vec2(300.0, 400.0), false, |ui, open: &mut bool| {
        *open = Fold::new("Advanced").show(ui, |ui| ui.label("inside")).body.is_some();
    });
    assert!(!harness.state(), "folded until asked");
    for want in [true, false, true] {
        harness.get_by_label("Advanced").click();
        harness.run_steps(20);
        assert_eq!(*harness.state(), want);
    }
}

#[test]
fn something_elsewhere_can_unfold_it() {
    let mut screen = Screen::new();
    let mut open = |now: bool| screen.settle(|ui| Fold::new("Rare").unfold(now).head(ui));
    assert_eq!([open(false), open(true), open(false)], [false, true, true], "it stays open until it is folded");
}

#[test]
fn cards_keep_their_texts_apart() {
    let mut screen = panel(300.0);
    let mut open = true;
    let mut cards = |ui: &mut Ui| {
        section::card(ui, "Graphics", "Quality presets", Icon::Image, |ui| {
            Property::new("Sharpness").about("How sharp").show(ui, |ui| ui.label("high"));
        });
        section::card_that_folds(ui, &mut open, "Look", "Colours", Icon::Light, |ui| ui.label("body"));
        section::item_card(ui, Icon::Plug, TEXT, true, |ui| ui.label("A plugin"));
        section::group(ui, |ui| ui.label("Grouped"));
    };
    screen.settle(&mut cards);
    let (_, out) = screen.output(vec![], &mut cards);
    assert!(seen::overlaps(&out).is_empty(), "{:?}", seen::overlaps(&out));
    assert!(seen::texts(&seen::flat(&out)).len() >= 7);
}

#[test]
fn a_greyed_group_takes_the_room_of_a_live_one() {
    let mut on = true;
    let mut after = |live: bool| {
        Screen::new().settle(|ui| {
            tip::group_on_if(ui, live, "Pick a layer first", |ui| {
                Button::new("Merge").show(ui);
                Tick::new(&mut on, "Keep both").show(ui);
            });
            ui.cursor().min
        })
    };
    assert_eq!(after(true), after(false));
}

/// Tool bars and rows stand on one line, whatever kinds of buttons are in them.
#[test]
fn buttons_of_a_row_stand_on_one_line_and_have_one_height() {
    let mut on = true;
    let rects: Vec<Rect> = Screen::new().settle(|ui| {
        ui.horizontal(|ui| {
            let keys = Button::new("Save").with_icon(Icon::Save).keys("Ctrl+S").show(ui);
            let wide = Button::new("Wide").width(120.0).show(ui);
            let all = [
                Button::new("Plain"),
                Button::main("Main"),
                Button::quiet("Quiet"),
                Button::new("Red").removes(),
                Button::new("On").chosen(true),
            ];
            let mut rects: Vec<Rect> = all.into_iter().map(|button| button.show(ui).rect).collect();
            rects.extend([
                keys.rect,
                wide.rect,
                Tick::new(&mut on, "Tick").show(ui).rect,
                DropDown::new("List", "Normal").show(ui, |_| ()).response.rect,
            ]);
            rects
        })
        .inner
    });
    for rect in &rects {
        assert!((rect.height() - sizes::CONTROL).abs() <= 1.0, "{rect:?}");
        assert!((rect.center().y - rects[0].center().y).abs() <= 0.5, "{rect:?} is not level with {:?}", rects[0]);
    }
}

#[test]
fn a_row_of_swatches_is_as_tall_as_any_other() {
    let list = [[200, 60, 40], [40, 160, 90], [60, 90, 200]];
    let heights = panel(400.0).settle(|ui| {
        let mut colour = [200, 60, 40];
        let swatches = Property::new("Colour").show_row(ui, |ui| colour::choice(ui, &list, &mut colour)).response.rect.height();
        let slider =
            Property::new("Size").show_row(ui, |ui| Slider::new(&mut 0.5, 0.0..=1.0, "Size").bare().show(ui)).response.rect.height();
        let alone = ui.scope(|ui| colour::choice(ui, &list, &mut colour)).response.rect.height();
        let many = ui.scope(|ui| colour::Swatches::new(&list, 16.0).show(ui)).response.rect.height();
        [swatches, slider, alone, many]
    });
    assert_eq!(heights, [22.0; 4]);
}
