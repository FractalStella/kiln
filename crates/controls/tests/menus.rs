//! Menus and drop-downs: where they open, and what they pick.
mod common;

use common::{SCREEN, Screen, harness, press, typed};
use egui::{Event, Id, Key, PointerButton, Popup, Rect, Sense, Ui, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_controls::menu::{self, Item};
use kiln_controls::menu::{Found, find};
use kiln_controls::{Button, DropDown};
use kiln_look::Icon;
use kiln_look::sizes::{MENU_ROW, TOP_BAR, gap};

const MANY: usize = 60;

fn rows(ui: &mut Ui, count: usize) {
    for i in 0..count {
        Item::new(format!("Row {i}")).icon(Icon::Plus).keys("Ctrl+N").show(ui);
    }
}

/// Where a menu of `count` rows stands under (or beside) a button at `at`, in each of its frames.
fn opened(at: Rect, count: usize, beside: bool, frames: usize) -> Vec<Rect> {
    let mut screen = Screen::new();
    let mut places = Vec::new();
    for frame in 0..frames {
        // Later the pointer rests on a row, which must change nothing.
        let events = if frame == 20 { vec![Event::PointerMoved(at.center_bottom() + vec2(0.0, 50.0))] } else { vec![] };
        screen.draw(events, |ui| {
            let button = ui.interact(at, Id::unique("button"), Sense::click());
            if frame == 0 {
                Popup::open_id(ui.ctx(), Popup::default_response_id(&button));
            }
            let menu = menu::under(&button).stays_open();
            let menu = if beside { menu.beside() } else { menu };
            menu.show(|ui| {
                rows(ui, count);
                Item::tick(&mut true, "Grid").show(ui);
                Item::new("Open recent").sub(ui, |ui| Item::new("One").show(ui));
            });
            let place = ui.memory(|m| m.area_rect(Popup::default_response_id(&button)));
            places.push(place.unwrap_or(Rect::NOTHING));
        });
    }
    places
}

fn button_at(x: f32, y: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(60.0, 22.0))
}

#[test]
fn a_menu_opens_below_unless_only_above_has_room() {
    let (high, low) = (button_at(100.0, 60.0), button_at(100.0, 660.0));
    assert!(opened(high, 5, false, 6)[5].top() >= high.bottom() - 4.0);
    assert!(opened(low, 5, false, 6)[5].bottom() <= low.top() + 4.0);
}

#[test]
fn a_tall_menu_stays_in_the_window_and_off_the_top_bar() {
    for at in [button_at(10.0, 40.0), button_at(500.0, 340.0), button_at(960.0, 670.0)] {
        for beside in [false, true] {
            let place = opened(at, MANY, beside, 8)[7];
            assert!(place.height() > 200.0, "{at:?}: only {place:?}");
            assert!(Rect::from_min_size(pos2(0.0, 0.0), SCREEN).contains_rect(place), "{at:?}: {place:?} leaves the window");
            assert!(place.top() >= TOP_BAR - 1.0, "{at:?}: {place:?} covers the top bar");
        }
    }
}

#[test]
fn a_short_menu_is_compact_and_starts_at_its_button() {
    let at = button_at(100.0, 100.0);
    let place = opened(at, 5, false, 6)[5];
    assert!((place.top() - at.bottom()).abs() < 12.0 && (place.left() - at.left()).abs() < 12.0, "{place:?}");
    // The five rows, the tick and the menu inside.
    assert!(place.height() < 7.0 * (MENU_ROW + gap::XS) + 24.0, "{place:?} is taller than its rows");
}

#[test]
fn an_open_menu_never_changes_size_by_itself() {
    let places = opened(button_at(100.0, 100.0), MANY, false, 120);
    let settled = places[3].size();
    assert!(places[3..].iter().all(|place| (place.size() - settled).length() < 0.5), "from {settled:?} to {:?}", places.last());
}

/// Clicks at a place with a button of the mouse.
fn click<S>(harness: &mut egui_kittest::Harness<'_, S>, at: egui::Pos2, button: PointerButton) {
    harness.hover_at(at);
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() });
        harness.step();
    }
    harness.run_steps(6);
}

#[test]
fn a_right_click_menu_low_in_the_window_keeps_its_last_rows() {
    let mut harness = harness(SCREEN, (), |ui, _| {
        let canvas = ui.interact(ui.max_rect(), Id::unique("canvas"), Sense::click());
        menu::right_click(&canvas, |ui| rows(ui, 12));
    });
    click(&mut harness, pos2(500.0, 650.0), PointerButton::Secondary);
    let last = harness.get_by_label_contains("Row 11").rect();
    assert!(last.bottom() <= SCREEN.y, "{last:?}");
}

#[test]
fn a_right_click_on_a_drop_down_opens_only_its_own_menu() {
    for (button, open, closed) in
        [(PointerButton::Secondary, "Back to default", "Darken"), (PointerButton::Primary, "Darken", "Back to default")]
    {
        let mut harness = harness(vec2(400.0, 400.0), false, |ui, is_open: &mut bool| {
            let list = DropDown::new("Blend", "Normal").show(ui, |ui| Item::new("Darken").show(ui));
            menu::right_click(&list.response, |ui| Item::new("Back to default").icon(Icon::Undo).show(ui));
            *is_open = menu::is_open_on(&list.response);
        });
        let at = harness.get_by_label("Blend").rect().center();
        assert!(!harness.state());
        click(&mut harness, at, button);
        assert!(harness.query_by_label(open).is_some(), "{button:?} did not open {open}");
        assert!(harness.query_by_label(closed).is_none(), "{button:?} opened {closed} too");
        assert!(harness.state());
    }
}

