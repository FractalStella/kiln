//! The bars: where things stand on them, what they do in a narrow window, and that nothing on them moves by itself.
#[path = "../../controls/tests/common/mod.rs"]
mod common;

use common::{Screen, harness, seen};
use egui::accesskit::Role;
use egui::{Key, Rect, Ui, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::Button;
use kiln_look::Icon;
use kiln_look::colours::{BAR, DANGER, DOCK, TEXT};
use kiln_panels::bar::{self, End, Pending, Slots, Strip};

fn buttons(ui: &mut Ui, names: &[&str]) {
    for name in names {
        Button::quiet(*name).show(ui);
    }
}

/// Where a button is.
fn place<S>(test: &egui_kittest::Harness<S>, name: &str) -> Rect {
    test.get_by_role_and_label(Role::Button, name).rect()
}

fn module(size: Vec2) -> egui_kittest::Harness<'static, ()> {
    harness(size, (), |ui, _| {
        let slots = Slots::new()
            .left(|ui| buttons(ui, &["Open", "Save", "Export"]))
            .middle(|ui| buttons(ui, &["Play"]))
            .right(|ui| buttons(ui, &["Publish", "Share"]));
        bar::module(ui, "module", slots);
    })
}

#[test]
fn the_middle_of_a_bar_is_in_the_middle_and_the_right_ends_at_the_edge() {
    let test = module(vec2(1000.0, 300.0));
    // The screen of a test has a border of 8, the bar one of 8 too.
    assert_eq!((place(&test, "Open").left(), place(&test, "Publish").right()), (16.0, 984.0));
    assert!((place(&test, "Play").center().x - 500.0).abs() < 1.0);
    assert!(place(&test, "Share").right() < place(&test, "Publish").left(), "the main one stands at the end");
}

#[test]
fn a_bar_without_room_takes_more_lines_and_cuts_nothing() {
    let names = ["Open", "Save", "Export", "Play", "Publish", "Share"];
    for width in (90..700).step_by(20) {
        let test = module(vec2(width as f32, 400.0));
        let places = names.map(|name| place(&test, name));
        for (i, a) in places.iter().enumerate() {
            assert!(a.left() >= 8.0 && a.right() <= width as f32 - 8.0, "{} at {width}: {a:?}", names[i]);
            for (j, b) in places.iter().enumerate().skip(i + 1) {
                assert!(!a.shrink(0.5).intersects(b.shrink(0.5)), "{} on {} at {width}", names[i], names[j]);
            }
        }
    }
}

#[test]
fn a_bar_stands_still_once_drawn() {
    for width in [120.0, 240.0, 330.0, 400.0, 900.0] {
        let mut test = module(vec2(width, 400.0));
        let before = ["Open", "Play", "Share"].map(|name| place(&test, name));
        for _ in 0..4 {
            test.step();
            assert_eq!(["Open", "Play", "Share"].map(|name| place(&test, name)), before, "at {width}");
        }
    }
}

#[test]
fn a_folding_bar_shows_less_when_narrow_and_opens_again() {
    let draw = |ui: &mut Ui, long: &mut bool| {
        bar::folding(ui, "tools", *long, 2, |ui, end, fold| match (end, fold) {
            (End::Left, 0) if *long => buttons(ui, &["A long name for a tool", "Another long name"]),
            (End::Left, 0) => buttons(ui, &["Short"]),
            (End::Left, _) => {
                Button::icon(Icon::Menu, "Tools").show(ui);
            }
            (End::Right, _) => buttons(ui, &["End"]),
        });
    };
    let mut test = harness(vec2(300.0, 200.0), true, draw);
    assert!(test.query_by_label("Tools").is_some() && test.query_by_label("A long name for a tool").is_none());
    *test.state_mut() = false;
    test.run_steps(3);
    assert!(test.query_by_label("Short").is_some(), "with less on it there is room");
    let test = harness(vec2(600.0, 200.0), true, draw);
    assert!(test.query_by_label("A long name for a tool").is_some());
}

#[test]
fn a_strip_has_the_colour_and_the_place_it_is_given() {
    let mut screen = Screen::new();
    let shapes = screen.shapes(|ui| {
        Strip::top("a").show(ui, |ui| ui.label("Top"));
        Strip::bottom("b").of_panel().padded().show(ui, |ui| ui.label("Under"));
        Strip::bottom("c").bare().row(ui, |ui| buttons(ui, &["Add", "Delete"]));
    });
    let words = seen::texts(&shapes);
    let at = |name: &str| words.iter().find(|(text, _)| text == name).unwrap().1;
    let (top, under) = (seen::fills(&shapes, BAR), seen::fills(&shapes, DOCK));
    assert!(top.iter().any(|fill| fill.contains_rect(at("Top")) && fill.top() == 0.0), "{top:?}");
    assert!(under.iter().any(|fill| fill.contains_rect(at("Under")) && fill.bottom() == 700.0), "{under:?}");
    assert!(at("Add").bottom() < at("Under").top() && (at("Add").center().y - at("Delete").center().y).abs() < 0.1);
}

