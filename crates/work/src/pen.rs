//! A pen, for the interface and for what draws with it.
//!
//! egui has no word for a pen: how hard it presses comes as a touch. But egui then takes the pen for a finger, for the rest
//! of the day: lists scroll when it drags, and words cannot be selected. So [`absorb`] takes these touches out before egui
//! sees them, and [`events`] gives them back to a brush.
//!
//! On Wayland nothing comes at all, and [`Pen`] makes the events of what [`kiln_system::pen`] reads.
use egui::{Context, Event, Id, Modifiers, PointerButton, Pos2, RawInput, TouchDeviceId, TouchId, TouchPhase, ViewportId, pos2};
use kiln_system::pen::{Button, PenFrame};
use std::collections::{HashMap, HashSet};

/// The number of the pens that Kiln reads itself.
const OWN: TouchDeviceId = TouchDeviceId(0x7e4_7ab1e7);

/// Makes the events of the pens: those that a mouse gives, and touches that say how hard a pen presses.
#[derive(Clone, Debug, Default)]
pub struct Pen {
    /// Each end of a pen goes its own way.
    ends: HashMap<u32, End>,
}

/// What one end of a pen did until now.
#[derive(Clone, Debug, Default)]
struct End {
    at: Option<Pos2>,
    pressure: Option<f32>,
    is_down: bool,
    /// The buttons that are held.
    held: Vec<PointerButton>,
}

impl Pen {
    /// The events of one frame of a pen. `zoom` is the size of the interface, and `modifiers` are the keys that are held.
    pub fn events(&mut self, frame: &PenFrame, zoom: f32, modifiers: Modifiers) -> Vec<Event> {
        let end = self.ends.entry(frame.end).or_default();
        end.pressure = frame.pressure.map(|pressure| pressure.clamp(0.0, 1.0)).or(end.pressure);
        end.at = frame.at.map(|(x, y)| pos2(x, y) / zoom).or(end.at);
        let Some(at) = end.at else { return vec![] };
        let click = |button, pressed| Event::PointerButton { pos: at, button, pressed, modifiers };
        let mut events = vec![];
        let lands = frame.touches == Some(true) && !end.is_down;
        end.is_down |= lands;
        // Before the move, as Windows does it: so each piece of a stroke gets its own pressure.
        if end.is_down && (lands || frame.at.is_some() || frame.pressure.is_some()) {
            events.push(touch(&PenTouch { phase: TouchPhase::Move, pressure: end.pressure, at, after: 0 }));
        }
        if frame.at.is_some() {
            events.push(Event::PointerMoved(at));
        }
        if lands {
            events.push(click(PointerButton::Primary, true));
        }
        if end.is_down && frame.touches == Some(false) {
            end.is_down = false;
            events.push(click(PointerButton::Primary, false));
        }
        for (button, pressed) in &frame.buttons {
            // As Linux desktops do it: the lower one moves the view, and the upper one opens the menu.
            let button = match button {
                Button::Lower => PointerButton::Middle,
                Button::Upper => PointerButton::Secondary,
            };
            end.held.retain(|held| *held != button);
            if *pressed {
                end.held.push(button);
            }
            events.push(click(button, *pressed));
        }
        if frame.gone {
            let tip = end.is_down.then_some(PointerButton::Primary);
            events.extend(tip.into_iter().chain(end.held.drain(..)).map(|held| click(held, false)));
            events.push(Event::PointerGone);
            self.ends.remove(&frame.end);
        }
        events
    }
}

/// What a touch of a pen said.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PenTouch {
    phase: TouchPhase,
    pressure: Option<f32>,
    at: Pos2,
    /// How many of the other events of the frame came before it.
    after: usize,
}

/// The touch as egui says it.
fn touch(touch: &PenTouch) -> Event {
    Event::Touch { device_id: OWN, id: TouchId(0), phase: touch.phase, pos: touch.at, force: touch.pressure }
}

/// Where the touches of a window are kept.
fn touches_id(window: ViewportId) -> Id {
    Id::unique(("pen_touches", window))
}

/// Takes the touches of a pen out of what a window hears, and keeps them for [`events`]. Those of a finger stay.
pub fn absorb(ctx: &Context, raw: &mut RawInput) {
    // The lift of a pen says no pressure, so the pens are remembered.
    let pens = Id::unique("pens");
    let mut known: HashSet<u64> = ctx.data(|d| d.get_temp(pens)).unwrap_or_default();
    let (mut touches, mut others) = (vec![], 0);
    raw.events.retain(|event| {
        if let Event::Touch { device_id, phase, pos, force, .. } = event {
            if force.is_some() || *device_id == OWN {
                known.insert(device_id.0);
            }
            if known.contains(&device_id.0) {
                touches.push(PenTouch { phase: *phase, pressure: *force, at: *pos, after: others });
                return false;
            }
        }
        others += 1;
        true
    });
    ctx.data_mut(|d| {
        d.insert_temp(pens, known);
        d.insert_temp(touches_id(raw.viewport_id), touches);
    });
}

/// What the window that is drawn heard in this frame, with the touches of a pen where they came. For what draws with it:
/// egui must not get these.
pub fn events(ctx: &Context) -> Vec<Event> {
    let touches: Vec<PenTouch> = ctx.data(|d| d.get_temp(touches_id(ctx.viewport_id()))).unwrap_or_default();
    let mut events = ctx.input(|input| input.events.clone());
    // From the last one, so that the places of those before it stay right.
    for pen in touches.iter().rev() {
        events.insert(pen.after.min(events.len()), touch(pen));
    }
    events
}
