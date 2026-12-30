//! The pointer as the whole app sees it: one sample per window, and a hover filter for pens.
//!
//! Paint overlays that each read hover_pos or interact_pos vanished with a pen (QA-0178..0180): `Pointer::of` is the
//! one answer. egui restarts every tooltip's wait on each pointer move, and a pen never rests (QA-0118, 0230), so
//! `steady_hover` hides a hovering pen's shiver from egui while the sample keeps the true position. The sample also
//! times the hand (`Pointer::speed`) from the raw moves, so a slow frame or several moves in one pass do not change it.

use egui::{Context, Event, Id, Pos2, RawInput, Response, Vec2};

/// How far a hovering pen may wander from where it settled before egui hears of the move (logical pixels). A mouse
/// has no such shake, so it is never filtered.
const PEN_DWELL: f32 = 3.0;
/// A pen that gave pressure or tilt this recently (seconds) still counts as the pointer in use.
const PEN_RECENT: f64 = 2.0;
/// How quickly the hand's speed follows its moves (seconds): long enough to smooth uneven event timing, short
/// enough that a stroke speeding up shows within a few stamps.
const SPEED_SMOOTH: f32 = 0.06;

/// Where the pointer is now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    /// The true position, unfiltered, kept while a button or the pen is down; `None` once it left the window.
    pub pos: Option<Pos2>,
    /// How fast the hand moves, in logical pixels per second, smoothed over `SPEED_SMOOTH`.
    pub speed: f32,
}

impl Pointer {
    /// The sample for the window being drawn.
    pub fn of(ctx: &Context) -> Pointer {
        // Asked before `data`, never inside it: both lock the context, and Kiln froze for good when the pen's thread asked
        // for a repaint between the two.
        let id = sample_id(ctx.viewport_id());
        let sample = ctx.data(|d| d.get_temp::<Sample>(id)).unwrap_or_default();
        Pointer { pos: sample.exact, speed: sample.speed }
    }
}

fn sample_id(viewport: egui::ViewportId) -> Id {
    Id::unique(("pointer_sample", viewport))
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
    /// When the pen last sent a frame or pressure.
    pen_at: Option<f64>,
    /// The hand's speed (logical pixels per second), where it was when that was last worked out, and when.
    speed: f32,
    timed: Option<(Pos2, f64)>,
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
                // A press starts the hand from rest where it lands: a pen put down elsewhere did not travel there.
                if *pressed {
                    (self.speed, self.timed) = (0.0, Some((*pos, now)));
                }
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
        self.time(now);
    }

    /// Works out the hand's speed for this pass: the distance since the last pass over the time between them, eased
    /// in over `SPEED_SMOOTH`. A pass without moves eases it towards rest.
    fn time(&mut self, now: f64) {
        let Some(at) = self.exact else {
            (self.speed, self.timed) = (0.0, None);
            return;
        };
        let Some((from, then)) = self.timed else {
            self.timed = Some((at, now));
            return;
        };
        let dt = (now - then) as f32;
        if dt <= 0.0 {
            return;
        }
        let ease = 1.0 - (-dt / SPEED_SMOOTH).exp();
        self.speed += (from.distance(at) / dt - self.speed) * ease;
        self.timed = Some((at, now));
    }
}

/// Where the pointer is, or where it was let go. A pen lifted clear of the tablet sends its release and
/// `PointerGone` in one pass, and `latest_pos` is empty by then: whatever acts on a release asks here.
pub fn at_or_released(p: &egui::PointerState) -> Option<Pos2> {
    p.latest_pos().or_else(|| p.interact_pos().filter(|_| p.any_released()))
}

/// Where the button went down for the drag that starts now. egui calls it a drag only once the pointer moved some
/// points, or a whole frame later when frames are slow, so the pointer itself is no longer where the hand began.
pub fn drag_start(resp: &Response) -> Option<Pos2> {
    let pressed = resp.ctx.input(|i| i.pointer.press_origin()).filter(|_| resp.drag_started())?;
    Some(resp.ctx.layer_transform_from_global(resp.layer_id).map_or(pressed, |to_layer| to_layer * pressed))
}

/// How far the drag went since the last frame. The first step holds the way from the press too, so the steps add up to
/// the whole pull.
pub fn drag_step(resp: &Response) -> Vec2 {
    if resp.drag_started() { resp.total_drag_delta().unwrap_or_default() } else { resp.drag_delta() }
}

/// Runs on each window's raw input (`app::shell::window_input`), after pen and test events were added and before the pen's
/// touches are taken out for `tablet::merged`.
pub fn steady_hover(ctx: &Context, raw: &mut RawInput, pen_fed: bool) {
    let id = sample_id(raw.viewport_id);
    let mut sample = ctx.data(|d| d.get_temp::<Sample>(id)).unwrap_or_default();
    let now = raw.time.unwrap_or(0.0);
    if pen_fed {
        sample.pen_at = Some(now);
    }
    sample.absorb(&mut raw.events, now, crate::platform::tablet::tilt().is_some());
    ctx.data_mut(|d| d.insert_temp(id, sample));
}

/// Asks egui to throw this pass away and draw again at once (`Context::request_discard`, used to hide a sizing pass),
/// unless the pass carries input other than pointer moves or a button is held (a press whose widget is missing from the
/// redrawn pass is forgotten, and its release clicks nothing). egui hands a frame's input only to its first pass, so a
/// thrown-away first pass loses its press, release, keys and scroll: with a canvas open a bar re-measured on every
/// frame, and a Brushes tile never saw its click (QA-0254). A pass with input is shown as drawn instead; the next
/// frame lays out from the new sizes. Kiln's discards go through here (measured windows, `ui/window.rs`, ask egui themselves).
pub fn discard_pass(ctx: &Context, reason: &'static str) {
    if ctx.input(|i| carries_input(&i.raw.events) || i.pointer.any_down()) {
        return;
    }
    ctx.request_discard(reason);
}

/// Whether these events would be lost if their pass were thrown away: anything but a pointer move, which the next
/// pass still knows from where the pointer is.
fn carries_input(events: &[Event]) -> bool {
    events.iter().any(|e| !matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_)))
}

#[cfg(test)]
#[path = "../../tests/unit/ui/pointer/tests.rs"]
mod tests;
