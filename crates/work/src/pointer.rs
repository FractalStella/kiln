//! Where the pointer is, for a pen as well as a mouse.
//!
//! egui starts the wait of a tooltip again on every move, and a pen is never still. So [`steady_hover`] hides from egui
//! the small moves of a pen that hovers, while [`Pointer`] keeps the true place, and the speed of the hand.
use egui::{Context, Event, Id, Pos2, RawInput, ViewportId};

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
        let sample = ctx.data(|d| d.get_temp::<Sample>(sample_id(ctx.viewport_id()))).unwrap_or_default();
        Pointer { pos: sample.exact, speed: sample.speed }
    }
}

/// Each window has its own.
fn sample_id(viewport: ViewportId) -> Id {
    Id::unique(("pointer_sample", viewport))
}

/// What the raw events of the window said, kept between passes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sample {
    /// The newest position any event gave.
    exact: Option<Pos2>,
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
    /// `now` is the time of the pass in seconds.
    fn read(&mut self, events: &mut Vec<Event>, now: f64) {
        let pen = self.pen_at.is_some_and(|t| now - t < PEN_RECENT);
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

/// Runs on the raw input of every window, before egui sees it. `pen` says whether a pen moved or leans in this frame.
pub fn steady_hover(ctx: &Context, raw: &mut RawInput, pen: bool) {
    let id = sample_id(raw.viewport_id);
    let mut sample = ctx.data(|d| d.get_temp::<Sample>(id)).unwrap_or_default();
    let now = raw.time.unwrap_or(0.0);
    if pen {
        sample.pen_at = Some(now);
    }
    sample.read(&mut raw.events, now);
    ctx.data_mut(|d| d.insert_temp(id, sample));
}
