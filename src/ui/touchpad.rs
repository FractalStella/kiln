//! Mouse wheel or touchpad: one answer for every canvas that zooms with the wheel (QA-0268).
//!
//! egui merges both into `smooth_scroll_delta`, so a canvas that zooms on scroll turned a touchpad's two-finger
//! slide into a zoom and could never pan. `Scroll::of` splits the same smoothed delta by what produced it: a wheel
//! zooms, a touchpad pans (its pinch already arrives as `zoom_delta`). A wheel notch is a whole number of lines;
//! pixel deltas and fractional lines (Windows precision touchpads report those) come from a touchpad.

use egui::{Context, Event, Id, MouseWheelSource, MouseWheelUnit, Vec2};

/// Where a frame's scroll should go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    /// Wheel scroll (points, up is positive) for zooming.
    pub wheel: f32,
    /// Touchpad scroll (points) for moving the view: content follows the fingers.
    pub pan: Vec2,
}

impl Scroll {
    /// This frame's scroll, routed by the device that last scrolled.
    pub fn of(ctx: &Context) -> Scroll {
        let id = Id::unique("scroll_is_touchpad");
        let (smooth, events) = ctx.input(|i| (i.smooth_scroll_delta, i.events.iter().filter_map(wheel_event).collect::<Vec<_>>()));
        // egui keeps easing the smoothed delta for a few frames after the last event, so the device is remembered.
        let pad = match events.last() {
            Some(&p) => {
                ctx.data_mut(|d| d.insert_temp(id, p));
                p
            }
            None => ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false),
        };
        if pad { Scroll { wheel: 0.0, pan: smooth } } else { Scroll { wheel: smooth.y, pan: Vec2::ZERO } }
    }
}

/// `Some(true)` for a touchpad's scroll event, `Some(false)` for a wheel's; `None` for other events and for scrolls
/// that egui turns into a zoom (Ctrl or Command held, which is also how touchpad pinch arrives on Windows).
fn wheel_event(e: &Event) -> Option<bool> {
    match e {
        Event::MouseWheel { unit, delta, modifiers, source, .. } if !modifiers.command && !modifiers.ctrl => {
            Some(from_touchpad(*source, *unit, *delta))
        }
        _ => None,
    }
}

/// Whether one wheel event came from a touchpad: what the platform says, else guessed from the units.
pub fn from_touchpad(source: MouseWheelSource, unit: MouseWheelUnit, delta: Vec2) -> bool {
    match source {
        MouseWheelSource::Wheel => return false,
        MouseWheelSource::Trackpad | MouseWheelSource::Momentum => return true,
        MouseWheelSource::Unknown => {}
    }
    match unit {
        MouseWheelUnit::Point => true,
        MouseWheelUnit::Page => false,
        MouseWheelUnit::Line => delta.x != 0.0 || delta.y.fract() != 0.0,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/touchpad/tests.rs"]
mod tests;
