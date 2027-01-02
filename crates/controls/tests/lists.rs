//! Lists, tabs and what a list looks like in each of its modes.
mod common;

use common::{Screen, harness};
use egui::{Event, Id, Rect, Sense, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_controls::list::row::{PICTURE, Part, Row, picture, range_between, rename};
use kiln_controls::list::view::{ListMode, cells, fitted, parts};
use kiln_controls::scroll::{bars_beside, beside_bar};
use kiln_controls::tabs::{self, Document, Joins, Panel};
use kiln_look::colours::{BAR, DOCK, PANEL_HEADER};
use kiln_look::sizes::ROW;

const MODES: [ListMode; 3] = [ListMode::Tiles, ListMode::Strokes, ListMode::Names];

#[test]
fn tiles_drop_a_column_before_a_tile_gets_narrower_than_its_minimum() {
    let (gap, least) = (8.0, cells(ListMode::Tiles, 1.0, 8.0));
    assert_eq!((least.cols, least.cell.x), (1, 1.0), "a dock narrower than a tile still has one column");
    let mut before = 0;
    let mut narrowest = f32::MAX;
    for room in 200..900 {
        let now = cells(ListMode::Tiles, room as f32, gap);
        assert!(now.cols >= before, "{room}");
        assert!((now.cols as f32 * (now.cell.x + gap) - gap - room as f32).abs() < now.cols as f32, "the tiles fill {room}");
        (before, narrowest) = (now.cols, narrowest.min(now.cell.x));
    }
    assert!(before > 3 && narrowest > 60.0, "{before} columns, {narrowest} wide");
}

#[test]
fn rows_fill_the_width_and_names_are_the_shortest() {
    let (names, strokes) = (cells(ListMode::Names, 300.0, 8.0), cells(ListMode::Strokes, 300.0, 8.0));
    assert_eq!((names.cols, strokes.cols, names.cell.x, strokes.cell.x), (1, 1, 300.0, 300.0));
    assert!(names.cell.y < strokes.cell.y);
}

#[test]
fn only_names_have_no_preview_and_a_name_stops_before_the_icon_after_it() {
    for mode in MODES {
        let cell = Rect::from_min_size(pos2(10.0, 20.0), cells(mode, 300.0, 8.0).cell);
        let at = parts(mode, cell);
        assert_eq!((at.preview.is_some(), mode.preview().is_some()), (mode.previews(), mode.previews()));
        assert!(at.name_at.x < at.trailing.x);
        assert!(at.preview.is_none_or(|preview| cell.contains_rect(preview)), "{}", mode.label());
    }
}

#[test]
fn a_preview_shrinks_to_fit_and_never_grows() {
    assert_eq!(fitted(vec2(200.0, 100.0), vec2(100.0, 100.0)), vec2(100.0, 50.0));
    assert_eq!(fitted(vec2(100.0, 200.0), vec2(100.0, 100.0)), vec2(50.0, 100.0));
    assert_eq!(fitted(vec2(40.0, 20.0), vec2(100.0, 100.0)), vec2(40.0, 20.0));
}

#[test]
fn a_row_picture_keeps_its_square_with_or_without_a_picture() {
    let sizes =
        Screen::new().settle(|ui| [None, Some((egui::TextureId::default(), vec2(200.0, 20.0)))].map(|it| picture(ui, it).rect.size()));
    assert_eq!(sizes, [vec2(PICTURE, PICTURE); 2]);
}

#[test]
fn shift_click_takes_everything_between() {
    let order = ["a", "b", "c", "d"];
    assert_eq!(range_between(&order, "b", "d"), ["b", "c", "d"]);
    assert_eq!(range_between(&order, "d", "b"), ["b", "c", "d"], "upwards too, still in the order of the list");
    assert_eq!(range_between(&order, "c", "c"), ["c"]);
    assert_eq!(range_between(&[1, 2, 3], 9, 2), [2], "a row that is gone leaves only the clicked one");
    assert_eq!(range_between(&[1, 2, 3], 1, 9), [9]);
    assert_eq!(range_between(&[], 1, 2), [2]);
}

#[test]
fn a_row_answers_to_clicks_on_it_and_on_its_fold() {
    let mut harness = harness(vec2(300.0, 200.0), (0, 0), |ui, (rows, folds): &mut (usize, usize)| {
        let out = Row::new(Id::unique("sky"), "Sky").fold(Some(true)).show(ui, |_, _: Part| ());
        *rows += usize::from(out.row.clicked());
        *folds += usize::from(out.fold_clicked);
    });
    let row = harness.get_by_label("Sky").rect();
    let click = |harness: &mut egui_kittest::Harness<'_, (usize, usize)>, at| {
        harness.hover_at(at);
        harness.step();
        for pressed in [true, false] {
            harness.event(common::button(at, pressed));
            harness.step();
        }
    };
    click(&mut harness, row.right_center() - vec2(60.0, 0.0));
    assert_eq!(*harness.state(), (1, 0));
    let left = (0..60).step_by(4).map(|x| row.left_center() + vec2(x as f32, 0.0));
    for at in left {
        click(&mut harness, at);
        if harness.state().1 > 0 {
            break;
        }
    }
    assert_eq!(harness.state().1, 1, "no place in front of the name folds it");
}

