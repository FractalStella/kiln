//! The buttons of game controllers. Many graphics tablets say that their buttons are those of a controller, so they are
//! heard too. On Linux only what the system marks as a joystick is seen.
use gilrs::ev::Code;
use gilrs::{Button, EventType, GamepadId, GilrsBuilder};
use std::thread;
use std::time::Duration;

/// After the system said nothing, the time until it is asked again.
const PAUSE: Duration = Duration::from_millis(20);

/// Hears every controller on a thread of its own, until the program ends. `tell` gets the name of a button, and whether it
/// went down or up. Which controller it is on makes no difference.
pub fn start(tell: impl Fn(String, bool) + Send + 'static) {
    thread::spawn(move || {
        // Making them shake would take a thread that wakes up all the time.
        let Ok(mut controllers) = GilrsBuilder::new().with_force_feedback(false).build() else { return };
        // What is down on which controller. One that is unplugged does not say that its buttons went up.
        let mut held: Vec<(GamepadId, String)> = vec![];
        loop {
            // Nothing is no end: on Linux it is also what comes first, and after a controller is plugged in. The pause is for a
            // system that has an error each time.
            let Some(event) = controllers.next_event_blocking(None) else {
                thread::sleep(PAUSE);
                continue;
            };
            match event.event {
                EventType::ButtonPressed(button, code) => {
                    held.push((event.id, name(button, code)));
                    tell(name(button, code), true);
                }
                EventType::ButtonReleased(button, code) => {
                    held.retain(|(id, held)| (*id, held) != (event.id, &name(button, code)));
                    tell(name(button, code), false);
                }
                EventType::Disconnected => {
                    for (_, up) in held.extract_if(.., |(id, _)| *id == event.id) {
                        tell(up, false);
                    }
                }
                _ => {}
            }
        }
    });
}

/// What people call a button, as printed on most controllers. One that is on no usual controller has its number, from 1. The
/// user's choices are saved with these names, so they never change.
fn name(button: Button, code: Code) -> String {
    let known = match button {
        Button::South => "A",
        Button::East => "B",
        Button::West => "X",
        Button::North => "Y",
        Button::C => "C",
        Button::Z => "Z",
        Button::LeftTrigger => "LB",
        Button::LeftTrigger2 => "LT",
        Button::RightTrigger => "RB",
        Button::RightTrigger2 => "RT",
        Button::Select => "Select",
        Button::Start => "Start",
        Button::Mode => "Mode",
        Button::LeftThumb => "L3",
        Button::RightThumb => "R3",
        Button::DPadUp => "Up",
        Button::DPadDown => "Down",
        Button::DPadLeft => "Left",
        Button::DPadRight => "Right",
        Button::Unknown => return number(code.into_u32()).to_string(),
    };
    known.to_owned()
}

/// The number of a button from what the system calls it. Windows counts from 0; Linux says 1 for "a key" in the upper half,
/// and its first button is 0x100.
fn number(code: u32) -> u32 {
    const FIRST: u32 = if cfg!(target_os = "linux") { (1 << 16) | 0x100 } else { 0 };
    code.checked_sub(FIRST).unwrap_or(code) + 1
}
