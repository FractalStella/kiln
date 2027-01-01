//! Kiln's window around the big canvas: the top bar, keys, the search, messages and wallpapers.
mod common;

use common::*;
use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{By, NodeT, Queryable};
use kiln_look::sizes::TOP_BAR;
use kiln_settings::favourites::{Favourites, Group};
use kiln_settings::folders::Folders;
use kiln_window::{Level, Request};

const ALT: Modifiers = Modifiers::ALT;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL).plus(Modifiers::SHIFT);
const CTRL: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL);

#[test]
fn keys_that_move_between_home_the_canvas_and_the_screens() {
    let (_at, _, mut kiln) = with_drawings(&[("hero", 1)]);
    assert_eq!(kiln.front(), "canvas");
    kiln.key(ALT, Key::Home);
    assert_eq!(kiln.front(), "Home");
    kiln.ctrl(Key::Comma);
    assert_eq!(kiln.front(), "settings");
    kiln.ctrl(Key::W);
    assert_eq!(kiln.front(), "Home");
    kiln.key(CTRL_SHIFT, Key::M);
    assert!(kiln.shows("No messages yet"));
    kiln.key(Modifiers::NONE, Key::Escape);
    assert!(!kiln.shows("No messages yet"));
    kiln.key(Modifiers::NONE, Key::F1);
    assert!(kiln.shows_part("Change keys"));
}

#[test]
fn the_keys_of_the_big_canvas_are_in_the_help_and_the_search() {
    let (_at, _, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.key(Modifiers::NONE, Key::F1);
    assert!(kiln.shows("Select everything") && kiln.shows("Zoom to selection"));
    kiln.ctrl(Key::K);
    kiln.harness.event(egui::Event::Text("select everything".into()));
    kiln.step();
    kiln.key(Modifiers::NONE, Key::Enter);
    assert!(!kiln.window().views[0].board.picked.is_empty());
}

#[test]
fn typing_in_a_field_keeps_undo_and_letters_for_the_field() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(Modifiers::NONE, Key::L);
    // The menu with what can be added has a field.
    kiln.click_button("Add");
    kiln.key(Modifiers::NONE, Key::L);
    kiln.ctrl(Key::Z);
    kiln.key(Modifiers::NONE, Key::Escape);
    assert!(kiln.shows("2 lines in this canvas"));
}

#[test]
fn nothing_in_the_top_bar_overlaps() {
    for size in [vec2(640.0, 400.0), vec2(800.0, 600.0), vec2(1100.0, 700.0), vec2(1920.0, 1080.0)] {
        let at = tempfile::tempdir().unwrap();
        let place = project(at.path(), "A project with a name that is far too long to fit anywhere at all");
        let file = art(&place, "hero");
        drawing(&file, 1);
        let mut kiln = start(&at.path().join("kiln"), size);
        kiln.open_project(&place);
        kiln.go_into(&file);
        kiln.key(Modifiers::NONE, Key::L);
        let rects: Vec<_> = kiln
            .harness
            .query_all(By::new().predicate(|node| matches!(node.role(), Role::Button | Role::Tab | Role::RadioButton)))
            // The harness leaves 8 points free around Kiln.
            .filter(|node| node.rect().bottom() <= 8.0 + TOP_BAR)
            .map(|node| (node.accesskit_node().label().unwrap_or_default().to_string(), node.rect()))
            .collect();
        assert!(rects.len() > 8, "{size}: {rects:?}");
        for (i, (a, one)) in rects.iter().enumerate() {
            assert!(one.left() >= 8.0 && one.right() <= size.x - 8.0, "{size}: {a} is cut off: {one}");
            for (b, other) in &rects[i + 1..] {
                let both = one.intersect(*other);
                let within = one.contains_rect(*other) || other.contains_rect(*one);
                assert!(within || both.width() < 1.0 || both.height() < 1.0, "{size}: {a} {one} is over {b} {other}");
            }
        }
        for name in ["Help", "Settings", "Undo", "New view", "Add", "Export"] {
            assert!(rects.iter().any(|(other, _)| other == name), "{size}: {name} has no place in {rects:?}");
        }
    }
}