#[derive(Default)]
struct Change {
    pending: bool,
    asked: Vec<Pending>,
    two_lines: bool,
    text: String,
    work: f32,
}

fn tool_bar() -> egui_kittest::Harness<'static, Change> {
    harness(vec2(700.0, 300.0), Change { pending: true, ..Default::default() }, |ui, change| {
        let tool = bar::Tool::new(Icon::Crop, "Crop", TEXT).pending(change.pending).view(|ui| buttons(ui, &["100 %"]));
        let names: &[&str] = if change.two_lines { &["Many values here"; 6] } else { &["Ratio"] };
        let asked = tool.values(|ui| buttons(ui, names)).switches(|ui| buttons(ui, &["Grid"])).show(ui, "tool");
        change.asked.extend(asked);
        change.work = ui.cursor().top();
        kiln_controls::Field::line(&mut change.text, "A field").show(ui);
    })
}

#[test]
fn the_bar_of_a_tool_has_everything_in_one_order() {
    let test = tool_bar();
    let left = ["Ratio", "Grid", "Cancel", "Apply", "100 %"].map(|name| place(&test, name).left());
    assert!(left.is_sorted(), "{left:?}");
    assert!(test.get_by_label("Crop").rect().right() < left[0]);
}

#[test]
fn a_change_that_waits_is_applied_or_cancelled_by_button_or_key() {
    let mut test = tool_bar();
    test.get_by_role_and_label(Role::Button, "Apply").click();
    test.run_steps(2);
    let press = |test: &mut egui_kittest::Harness<'static, Change>, key: Key| {
        test.key_press(key);
        test.run_steps(2);
    };
    press(&mut test, Key::Escape);
    press(&mut test, Key::Enter);
    assert_eq!(std::mem::take(&mut test.state_mut().asked), [Pending::Apply, Pending::Cancel, Pending::Apply]);
    test.get_by_label("A field").focus();
    test.run_steps(2);
    press(&mut test, Key::Enter);
    assert!(test.state().asked.is_empty(), "the key was for the field");
    test.state_mut().pending = false;
    test.run_steps(2);
    press(&mut test, Key::Escape);
    assert!(test.state().asked.is_empty() && test.query_by_role_and_label(Role::Button, "Apply").is_none());
}

#[test]
fn the_work_stays_where_it_is_when_a_tool_needs_fewer_lines() {
    let mut test = tool_bar();
    let one = test.state().work;
    test.state_mut().two_lines = true;
    test.run_steps(3);
    let two = test.state().work;
    assert!(two > one + 20.0);
    test.state_mut().two_lines = false;
    test.run_steps(3);
    assert_eq!(test.state().work, two);
}

#[test]
fn facts_do_not_push_each_other() {
    let mut test = harness(vec2(700.0, 300.0), "1000 layers".to_string(), |ui, words| {
        bar::status(
            ui,
            "status",
            |ui| {
                bar::fact(ui, "layers", words);
                bar::fact_in(ui, "errors", "2 errors", DANGER);
            },
            |ui| {
                bar::fact(ui, "zoom", "100 %");
            },
        );
    });
    let place = |test: &egui_kittest::Harness<String>, name: &str| test.get_by_label(name).rect();
    let before = place(&test, "2 errors");
    *test.state_mut() = "1 layer".into();
    test.run_steps(2);
    assert_eq!(place(&test, "2 errors"), before);
    assert_eq!(place(&test, "100 %").right(), 684.0);
    assert!(before.top() > 250.0);
}

#[test]
fn a_message_goes_by_itself() {
    let mut screen = Screen::new();
    let shows = |screen: &mut Screen, words: &str, seconds: usize| {
        let mut texts = Vec::new();
        for _ in 0..=(seconds * 60) {
            let out = screen.output(vec![], |ui| bar::message(ui, words, TEXT)).1;
            texts = seen::texts(&seen::flat(&out));
        }
        !texts.is_empty()
    };
    assert!(shows(&mut screen, "Saved", 1));
    assert!(!shows(&mut screen, "Saved", 5));
    assert!(shows(&mut screen, "Exported", 1));
    assert!(!shows(&mut screen, "", 0));
    assert!(shows(&mut screen, "Exported", 1), "after none it can be said again");
}

#[test]
fn a_long_hint_is_cut_to_the_room() {
    let mut screen = Screen::sized(vec2(200.0, 200.0));
    screen.settle(|ui| {
        bar::hint(ui, "Click where the first corner goes, then where the second one goes");
    });
    let out = screen.output(vec![], |ui| {
        bar::hint(ui, "Click where the first corner goes, then where the second one goes");
    });
    assert!(seen::cut_off(&out.1).is_empty());
}
