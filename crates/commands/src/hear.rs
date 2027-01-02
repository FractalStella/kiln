//! Which actions the user asked for with the keyboard, or with a button of a controller or a tablet.
//!
//! **Space** has two jobs in every module: pressed and let go it plays, held with a drag it moves the view
//! (`kiln_work::hand`). So what it runs waits until it is let go, and does not run when the mouse was pressed meanwhile. An
//! action that cannot wait says so ([`Action::at_once`]).
//!
//! In a text field only keys with Ctrl or Alt and the F keys run something, and not those that mean something in the field.
//! A control that was reached with Tab keeps Space, Enter and the arrows. A button types
//! nothing, so only a menu, or a field that waits for new keys, stops it.
use crate::action::{Action, ActionList};
use crate::buttons;
use crate::keys::{Keys, is_recording, same};
use egui::{Context, Event, Id, Key, KeyboardShortcut, Modifiers, Popup};
use kiln_controls::keyboard;

const SPACE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Space);

/// Who has the keyboard now.
#[derive(Clone, Copy, PartialEq)]
enum Has {
    Nobody,
    /// A control that Space and Enter press.
    Control,
    Text,
    /// A menu, or a field that waits for new keys.
    Menu,
}

impl Has {
    fn now(ctx: &Context) -> Has {
        if is_recording(ctx) || Popup::is_any_open(ctx) {
            Has::Menu
        } else if keyboard::is_taken(ctx) {
            Has::Text
        } else if ctx.memory(|m| m.focused().is_some()) {
            Has::Control
        } else {
            Has::Nobody
        }
    }

    /// Whether it leaves these keys to the actions.
    fn leaves(self, keys: &KeyboardShortcut) -> bool {
        let KeyboardShortcut { modifiers: m, logical_key: key } = keys;
        let moves = matches!(
            key,
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End | Key::PageUp | Key::PageDown
        );
        let with_ctrl = m.ctrl || m.command;
        match self {
            Has::Nobody => true,
            Has::Menu => false,
            Has::Control => with_ctrl || m.alt || !(moves || matches!(key, Key::Space | Key::Enter)),
            Has::Text => {
                let types = !(with_ctrl || m.alt || is_function_key(*key));
                let edits = moves || matches!(key, Key::Backspace | Key::Delete) || (*key == Key::A && with_ctrl);
                !types && !edits
            }
        }
    }
}

fn is_function_key(key: Key) -> bool {
    key.name().strip_prefix('F').is_some_and(|number| number.parse::<u8>().is_ok())
}

/// The action these keys run. The first list that knows them decides, and keys the user gave to an action come before
/// those that another one has by itself.
fn find(keys: &Keys, lists: &[&ActionList], pressed: &KeyboardShortcut) -> Option<&'static Action> {
    lists.iter().find_map(|list| {
        let runs = |changed: bool| {
            let mut actions = list.actions().filter(|action| !action.held && keys.has_other_keys(list.id, action) == changed);
            actions.find(|action| keys.all(list.id, action).iter().any(|own| same(own, pressed)))
        };
        runs(true).or_else(|| runs(false))
    })
}

/// The action of a list that a button runs.
fn find_button(keys: &Keys, list: &ActionList, pressed: &str) -> Option<&'static Action> {
    list.actions().find(|action| !action.held && keys.button(list.id, action).is_some_and(|own| own == pressed))
}

/// The actions of `lists` that the user asked for in this frame. Their keys are taken: nothing else hears them. Call it once
/// a frame in each window, before its module is drawn.
pub fn heard(ctx: &Context, lists: &[&ActionList]) -> Vec<&'static Action> {
    heard_if(ctx, lists, |_| true)
}

/// The same for actions that can be off. One that is off leaves its keys to whoever else listens.
pub fn heard_if(ctx: &Context, lists: &[&ActionList], is_on: impl Fn(&Action) -> bool) -> Vec<&'static Action> {
    let has = Has::now(ctx);
    let keys = Keys::of(ctx);
    // Asked before the events are taken, as the answer can need the context.
    let pressed: Vec<KeyboardShortcut> = ctx.input(|i| {
        let of = |event: &Event| match event {
            Event::Key { key, pressed: true, modifiers, .. } => Some(KeyboardShortcut::new(*modifiers, *key)),
            _ => None,
        };
        i.events.iter().filter_map(of).collect()
    });
    let off: Vec<&str> =
        pressed.iter().filter_map(|now| find(&keys, lists, now)).filter(|action| !is_on(action)).map(|action| action.id).collect();
    let find = |now: &KeyboardShortcut| find(&keys, lists, now).filter(|action| !off.contains(&action.id));
    let id = Id::unique(("kiln_space_waits", ctx.viewport_id()));
    // Whether Space went down, and since then no mouse button, and the window kept the keyboard.
    let mut waits = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let mut asked = Vec::new();
    ctx.input_mut(|i| {
        // Whether a button is down at each event. The state at hand is already that of the end of the frame.
        let first = i.events.iter().find_map(|e| if let Event::PointerButton { pressed, .. } = e { Some(!pressed) } else { None });
        let mut mouse_down = first.unwrap_or(i.pointer.any_down());
        i.events.retain(|event| {
            let (key, pressed, repeat, modifiers) = match event {
                Event::Key { key, pressed, repeat, modifiers, .. } => (*key, *pressed, *repeat, *modifiers),
                Event::PointerButton { pressed, .. } => {
                    mouse_down = *pressed;
                    waits &= !pressed;
                    return true;
                }
                Event::WindowFocused(false) => {
                    waits = false;
                    return true;
                }
                _ => return true,
            };
            let now = KeyboardShortcut::new(modifiers, key);
            if !pressed {
                if key == Key::Space && std::mem::take(&mut waits) {
                    asked.extend(find(&SPACE));
                }
                return true;
            }
            let action = if has.leaves(&now) { find(&now) } else { None };
            if same(&now, &SPACE) && !action.is_some_and(|action| action.at_once) {
                // It stays for the view, which looks whether Space is down.
                waits = (waits || !repeat) && action.is_some() && !mouse_down;
                return true;
            }
            let Some(action) = action else { return true };
            if !repeat || action.repeats {
                asked.push(action);
            }
            false
        });
    });
    ctx.data_mut(|d| d.insert_temp(id, waits));
    if has != Has::Menu {
        for press in buttons::take(ctx) {
            asked.extend(
                lists.iter().find_map(|list| find_button(&keys, list, &press.button)).filter(|action| !press.repeat || action.repeats),
            );
        }
    }
    asked
}

/// Whether the key or the button of an action that is held ([`Action::held`]) is down now.
pub fn is_held(ctx: &Context, list: &ActionList, id: &str) -> bool {
    let (keys, action) = (Keys::of(ctx), list.get(id));
    let has = Has::now(ctx);
    let by_key = |own: &KeyboardShortcut| {
        has.leaves(&KeyboardShortcut::new(Modifiers::NONE, own.logical_key)) && ctx.input(|i| i.key_down(own.logical_key))
    };
    keys.all(list.id, action).iter().any(by_key)
        || has != Has::Menu && keys.button(list.id, action).is_some_and(|button| buttons::is_down(ctx, &button))
}
