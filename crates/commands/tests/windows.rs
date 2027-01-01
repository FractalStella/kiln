//! The search, the help and the page that changes keys, used as a user does.
mod common;

use common::*;
use egui::{Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_commands::Keys;
use kiln_commands::change::ChangeKeys;
use kiln_commands::help::{After, Chapter, Help, Topic};
use kiln_commands::search::{Done, Entry, Search, closest, found};

fn entry(name: &str, kind: &str) -> Entry {
    Entry { name: name.into(), kind: kind.into(), ..Entry::default() }
}

fn entries() -> Vec<Entry> {
    vec![
        entry("Settings", "Page"),
        Entry { favourite: Some(false), ..entry("Paint", "Module") },
        Entry { favourite: Some(true), words: "bones puppet".into(), ..entry("Rig", "Module") },
        Entry { far: true, ..entry("Pixel grid", "Paint") },
    ]
}

fn names(places: &[usize]) -> Vec<String> {
    places.iter().map(|i| entries()[*i].name.clone()).collect()
}

#[test]
fn the_search_lists_favourites_first_and_not_what_is_far() {
    assert_eq!(names(&found("", &entries())), ["Rig", "Settings", "Paint"]);
    assert_eq!(names(&found("grid", &entries())), ["Pixel grid"], "but finds it");
}

#[test]
fn the_search_finds_names_before_other_words() {
    assert_eq!(names(&found("paint", &entries())), ["Paint", "Pixel grid"]);
    assert_eq!(names(&found("puppet", &entries())), ["Rig"]);
    assert_eq!(names(&found("zzz", &entries())), [""; 0]);
}

#[test]
fn a_slip_of_the_finger_shows_the_closest() {
    assert_eq!(names(&closest("Setings", &entries())), ["Settings"]);
    assert!(closest("zzz", &entries()).is_empty());
}

struct Open {
    search: Search,
    done: Option<Done>,
}

fn search<'a>() -> Harness<'a, Open> {
    harness(SCREEN, Open { search: Search::default(), done: None }, |ui, open| {
        if let Some(done) = open.search.show(ui.ctx(), &entries()) {
            open.done = Some(done);
        }
    })
}

#[test]
fn typing_and_enter_pick_what_was_found() {
    let mut test = search();
    test.event(egui::Event::Text("pai".into()));
    test.run_steps(3);
    assert_eq!(test.state().search.typed, "pai");
    test.key_press(Key::Enter);
    test.run_steps(2);
    assert_eq!(test.state().done, Some(Done::Picked(1)));
}

#[test]
fn the_arrows_choose_a_row() {
    let mut test = search();
    test.key_press(Key::ArrowDown);
    test.run_steps(2);
    test.key_press(Key::Enter);
    test.run_steps(2);
    assert_eq!(test.state().done, Some(Done::Picked(0)));
}

#[test]
fn a_short_list_is_all_in_sight() {
    let test = search();
    let (last, window) = (test.get_by_label("Paint").rect(), test.get_by_role(egui::accesskit::Role::Window).rect());
    assert!(window.shrink(4.0).contains_rect(last), "{last:?} in {window:?}");
}

#[test]
fn a_star_is_not_a_pick_and_a_click_beside_closes() {
    let mut test = search();
    test.get_by_label("Add to favourites").click();
    test.run_steps(3);
    assert_eq!(test.state().done, Some(Done::Starred(1)));
    test.get_by_label("Rig").click();
    test.run_steps(3);
    assert_eq!(test.state().done, Some(Done::Picked(2)));
    test.key_press(Key::Escape);
    test.run_steps(3);
    assert_eq!(test.state().done, Some(Done::Closed));
}

#[test]
fn topics_are_read_from_a_file() {
    let topics = Topic::read("# Brushes\nA brush paints.\n[[ ]] Brush size\n[Space+drag] Move the view\n\n# Layers\nThey stack.");
    assert_eq!(topics.len(), 2);
    assert_eq!((topics[0].title, topics[0].text), ("Brushes", "A brush paints."));
    assert_eq!(topics[0].keys, [("Brush size", "[ ]"), ("Move the view", "Space+drag")]);
    assert_eq!((topics[1].title, topics[1].text), ("Layers", "They stack."));
}

fn chapters() -> Vec<Chapter> {
    let draw = Chapter {
        id: "draw",
        title: "Draw",
        about: "Draws pictures.",
        opens: true,
        lists: vec![&DRAW],
        topics: Topic::read("# Brushes\nA brush paints.\n[Space+drag] Move the view"),
    };
    vec![draw, Chapter { id: "over", title: "Layouts", about: "", opens: false, lists: vec![&OVER], topics: vec![] }]
}

fn kiln() -> Chapter {
    Chapter { id: "kiln", title: "Kiln", about: "", opens: false, lists: vec![], topics: Topic::read("# Projects\nA folder.") }
}

fn help<'a>(size: egui::Vec2, about: Option<&'static str>) -> Harness<'a, (Help, Option<After>)> {
    harness(size, (Help::about(about), None), |ui, (help, after)| *after = help.show(ui.ctx(), &kiln(), &chapters(), true).or(*after))
}

