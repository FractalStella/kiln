//! Home in Kiln's window, with pretended modules.
#![allow(dead_code)]
#[path = "../../../window/tests/common/mod.rs"]
pub mod window;

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_home::Home;
use kiln_settings::folders::Folders;
use semver::Version;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use window::Kiln;
use window::pretend::{DrawHome, Pretended};

pub const SIZE: Vec2 = vec2(1366.0, 768.0);

/// Kiln 1.0.0 with the real Home.
pub fn start(folder: &Path, size: Vec2) -> Kiln {
    let folders = Folders::inside(folder);
    let mut kiln = window::start_with(folder, size, move |wallpapers| {
        let (home, trouble) = Home::open(folders.clone(), Version::new(1, 0, 0));
        assert!(trouble.is_none());
        let home = Rc::new(RefCell::new(home));
        let (same, third) = (home.clone(), home.clone());
        let draw: DrawHome = Box::new(move |ui, kinds, kiln| home.borrow_mut().show(ui, kinds, |_| {}, kiln));
        Pretended {
            wallpapers,
            home: Some(draw),
            go_on: Some(Box::new(move |ctx, kiln| same.borrow_mut().go_on(ctx, kiln))),
            set_up: Some(Box::new(move |project| third.borrow_mut().set_up(project))),
        }
    });
    kiln.step();
    kiln
}

/// Draws until these words are there: what the disk says comes from a thread.
pub fn wait(kiln: &mut Kiln, words: &str) {
    for _ in 0..500 {
        kiln.step();
        if kiln.shows_part(words) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("it never came: {words}");
}

/// The place of the tile, the row or the button with this name on Home, which is under the top bar.
pub fn place(kiln: &Kiln, name: &str) -> Rect {
    let all = kiln.harness.query_all_by_label(name).filter(|node| node.accesskit_node().role() != Role::Label);
    let mut all: Vec<_> = all.map(|node| node.rect()).filter(|rect| rect.top() > 40.0).collect();
    assert_eq!(all.len(), 1, "{name}: {all:?}");
    all.remove(0)
}

pub fn button(kiln: &mut Kiln, pos: Pos2, button: PointerButton, pressed: bool) {
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    kiln.step();
}

/// Clicks it with the right button and picks this from its menu.
pub fn pick(kiln: &mut Kiln, name: &str, item: &str) {
    let at = place(kiln, name).center();
    button(kiln, at, PointerButton::Secondary, true);
    button(kiln, at, PointerButton::Secondary, false);
    kiln.click_button(item);
    kiln.step();
}

/// Clicks it with the left button.
pub fn click(kiln: &mut Kiln, name: &str) {
    let at = place(kiln, name).center();
    button(kiln, at, PointerButton::Primary, true);
    button(kiln, at, PointerButton::Primary, false);
}
