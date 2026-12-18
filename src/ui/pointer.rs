//! The pointer as the whole app sees it: one sample per window, and a hover filter for pens.
//!
//! `Pointer::of` is where code asks "where is the pointer, and is a button or the pen down". Hover position
//! (`hover_pos`) is empty while a pen or finger is down, and `interact_pos` lags or lingers by device, so overlays
//! that each picked one of them vanished with a pen (QA-0178, 0179, 0180). One sample, built once per pass from the
//! events, is the same answer for every overlay, tool and panel.
//!
//! `steady_hover` runs on every window's raw input before egui reads it. A pen held over a tablet never rests: its
//! position shivers by a pixel or two, and egui restarts every tooltip's wait on each move, so tips never opened with
//! a pen (QA-0118, 0123, 0230). A pen that hovers within `PEN_DWELL` of where it last settled sends egui no move, so
//! egui sees a pen at rest and its own tooltips (all of them, whoever wrote them) open after the usual delay. The
//! sample keeps the true position, so what Paint draws under the pen never lags.

use egui::{Context, Event, Id, Pos2, RawInput};

/// How far a hovering pen may wander from where it settled before egui hears of the move (logical pixels). A mouse
/// has no such shake, so it is never filtered.
const PEN_DWELL: f32 = 3.0;
/// A pen that gave pressure or tilt this recently (seconds) still counts as the pointer in use.
const PEN_RECENT: f64 = 2.0;

/// Where the pointer is now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    /// The true position, unfiltered: kept while a button or the pen is down, `None` when it left the window.
    pub pos: Option<Pos2>,
    /// A mouse button, a finger or the pen is down.
    pub held: bool,
}

impl Pointer {
    /// The sample for the window being drawn.
    pub fn of(ctx: &Context) -> Pointer {
        let held = ctx.input(|i| i.pointer.any_down());
        let pos = ctx.data(|d| d.get_temp::<Sample>(sample_id(ctx.viewport_id()))).and_then(|s| s.exact);
        Pointer { pos, held }
    }
}

fn sample_id(viewport: egui::ViewportId) -> Id {
    Id::new(("pointer_sample", viewport))
}

/// What the raw events of the window said, kept between passes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sample {
    /// The newest position any event gave.
    pub(crate) exact: Option<Pos2>,
    /// The position egui was last told about: the centre of the pen's dwell zone.
    anchor: Option<Pos2>,
    /// A button is down (pressed events minus released ones).
    down: u8,
    /// When the pen last gave pressure.
    pen_at: Option<f64>,
}

impl Sample {
    /// Reads `events` (one pass) into the sample and removes the hover moves a resting pen only shivered.
    /// `now` is the pass time in seconds; `tilting` is true while a pen reports its lean.
    pub(crate) fn absorb(&mut self, events: &mut Vec<Event>, now: f64, tilting: bool) {
        let pen = tilting || self.pen_at.is_some_and(|t| now - t < PEN_RECENT);
        events.retain(|e| match e {
            Event::PointerMoved(p) => {
                self.exact = Some(*p);
                let shiver = pen && self.down == 0 && self.anchor.is_some_and(|a| a.distance(*p) <= PEN_DWELL);
                if !shiver {
                    self.anchor = Some(*p);
                }
                !shiver
            }
            Event::PointerButton { pos, pressed, .. } => {
                self.down = if *pressed { self.down.saturating_add(1) } else { self.down.saturating_sub(1) };
                self.exact = Some(*pos);
                self.anchor = Some(*pos);
                true
            }
            Event::Touch { force, .. } => {
                if force.is_some() {
                    self.pen_at = Some(now);
                }
                true
            }
            Event::PointerGone => {
                *self = Sample { pen_at: self.pen_at, ..Sample::default() };
                true
            }
            _ => true,
        });
    }
}

/// Runs on each window's raw input (`App::raw_input_hook`), after pen and test events were added and before the pen's
/// touches are taken out for `tablet::merged`.
pub fn steady_hover(ctx: &Context, raw: &mut RawInput) {
    let id = sample_id(raw.viewport_id);
    let mut sample = ctx.data(|d| d.get_temp::<Sample>(id)).unwrap_or_default();
    sample.absorb(&mut raw.events, raw.time.unwrap_or(0.0), crate::platform::tablet::tilt().is_some());
    ctx.data_mut(|d| d.insert_temp(id, sample));
}

#[cfg(test)]
#[path = "../../tests/unit/ui/pointer/tests.rs"]
mod tests;