#[test]
fn the_help_shows_the_keys_of_a_module_and_its_topics() {
    let mut test = help(SCREEN, Some("draw"));
    for shown in ["Duplicate", "Ctrl+D", "Middle drag", "Pan"] {
        test.get_by_label(shown);
    }
    assert!(test.query_by_label("Weld").is_none(), "nothing of another module");
    test.get_by_label("Brushes").click();
    test.run_steps(3);
    test.get_by_label("A brush paints.");
    test.get_by_label("Change keys…").click();
    test.run_steps(3);
    assert_eq!(test.state().1, Some(After::ChangeKeys(Some("draw"))));
}

#[test]
fn the_help_search_goes_to_the_page_that_has_it() {
    let mut test = help(SCREEN, None);
    test.state_mut().0 = Help::about(None);
    test.get_by_label("Find an action, a key or a topic").click();
    test.run_steps(2);
    test.event(egui::Event::Text("folder".into()));
    test.run_steps(4);
    test.get_by_label("A folder.");
}

#[test]
fn the_help_shows_the_keys_the_user_gave() {
    let mut test = help(SCREEN, Some("draw"));
    in_use(&test.ctx).give("draw", DRAW.get("duplicate"), Some(keys(CTRL, Key::J))).unwrap();
    test.run_steps(2);
    test.get_by_label("Ctrl+J");
    assert!(test.query_by_label("Ctrl+D").is_none());
}

#[test]
fn the_help_fits_a_small_window() {
    let size = vec2(560.0, 420.0);
    let test = help(size, None);
    let field = test.get_by_label("Find an action, a key or a topic").rect();
    let button = test.get_by_label("Change keys…").rect();
    for rect in [field, button] {
        assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect), "{rect:?}");
    }
}

fn change<'a>(width: f32) -> Harness<'a, ChangeKeys> {
    let test = harness(vec2(width, 700.0), ChangeKeys::of(Some("draw")), |ui, page| page.show(ui, &chapters()));
    in_use(&test.ctx);
    test
}

/// Clicks the keys of an action and presses others.
fn give(test: &mut Harness<ChangeKeys>, name: &str, modifiers: Modifiers, key: Key) {
    test.get_by_label(&format!("Keys of {name}")).click();
    test.run_steps(3);
    test.key_press_modifiers(modifiers, key);
    test.run_steps(3);
}

fn has(test: &Harness<ChangeKeys>, id: &str) -> String {
    kiln_commands::keys::shown_all(&Keys::of(&test.ctx).all("draw", DRAW.get(id)))
}

#[test]
fn an_action_gets_the_keys_that_are_pressed() {
    let mut test = change(900.0);
    give(&mut test, "Duplicate", CTRL, Key::J);
    assert_eq!(has(&test, "duplicate"), "Ctrl+J");
    give(&mut test, "Duplicate", NONE, Key::Escape);
    assert_eq!(has(&test, "duplicate"), "Ctrl+J", "Esc changes nothing");
    give(&mut test, "Fly forward", Modifiers::SHIFT, Key::E);
    assert_eq!(has(&test, "fly"), "E", "a held key has no others with it");
    assert!(test.query_by_label("Keys of Pan").is_none(), "the mouse has no keys");
}

#[test]
fn kilns_own_keys_are_refused() {
    let mut test = change(900.0);
    give(&mut test, "Duplicate", CTRL, Key::S);
    assert_eq!(has(&test, "duplicate"), "Ctrl+D");
    test.get_by_label_contains("in all of Kiln");
}

#[test]
fn everything_can_be_put_back() {
    let mut test = change(500.0);
    give(&mut test, "Duplicate", CTRL, Key::J);
    test.get_by_label("Put back all keys of Draw").click();
    test.run_steps(3);
    assert_eq!(has(&test, "duplicate"), "Ctrl+J", "it asks first");
    test.get_by_label("Put back").click();
    test.run_steps(3);
    assert_eq!(has(&test, "duplicate"), "Ctrl+D");
}