#[test]
fn nothing_under_the_page_with_messages_can_be_reached() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(CTRL_SHIFT, Key::M);
    assert!(kiln.shows("Copy all"));
    for _ in 0..12 {
        kiln.key(Modifiers::NONE, Key::Tab);
        let focus = kiln.harness.query_all(By::new().predicate(|node| node.is_focused())).next();
        let name = focus.and_then(|node| node.accesskit_node().label()).unwrap_or_default().to_string();
        assert!(!["Export", "Break", "Menu", "Help"].contains(&&*name), "{name} has the keyboard");
    }
    kiln.key(CTRL_SHIFT, Key::M);
    assert!(!kiln.shows("Copy all"));
}

#[test]
fn a_wallpaper_shows_only_in_the_windows_that_have_one() {
    let (_at, _, mut kiln) = with_drawings(&[("hero", 1)]);
    let see_through = |kiln: &mut Kiln| {
        kiln.step();
        kiln.others.borrow_mut().see_through.clear();
        kiln.harness.run_steps(1);
        kiln.others.borrow().see_through.clone()
    };
    assert!(see_through(&mut kiln).is_empty());
    kiln.wallpapers.lock().unwrap().of = vec![Some("big_canvas")];
    assert_eq!(see_through(&mut kiln), [""]);
    kiln.go("Draw");
    assert!(see_through(&mut kiln).is_empty(), "the module has none");
    kiln.key(CTRL_SHIFT, Key::P);
    kiln.key(ALT, Key::Home);
    kiln.wallpapers.lock().unwrap().of = vec![None];
    assert_eq!(see_through(&mut kiln), [""], "Home has one, the view beside it has none");
    kiln.wallpapers.lock().unwrap().of = vec![Some("draw")];
    let seen = see_through(&mut kiln);
    assert!(seen.len() == 1 && seen[0].starts_with("Moss, view 2"), "{seen:?}");
}

#[test]
fn the_interface_grows_and_shrinks_within_reason() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    let zoom = |kiln: &Kiln| (kiln.harness.ctx.zoom_factor() * 10.0).round();
    kiln.key(CTRL | ALT, Key::Equals);
    assert_eq!(zoom(&kiln), 11.0);
    (0..9).for_each(|_| kiln.key(CTRL | ALT, Key::Plus));
    assert_eq!(zoom(&kiln), 15.0);
    (0..9).for_each(|_| kiln.key(CTRL | ALT, Key::Minus));
    assert_eq!(zoom(&kiln), 9.0);
    kiln.ctrl(Key::Plus);
    assert_eq!(zoom(&kiln), 9.0, "a module has that key");
}

#[test]
fn a_message_is_seen_while_the_user_is_in_another_program() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    kiln.harness.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(false);
    kiln.window().say(Level::Warning, "That is no picture");
    kiln.step();
    assert!(kiln.shows("That is no picture"));
    // One about a panel in a window of its own is seen there, and here once that window is closed.
    let panel = egui::ViewportId::from_hash_of("panel");
    kiln.harness.input_mut().viewports.entry(panel).or_default().focused = Some(false);
    kiln.window().warn_in(panel, "Nor is that", None);
    kiln.step();
    assert!(!kiln.shows("Nor is that") && !kiln.shows("That is no picture"));
    kiln.harness.input_mut().viewports.remove(&panel);
    kiln.step();
    assert!(kiln.shows("Nor is that"));
}

#[test]
fn favourites_that_were_imported_are_used_at_once() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    let favourites = Favourites::open(&Folders::inside(at.path()), "kiln").unwrap().value;
    favourites.set(Group { kind: "module", project: None }, "draw", true).unwrap();
    kiln.ctrl(Key::K);
    assert!(!kiln.shows("Remove from favourites"));
    kiln.key(Modifiers::NONE, Key::Escape);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::LookAgain, &ctx);
    kiln.ctrl(Key::K);
    assert!(kiln.shows("Remove from favourites"));
}
