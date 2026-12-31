//! A module with a few actions, and the screen the controls are tested on.
#![allow(dead_code, unused_imports)]
#[path = "../../../controls/tests/common/mod.rs"]
mod controls;
pub use controls::*;

use egui::{Context, Event, Key, KeyboardShortcut, Modifiers, RawInput};
use kiln_commands::buttons::{self, Press};
use kiln_commands::{Action, ActionList, Keys};

pub const NONE: Modifiers = Modifiers::NONE;
pub const CTRL: Modifiers = Modifiers::COMMAND;

pub static DRAW: ActionList = ActionList {
    id: "draw",
    title: "Draw",
    groups: &[
        (
            "Edit",
            &[
                Action::new("duplicate", "Duplicate").key(CTRL, Key::D),
                Action::new("delete", "Delete").key(NONE, Key::Delete).key(NONE, Key::Backspace),
                Action::new("bigger", "Larger brush").key(NONE, Key::CloseBracket).repeats(),
                Action::new("grid", "Pixel grid"),
            ],
        ),
        (
            "View",
            &[
                Action::new("play", "Play").key(NONE, Key::Space),
                Action::new("fly", "Fly forward").held(Key::W),
                Action::new("wand", "Magic wand").key(NONE, Key::W),
                Action::gesture("pan", "Pan", "Middle drag"),
            ],
        ),
    ],
};

/// A part of the module that hears its own keys first.
pub static OVER: ActionList = ActionList {
    id: "over",
    title: "Over the layout",
    groups: &[("Layout", &[Action::new("weld", "Weld").key(NONE, Key::W), Action::new("now", "Start").key(NONE, Key::Space).at_once()])],
};

pub fn keys(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

pub fn key(modifiers: Modifiers, key: Key, pressed: bool, repeat: bool) -> Event {
    Event::Key { key, physical_key: None, pressed, repeat, modifiers }
}

/// Presses keys together.
pub fn down(modifiers: Modifiers, which: Key) -> Vec<Event> {
    vec![key(modifiers, which, true, false)]
}

pub fn up(which: Key) -> Vec<Event> {
    vec![key(NONE, which, false, false)]
}

/// The keys in use, which a test may change.
pub fn in_use(ctx: &Context) -> std::sync::Arc<Keys> {
    Keys::default().share(ctx);
    Keys::of(ctx)
}

/// Tells a window at a time, in seconds, that buttons went down or up. Gives the events that it hears besides.
pub fn give_buttons(ctx: &Context, time: f64, moved: &[(&str, bool)]) -> Vec<Event> {
    let mut raw = RawInput { time: Some(time), focused: true, ..RawInput::default() };
    buttons::give(ctx, &mut raw, moved.iter().map(|(button, down)| Press { button: (*button).to_owned(), down: *down }));
    raw.events
}
