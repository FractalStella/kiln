//! What the mouse or the pen did on a canvas in a frame, as the points that a brush draws through.
use crate::pen_curve::PenCurve;
use egui::{Context, Event, Modifiers, PointerButton, Pos2, TouchPhase, Vec2};
use kiln_brushes::Pen;
use kiln_system::pen::{barrel, lean};
use kiln_work::canvas::View;
use kiln_work::{Pointer, pen};

/// The longest time between two frames that a stroke counts, in seconds: after a pause it goes on as if there was none.
const LONGEST: f64 = 0.1;
/// Some tablets move the mouse along with the pen, and not to the same place. For so many seconds after the pen was heard, what
/// a mouse says counts only when it is this near to the pen, in points.
const PEN_LEADS: f64 = 0.4;
const NEAR: f32 = 12.0;

/// What happened at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Press(PointerButton, Modifiers),
    Move,
    Lift(PointerButton),
}

/// A point of the mouse or the pen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub act: Act,
    /// On the screen.
    pub at: Pos2,
    /// On the canvas.
    pub pen: Pen,
}

/// A frame of it.
#[derive(Clone, Debug, Default)]
pub struct Read {
    pub points: Vec<Point>,
    /// Where it is when it did not move.
    pub still: Option<Pen>,
    /// No button is down any more, or the window lost the keyboard: a drag is over, also when nobody said that it was let go.
    pub is_up: bool,
}

/// Reads them, for one window.
#[derive(Clone, Debug, Default)]
pub struct Points {
    /// What counts of it.
    pub curve: PenCurve,
    /// How hard the pen presses. None for a mouse, which says nothing.
    pressure: Option<f32>,
    /// Where the pen touches, and when it was heard.
    touch: Option<(Pos2, f64)>,
    /// The time of the last frame.
    last: f64,
}

impl Points {
    /// What happened in this frame, in the order in which it did. Call it once in a frame of its window.
    pub fn read(&mut self, ctx: &Context, view: &View) -> Read {
        let now = ctx.input(|i| i.time);
        let events = pen::events(ctx);
        let moves = events.iter().filter(|event| matches!(event, Event::PointerMoved(_))).count();
        let (since, mut moved) = (std::mem::replace(&mut self.last, now), 0);
        // The moves of one frame came one after the other since the last one.
        let time = |moved: usize| since.max(now - LONGEST) + (now - since).min(LONGEST) * (moved as f64 / moves.max(1) as f64);
        let mut points = vec![];
        for event in &events {
            let (act, at) = match event {
                Event::Touch { phase, force, pos, .. } => {
                    self.touched(*phase, *force, *pos, now);
                    continue;
                }
                Event::PointerMoved(at) => {
                    moved += 1;
                    (Act::Move, *at)
                }
                Event::PointerButton { pos, button, pressed: true, modifiers } => {
                    if self.touch.is_none_or(|(_, heard)| now - heard > PEN_LEADS) {
                        (self.touch, self.pressure) = (None, None);
                    }
                    (Act::Press(*button, *modifiers), *pos)
                }
                Event::PointerButton { pos, button, pressed: false, .. } => (Act::Lift(*button), *pos),
                Event::PointerGone => {
                    (self.touch, self.pressure) = (None, None);
                    continue;
                }
                _ => continue,
            };
            if !self.is_stray(at, now) {
                points.push(Point { act, at, pen: self.pen(ctx, view, at, time(moved)) });
            }
        }
        let still = Pointer::of(ctx).pos.filter(|_| moves == 0).map(|at| self.pen(ctx, view, at, now));
        // The mouse that goes along with a pen can say anything about its buttons, so then only the window counts.
        let is_up = ctx.input(|i| !i.focused || (self.touch.is_none() && !i.pointer.any_down()));
        Read { points, still, is_up }
    }

    /// Hears how hard the pen presses where it is on no canvas.
    pub fn hear(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        for event in pen::events(ctx) {
            if let Event::Touch { phase, force, pos, .. } = event {
                self.touched(phase, force, pos, now);
            }
        }
    }

    /// How hard the pen presses, as it counts. 1 for a mouse.
    pub fn pressure(&self) -> f32 {
        self.pressure.map_or(1.0, |pressure| self.curve.shape(pressure))
    }
    /// What the pen itself says. None for a mouse.
    pub fn raw_pressure(&self) -> Option<f32> {
        self.pressure
    }

    fn touched(&mut self, phase: TouchPhase, force: Option<f32>, at: Pos2, now: f64) {
        match phase {
            // The pressure stays, for what is left of the stroke.
            TouchPhase::End | TouchPhase::Cancel => self.touch = None,
            TouchPhase::Start | TouchPhase::Move => {
                self.pressure = force.or(self.pressure.filter(|_| phase == TouchPhase::Move));
                if force.is_some() {
                    self.touch = Some((at, now));
                }
            }
        }
    }

    /// Whether this is the mouse that goes along with the pen, and not the pen.
    fn is_stray(&self, at: Pos2, now: f64) -> bool {
        self.touch.is_some_and(|(pen, heard)| now - heard < PEN_LEADS && pen.distance(at) > NEAR)
    }

    fn pen(&self, ctx: &Context, view: &View, at: Pos2, time: f64) -> Pen {
        let at = view.to_picture(at);
        let (leans, barrel) = (lean(), barrel());
        let lean = leans.unwrap_or_default();
        // The pen leans on the screen, and the picture can be turned or mirrored there.
        let way = view.way_to_picture(Vec2::angled(lean.side)).angle();
        Pen {
            at: (at.x, at.y),
            pressure: self.pressure(),
            tilt: lean.tilt,
            direction: if leans.is_none() || (view.is_upright() && !view.flip) { lean.side } else { way },
            speed: Pointer::of(ctx).speed,
            rotation: barrel.turn,
            wheel: barrel.wheel,
            time,
        }
    }
}