#[test]
fn a_row_has_room_for_a_line_over_its_name() {
    let mut screen = Screen::new();
    let shapes = screen.shapes(|ui| _ = Row::new(Id::unique("sky"), "Sky").above("50 %", DOCK).height(2.0 * ROW).show(ui, |_, _: Part| ()));
    let at = |words: &str| {
        let text = shapes.iter().find_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text() == words => Some(text.visual_bounding_rect()),
            _ => None,
        });
        text.unwrap_or_else(|| panic!("{words} is not drawn"))
    };
    let (above, name) = (at("50 %"), at("Sky"));
    assert!(above.top() < name.top() && above.left() == name.left(), "{above:?} {name:?}");
}

/// What is left of a name after these keys: the new one when it was taken.
fn renamed(keys: Vec<Vec<Event>>) -> (Option<String>, String) {
    let (mut screen, mut words, mut taken) = (Screen::new(), String::from("Sky"), None);
    for events in [vec![vec![], vec![], vec![]], keys, vec![vec![]]].concat() {
        screen.draw(events, |ui| {
            if taken.is_none() {
                taken = rename(ui, Id::unique("rename"), &mut words, "Sky");
            }
        });
    }
    (taken, words)
}

#[test]
fn enter_takes_a_new_name() {
    let (taken, _) = renamed(vec![common::typed("Clouds"), common::press(egui::Key::Enter)]);
    assert_eq!(taken.as_deref(), Some("Clouds"));
}

#[test]
fn a_list_keeps_its_width_when_it_grows_past_its_room() {
    let mut screen = Screen::sized(vec2(400.0, 300.0));
    let mut width = |rows: usize| {
        screen.settle(|ui| {
            let expected = beside_bar(ui, ui.available_width(), 0.0);
            let area = egui::ScrollArea::vertical().auto_shrink(false);
            let real = area.show(ui, |ui| {
                let width = ui.available_width();
                ui.allocate_space(vec2(10.0, ROW * rows as f32));
                width
            });
            (real.inner, expected)
        })
    };
    let (short, long) = (width(2), width(200));
    assert_eq!(short, long);
    assert_eq!(short.0, short.1, "`beside_bar` says what the list really gets");
}

#[test]
fn a_sideways_area_keeps_its_bars_beside_the_content() {
    let (inner, outer) = Screen::sized(vec2(400.0, 300.0)).settle(|ui| {
        let outer = ui.available_height();
        bars_beside(ui);
        let area = egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| ui.allocate_space(vec2(900.0, 900.0)));
        (area.inner_rect.height(), outer)
    });
    assert!(inner < outer, "the bar below has room of its own: {inner} of {outer}");
}

#[test]
fn a_long_name_does_not_widen_a_tab_past_its_limit_and_marks_have_their_own_room() {
    Screen::sized(vec2(400.0, 300.0)).settle(|ui| {
        let width = |doc: Document| tabs::document_width(ui.painter(), &doc);
        let (long, longer) = ("long name ".repeat(20), "long name ".repeat(90));
        assert_eq!(width(Document { name: &long, ..Document::default() }), width(Document { name: &longer, ..Document::default() }));
        let plain = Document { name: "Forest", ..Document::default() };
        assert!(width(Document { unsaved: true, ..plain }) > width(plain));
        assert!(width(Document { close: Some("Close"), ..plain }) > width(plain));
        assert!(
            width(Document { close: Some("Close"), window: Some("Move it"), ..plain }) > width(Document { close: Some("Close"), ..plain })
        );
    });
}

#[test]
fn the_open_tab_has_the_colour_of_what_it_opens() {
    assert_eq!((Joins::Panel.colour(), Joins::Document.colour()), (DOCK, BAR));
    let light = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    assert!(light(DOCK) > light(PANEL_HEADER) && light(BAR) > light(PANEL_HEADER));
}