/// The search and the help alone on the screen, in windows of every size a user may have.
#[test]
fn no_text_is_cut_off_or_on_another_in_any_density() {
    let mut wrong = Vec::new();
    use kiln_look::Density;
    for density in [Density::Compact, Density::Comfortable, Density::Large] {
        for size in [vec2(400.0, 400.0), vec2(800.0, 600.0), vec2(1360.0, 900.0)] {
            for which in ["Search", "Nothing found", "Help", "Keys"] {
                let mut screen = Screen::sized(size);
                density.apply(&screen.ctx);
                let mut search = Search::with(if which == "Search" { "" } else { "Setings" });
                let (mut help, mut keys) = (Help::about(None), ChangeKeys::default());
                let mut draw = |ui: &mut egui::Ui| match which {
                    "Help" => drop(help.show(ui.ctx(), &kiln(), &chapters(), true)),
                    "Keys" => keys.show(ui, &chapters()),
                    _ => drop(search.show(ui.ctx(), &entries())),
                };
                screen.settle(&mut draw);
                let (_, out) = screen.output(vec![], &mut draw);
                for fault in [seen::overlaps(&out), seen::cut_off(&out), seen::small(&out, kiln_look::sizes::text::SMALL)].concat() {
                    wrong.push(format!("{which}, {density:?}, {size:?}: {fault}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn keys_are_not_taken_after_the_user_went_elsewhere() {
    let mut test = change(900.0);
    test.get_by_label("Keys of Duplicate").click();
    test.run_steps(3);
    test.get_by_label("Find an action or a key").click();
    test.run_steps(3);
    test.key_press(Key::B);
    test.run_steps(3);
    assert_eq!(has(&test, "duplicate"), "Ctrl+D");
}

#[test]
fn keys_are_not_taken_when_the_page_comes_back() {
    let mut screen = Screen::new();
    let all = in_use(&screen.ctx);
    let (mut page, chapters) = (ChangeKeys::of(Some("draw")), chapters());
    let shapes = screen.shapes(|ui| page.show(ui, &chapters));
    let at = seen::texts(&shapes).into_iter().find(|(words, _)| words == "D").unwrap().1.center();
    screen.click(at, |ui| page.show(ui, &chapters));
    assert!(seen::texts(&screen.shapes(|ui| page.show(ui, &chapters))).iter().any(|(words, _)| words.starts_with("Press keys")));
    screen.settle(|_| ());
    screen.draw(down(NONE, Key::B), |ui| page.show(ui, &chapters));
    assert_eq!(kiln_commands::keys::shown_all(&all.all("draw", DRAW.get("duplicate"))), "Ctrl+D");
}

#[test]
fn the_action_that_had_the_keys_does_not_run_while_others_are_pressed() {
    let state = (ChangeKeys::of(Some("draw")), 0);
    let mut test = harness(vec2(900.0, 700.0), state, |ui, (page, ran)| {
        // As the window does it: the keys first, then the page.
        *ran += kiln_commands::hear::heard(ui.ctx(), &[&DRAW]).len();
        page.show(ui, &chapters());
    });
    in_use(&test.ctx);
    test.get_by_label("Keys of Pixel grid").click();
    test.run_steps(3);
    test.key_press_modifiers(CTRL, Key::D);
    test.run_steps(3);
    assert_eq!(test.state().1, 0);
    let now = Keys::of(&test.ctx).all("draw", DRAW.get("grid"));
    assert_eq!(kiln_commands::keys::shown_all(&now), "Ctrl+D");
}

#[test]
fn a_row_stays_where_it_is_when_keys_are_refused_or_removed() {
    let mut test = change(900.0);
    let places = |test: &Harness<ChangeKeys>| {
        let of = |name: &str| test.get_all_by_label(name).map(|node| node.rect()).collect::<Vec<_>>();
        [of("Remove the keys"), of("Keys of Play"), of("Ctrl")].concat()
    };
    let before = places(&test);
    give(&mut test, "Duplicate", CTRL, Key::S);
    assert_eq!(places(&test), before);
    test.get_all_by_label("Remove the keys").next().unwrap().click();
    test.run_steps(3);
    assert_eq!(has(&test, "duplicate"), "");
    assert_eq!(places(&test), before);
}

#[test]
fn tab_reaches_the_star_and_the_search_goes_on() {
    let mut test = search();
    let starred = |test: &Harness<Open>| test.state().done;
    for _ in 0..12 {
        test.key_press(Key::Tab);
        test.run_steps(2);
        if test.query_by_label("Remove from favourites").is_some_and(|star| star.is_focused()) {
            break;
        }
    }
    test.key_press(Key::Enter);
    test.run_steps(2);
    assert_eq!(starred(&test), Some(Done::Starred(2)));
}

#[test]
fn the_search_is_as_high_for_one_row_as_for_many() {
    let mut test = search();
    let high = |test: &Harness<Open>| test.get_by_role(egui::accesskit::Role::Window).rect();
    let before = high(&test);
    test.event(egui::Event::Text("zzz".into()));
    test.run_steps(4);
    test.get_by_label("Nothing found");
    assert_eq!(high(&test), before);
}

#[test]
fn a_press_beside_the_help_closes_it_but_a_menu_of_it_does_not() {
    let mut test = help(SCREEN, Some("draw"));
    test.get_by_label_contains("Module").click();
    test.run_steps(4);
    test.get_by_label("Layouts").click();
    test.run_steps(4);
    assert_eq!(test.state().1, None);
    test.get_by_label("Weld");
    let at = egui::pos2(4.0, 690.0);
    test.event(egui::Event::PointerMoved(at));
    test.event(button(at, true));
    test.run_steps(2);
    assert_eq!(test.state().1, Some(After::Close));
}

#[test]
fn without_settings_the_help_says_why_keys_cannot_change() {
    let state = (Help::about(None), None::<After>);
    let mut test = harness(SCREEN, state, |ui, (help, after)| *after = help.show(ui.ctx(), &kiln(), &chapters(), false).or(*after));
    test.get_by_label("Change keys…").click();
    test.run_steps(3);
    assert_eq!(test.state().1, None);
}

#[test]
fn a_module_opens_from_the_page_about_it() {
    let mut test = help(SCREEN, Some("draw"));
    test.get_by_label("About Draw").click();
    test.run_steps(3);
    test.get_by_label("Open Draw").click();
    test.run_steps(3);
    assert_eq!(test.state().1, Some(After::Open("draw")));
}

/// Clicks the keys of an action and presses a button.
fn give_button(test: &mut Harness<ChangeKeys>, name: &str, button: &str) {
    test.get_by_label(&format!("Keys of {name}")).click();
    test.run_steps(3);
    give_buttons(&test.ctx, 0.0, &[(button, true)]);
    test.run_steps(3);
}

#[test]
fn an_action_gets_the_button_that_is_pressed_beside_its_keys() {
    let mut test = change(900.0);
    let shown = |test: &Harness<ChangeKeys>, id: &str| Keys::of(&test.ctx).shown("draw", DRAW.get(id));
    give_button(&mut test, "Duplicate", "A");
    assert_eq!(shown(&test, "duplicate"), "Ctrl+D / Button A");
    test.get_by_label("Remove the keys and the button").click();
    test.run_steps(3);
    assert_eq!(shown(&test, "duplicate"), "");
}

#[test]
fn kilns_own_keys_get_a_button_and_no_other_keys() {
    let mut test = change(900.0);
    let undo = |test: &Harness<ChangeKeys>| Keys::of(&test.ctx).shown(kiln_commands::fixed::LIST, kiln_commands::Fixed::Undo.action());
    test.get_by_label("Everywhere").click();
    test.run_steps(3);
    give(&mut test, "Undo", CTRL, Key::J);
    assert_eq!(undo(&test), "Ctrl+Z");
    test.get_by_label_contains("These keys do not change");
    test.key_press(Key::Escape);
    test.run_steps(3);
    give_button(&mut test, "Undo", "A");
    assert_eq!(undo(&test), "Ctrl+Z / Button A");
    // No action can take it now, nor can Kiln take that of an action.
    test.get_by_label("Everywhere").click();
    test.run_steps(3);
    give_button(&mut test, "Duplicate", "A");
    assert_eq!(has(&test, "duplicate"), "Ctrl+D");
    assert_eq!(Keys::of(&test.ctx).button("draw", DRAW.get("duplicate")), None);
    test.get_by_label_contains("in all of Kiln");
    give_button(&mut test, "Duplicate", "B");
    test.get_by_label("Everywhere").click();
    test.run_steps(3);
    give_button(&mut test, "Redo", "B");
    test.get_by_label_contains("is “Duplicate” in Draw");
}