#[test]
fn a_menu_sets_ticks_and_choices_and_closes() {
    let mut harness = harness(vec2(400.0, 400.0), (false, 0), |ui, (grid, mode): &mut (bool, usize)| {
        Button::new("View").menu(ui, |ui| {
            Item::tick(grid, "Grid").show(ui);
            for (i, name) in ["Normal", "Multiply"].into_iter().enumerate() {
                Item::new(name).choose(ui, mode, i);
            }
            Item::new("Paste").on_if(false).why_off("Nothing was copied").show(ui);
        });
    });
    for (item, want) in [("Grid", (true, 0)), ("Multiply", (true, 1)), ("Paste", (true, 1))] {
        harness.get_by_label("View").click();
        harness.run_steps(6);
        harness.get_by_label(item).click();
        harness.run_steps(6);
        assert_eq!(*harness.state(), want, "{item}");
        if item != "Paste" {
            assert!(harness.query_by_label(item).is_none(), "{item} left the menu open");
        }
    }
}

#[test]
fn a_menu_that_stays_open_keeps_open() {
    let mut harness = harness(vec2(400.0, 400.0), false, |ui, grid: &mut bool| {
        Button::new("View").menu_that_stays(ui, |ui| Item::tick(grid, "Grid").show(ui));
    });
    harness.get_by_label("View").click();
    harness.run_steps(6);
    for want in [true, false] {
        harness.get_by_label("Grid").click();
        harness.run_steps(6);
        assert_eq!(*harness.state(), want);
    }
}

#[test]
fn a_drop_down_picks_and_says_when_it_changed() {
    let mut harness = harness(vec2(400.0, 400.0), ('a', 0), |ui, (value, changes): &mut (char, usize)| {
        *changes += usize::from(DropDown::of(ui, "Letter", value, &[('a', "First"), ('b', "Second")]).changed());
    });
    for (pick, want) in [("Second", ('b', 1)), ("Second", ('b', 1)), ("First", ('a', 2))] {
        harness.get_by_label("Letter").click();
        harness.run_steps(6);
        let row = harness.get_all_by_label(pick).last().unwrap();
        row.click();
        harness.run_steps(6);
        assert_eq!(*harness.state(), want, "{pick}");
    }
}

/// What Enter picks after typing `words` in an open list of `names`.
fn after_enter(names: &[&str], adds: &str, words: &str) -> Option<Found> {
    let mut screen = Screen::new();
    let mut found = None;
    for events in [vec![], vec![], typed(words), press(Key::Enter), vec![]] {
        screen.draw(events, |ui| {
            let now = find(ui, "Find a person", adds, names, |ui, i| Item::new(names[i]).show(ui));
            found = found.take().or(now);
        });
    }
    found
}

#[test]
fn enter_picks_from_an_open_list() {
    let people = ["Mira", "Tobi"];
    assert_eq!(after_enter(&people, "Use", "tobi"), Some(Found::Row(1)));
    assert_eq!(after_enter(&people, "Use", "Juno"), Some(Found::Typed("Juno".into())));
    assert_eq!(after_enter(&people, "", "tob"), Some(Found::Row(1)));
    assert_eq!(after_enter(&people, "", "Juno"), None);
}

#[test]
fn enter_takes_the_exact_name_and_never_a_half_one_where_names_are_added() {
    let names = ["Artwork", "Art"];
    assert_eq!(after_enter(&names, "Add", " art "), Some(Found::Row(1)));
    assert_eq!(after_enter(&names, "", "art"), Some(Found::Row(1)));
    assert_eq!(after_enter(&names, "Add", "wor"), Some(Found::Typed("wor".into())));
    assert_eq!(after_enter(&names, "", "wor"), Some(Found::Row(0)));
    assert_eq!(after_enter(&names, "Add", " "), None);
}

#[test]
fn a_search_finds_names_with_every_word_in_any_order() {
    let names = ["Night version of the dock", "Dock crane", "Rain"];
    assert_eq!(after_enter(&names, "", "DOCK night"), Some(Found::Row(0)));
    assert_eq!(after_enter(&names, "", "crane dock"), Some(Found::Row(1)));
    assert_eq!(after_enter(&names, "", "boat"), None);
}

#[test]
fn a_menu_and_a_drop_down_open_inside_a_menu() {
    let mut harness = harness(vec2(700.0, 500.0), ('a', 0), |ui, (letter, clicks): &mut (char, usize)| {
        Button::new("Settings").menu_that_stays(ui, |ui| {
            DropDown::of(ui, "Letter", letter, &[('a', "First"), ('b', "Second")]);
            Button::new("Inner").menu(ui, |ui| *clicks += usize::from(Item::new("Leaf").show(ui).clicked()));
        });
    });
    for (opener, pick, want) in [("Letter", "Second", ('b', 0)), ("Inner", "Leaf", ('b', 1))] {
        if harness.query_by_label(opener).is_none() {
            harness.get_by_label("Settings").click();
            harness.run_steps(6);
        }
        assert!(harness.query_by_label(pick).is_none(), "{pick} is in a list that is closed");
        let at = harness.get_by_label(opener).rect().center();
        click(&mut harness, at, PointerButton::Primary);
        let at = harness.get_all_by_label(pick).last().unwrap().rect().center();
        click(&mut harness, at, PointerButton::Primary);
        assert_eq!(*harness.state(), want, "{opener}");
        harness.run_steps(6);
        assert!(harness.query_by_label(opener).is_some(), "picking keeps the card open");
        assert!(harness.get_all_by_label("Settings").count() == 1 && harness.query_by_label("First").is_none(), "but not the list");
    }
}