#[test]
fn a_click_opens_a_tab_and_its_cross_closes_it() {
    let mut harness = harness(vec2(600.0, 200.0), (0, 0, None), |ui, (opened, closed, panel): &mut (usize, usize, Option<usize>)| {
        tabs::strip(ui, |ui| {
            let doc = Document { name: "Forest.png", open: false, unsaved: true, close: Some("Close"), window: None };
            let out = tabs::document(ui, &doc, |_, _| ());
            *opened += usize::from(out.tab.clicked());
            *closed += usize::from(out.closed);
        });
        tabs::strip(ui, |ui| {
            let one = |name| Panel { name, count: 0, alert: false, tip: "" };
            *panel = tabs::panels(ui, &[one("Layers"), one("History")], 0).or(*panel);
        });
    });
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    harness.get_by_label("History").click();
    harness.run_steps(3);
    assert_eq!(*harness.state(), (0, 1, Some(1)));
    harness.get_by_label_contains("Forest").click();
    harness.run_steps(3);
    assert_eq!(harness.state().0, 1);
}

/// In a strip with more tabs than fit, an opened document comes into sight, also when it was closed and opened again.
/// With two open side by side the strip stays where it was scrolled.
#[test]
fn an_opened_document_is_scrolled_into_sight_once() {
    let mut screen = Screen::sized(vec2(300.0, 200.0));
    let mut left_of = |names: &[&str], open: &[&str], wheel: f32| {
        let mut left = std::collections::HashMap::new();
        // Long enough for the scrolling to end.
        for frame in 0..120 {
            let mut events = vec![Event::PointerMoved(pos2(100.0, 10.0))];
            if frame == 0 && wheel != 0.0 {
                events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(wheel, 0.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                    source: egui::MouseWheelSource::Unknown,
                });
            }
            screen.draw(events, |ui| {
                tabs::strip(ui, |ui| {
                    tabs::scroll(ui, "tabs", |ui| {
                        for name in names {
                            let doc = Document { name, open: open.contains(name), ..Default::default() };
                            left.insert(name.to_string(), tabs::document(ui, &doc, |_, _| {}).tab.rect.left());
                        }
                    })
                });
            });
        }
        left
    };
    let all = ["first one", "second one", "third one", "fourth one", "fifth one", "last one"];
    let seen = |x: f32| (0.0..300.0).contains(&x);
    assert!(seen(left_of(&all, &["last one"], 0.0)["last one"]));
    assert!(seen(left_of(&all[..5], &["first one"], 0.0)["first one"]));
    assert!(seen(left_of(&all, &["last one"], 0.0)["last one"]), "opened again");
    let both = ["first one", "last one"];
    let before = left_of(&all, &both, 0.0)["first one"];
    let scrolled = left_of(&all, &both, -60.0)["first one"];
    assert!(scrolled < before, "the wheel scrolls it");
    assert_eq!(left_of(&all, &both, 0.0)["first one"], scrolled, "it stays where it is");
}

#[test]
fn a_place_drawn_by_hand_has_its_name() {
    let harness =
        harness(vec2(200.0, 100.0), (), |ui, _| drop(kiln_controls::by_hand::area(ui, vec2(50.0, 20.0), Sense::click(), "Curve point")));
    harness.get_by_label("Curve point");
}

/// The row can go away in the middle of a rename: a filter, a folder that closes.
#[test]
fn a_rename_that_was_left_starts_with_the_keyboard_again() {
    let (mut screen, mut words) = (Screen::new(), String::from("Sky"));
    let mut draw = |events, shown: bool| {
        screen.draw(events, |ui| shown.then(|| rename(ui, Id::unique("rename"), &mut words, "Sky")));
    };
    for shown in [true, true, false, false, true, true] {
        draw(vec![], shown);
    }
    draw(common::typed("Clouds"), true);
    draw(vec![], true);
    assert_eq!(words, "Clouds");
}

#[test]
fn what_follows_the_tabs_stands_close_to_them() {
    let gap = Screen::sized(vec2(600.0, 200.0)).settle(|ui| {
        tabs::strip(ui, |ui| {
            let doc = Document { name: "Forest", open: true, ..Default::default() };
            let tab = tabs::scroll(ui, "tabs", |ui| tabs::document(ui, &doc, |_, _| {}).tab.rect);
            kiln_controls::Button::icon(kiln_look::Icon::Plus, "Open").show(ui).rect.left() - tab.right()
        })
    });
    assert!((0.0..=8.0).contains(&gap), "{gap}");
}

#[test]
fn an_eye_says_whether_the_thing_is_shown() {
    let says = |shown: bool| {
        let harness = harness(vec2(100.0, 100.0), shown, |ui, shown: &mut bool| drop(kiln_controls::button::eye(ui, shown, "Show")));
        harness.get_by_label("Show").accesskit_node().toggled()
    };
    assert_ne!(says(true), says(false));
}
