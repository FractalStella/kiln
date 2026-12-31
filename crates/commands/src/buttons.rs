//! The buttons of controllers and tablets. None does anything until the user gives it to an action, on the page Keys.
//!
//! The program gives each window what was pressed, before the window hears its keys. A button that the user gave to one of
//! Kiln's own keys ([`Fixed`]) stands in for that key: whatever hears the key hears the button. The others wait for
//! [`crate::hear`], for this frame only.
use crate::fixed::{self, Fixed};
use crate::keys::{Keys, is_recording};
use egui::{Context, Event, Id, Modifiers, RawInput, ViewportCommand, ViewportId};
use std::time::Duration;

/// How long a button is down before it repeats, and the time between two repeats, in seconds: as keyboards do.
const FIRST: f64 = 0.4;
const NEXT: f64 = 0.05;

/// A button that goes down or up.
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    /// Its name, as `kiln_system::controllers` gives it.
    pub button: String,
    pub down: bool,
}

/// A button that was pressed, or is still down and repeats.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pressed {
    pub button: String,
    pub repeat: bool,
}

/// The buttons of a window.
#[derive(Clone, Debug, Default)]
struct Buttons {
    /// Pressed in this frame, and not taken yet.
    pressed: Vec<Pressed>,
    /// Those that are down, and when each repeats.
    down: Vec<(String, f64)>,
}

fn id(window: ViewportId) -> Id {
    Id::unique(("kiln_buttons", window))
}

/// Gives a window what was pressed since its last frame. Call it before every frame of every window, also with nothing. One
/// that the user is not in hears no buttons.
pub fn give(ctx: &Context, raw: &mut RawInput, presses: impl IntoIterator<Item = Press>) {
    let window = raw.viewport_id;
    let now = raw.time.unwrap_or_else(|| ctx.input_for(window, |i| i.time));
    let mut buttons = ctx.data_mut(|d| d.remove_temp::<Buttons>(id(window))).unwrap_or_default();
    buttons.pressed.clear();
    // Where the user is elsewhere, nobody says when a button goes up.
    if !raw.focused || raw.events.contains(&Event::WindowFocused(false)) {
        buttons.down.clear();
    }
    if !raw.focused {
        return;
    }
    for Press { button, down } in presses {
        buttons.down.retain(|(other, _)| *other != button);
        if down {
            buttons.down.push((button.clone(), now + FIRST));
            buttons.pressed.push(Pressed { button, repeat: false });
        }
    }
    for (button, next) in &mut buttons.down {
        if now >= *next {
            *next = now + NEXT;
            buttons.pressed.push(Pressed { button: button.clone(), repeat: true });
        }
        ctx.request_repaint_after_for(Duration::from_secs_f64(*next - now), window);
    }
    if !is_recording(ctx) {
        let keys = Keys::of(ctx);
        buttons.pressed.retain(|press| {
            let Some(fixed) = fixed::of_button(&keys, &press.button) else { return true };
            if !press.repeat || fixed.repeats() {
                stand_in(ctx, raw, fixed);
            }
            false
        });
    }
    ctx.data_mut(|d| d.insert_temp(id(window), buttons));
}

/// Does to a window what the key of `fixed` does.
fn stand_in(ctx: &Context, raw: &mut RawInput, fixed: Fixed) {
    match fixed {
        // egui has words of its own for these.
        Fixed::Copy => raw.events.push(Event::Copy),
        Fixed::Cut => raw.events.push(Event::Cut),
        Fixed::Paste => ctx.send_viewport_cmd_to(raw.viewport_id, ViewportCommand::RequestPaste),
        _ => {
            let Some(keys) = fixed.action().own_keys().next() else { return };
            // A keyboard sends Ctrl as both.
            let modifiers = Modifiers { ctrl: keys.modifiers.command, ..keys.modifiers };
            let key = |pressed| Event::Key { key: keys.logical_key, physical_key: None, pressed, repeat: false, modifiers };
            raw.events.extend([key(true), key(false)]);
        }
    }
}

/// Takes what was pressed in this frame, in the window that is drawn.
pub(crate) fn take(ctx: &Context) -> Vec<Pressed> {
    let here = id(ctx.viewport_id());
    ctx.data_mut(|d| std::mem::take(&mut d.get_temp_mut_or_default::<Buttons>(here).pressed))
}

/// Takes a button that was just pressed, for an action that waits for one. It does not repeat after that.
pub(crate) fn take_new(ctx: &Context) -> Option<String> {
    let new = take(ctx).into_iter().find(|press| !press.repeat)?.button;
    let here = id(ctx.viewport_id());
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Buttons>(here).down.retain(|(down, _)| *down != new));
    Some(new)
}

/// Whether a button is down, in the window that is drawn.
pub(crate) fn is_down(ctx: &Context, button: &str) -> bool {
    let here = id(ctx.viewport_id());
    ctx.data(|d| d.get_temp::<Buttons>(here)).is_some_and(|buttons| buttons.down.iter().any(|(down, _)| down == button))
}
