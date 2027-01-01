//! Steadies a shaking hand.

use super::Stroke;
use crate::settings::key;

/// How many points of the pen Average looks back over at most.
const AVERAGED: usize = 25;

/// Dyna moves its weight in steps of this many seconds, so the spring is steady whatever the pen's rate.
const DYNA_STEP: f32 = 1.0 / 240.0;

/// What the steadying remembers between two points of the pen.
#[derive(Default)]
pub(super) struct Steady {
    /// The last points as they came, newest last (Average).
    tail: Vec<(f32, f32)>,
    /// How fast the weight of Dyna moves, in pixels per second.
    speed: (f32, f32),
    /// When the weight was last moved.
    at: f64,
}

impl Steady {
    /// Starts from nothing at this time.
    pub(super) fn forget(&mut self, now: f64) {
        self.tail.clear();
        (self.speed, self.at) = ((0.0, 0.0), now);
    }
}

impl Stroke {
    /// Where the steadied pen goes for the pen point `raw`, in the way the brush steadies. `now` is the time.
    pub(super) fn steadied(&mut self, raw: (f32, f32), now: f64) -> (f32, f32) {
        let b = &self.brush;
        let amount = (b.num(key::STEADY) / 100.0).clamp(0.0, 0.95);
        let mode = b.pick(key::STEADY_MODE);
        if amount <= 0.0 {
            self.steady.forget(now);
            return raw;
        }
        let pen = self.steadied;
        match mode {
            // The mean of the last pen points: the stronger, the more of them.
            1 => {
                let tail = &mut self.steady.tail;
                tail.push(raw);
                if tail.len() > AVERAGED {
                    tail.remove(0);
                }
                let n = ((1.0 + amount * (AVERAGED - 1) as f32).round() as usize).clamp(1, tail.len());
                let last = &tail[tail.len() - n..];
                let sum = last.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
                (sum.0 / n as f32, sum.1 / n as f32)
            }
            // The brush is dragged on a string of fixed length: it moves only when the pen pulls it tight.
            2 => {
                let string = b.num(key::STEADY_STRING).max(0.0);
                let (dx, dy) = (raw.0 - pen.0, raw.1 - pen.1);
                let d = dx.hypot(dy);
                if d <= string || d < 1e-4 {
                    pen
                } else {
                    let pull = (d - string) / d;
                    (pen.0 + dx * pull, pen.1 + dy * pull)
                }
            }
            // A weight on a spring towards the pen (Krita's Dynamic brush): Mass sets how slow it is to follow,
            // Drag how much it overshoots before it settles.
            3 => {
                let mass = b.num(key::STEADY_MASS) / 100.0;
                let drag = b.num(key::STEADY_DRAG) / 100.0;
                let omega = 1.0 / (0.01 + 0.25 * mass);
                let damping = 2.0 * omega * (0.3 + drag);
                let mut left = ((now - self.steady.at) as f32).clamp(0.001, 0.05);
                self.steady.at = now;
                let (mut at, mut v) = (pen, self.steady.speed);
                while left > 0.0 {
                    let h = left.min(DYNA_STEP);
                    v.0 += (omega * omega * (raw.0 - at.0) - damping * v.0) * h;
                    v.1 += (omega * omega * (raw.1 - at.1) - damping * v.1) * h;
                    at = (at.0 + v.0 * h, at.1 + v.1 * h);
                    left -= h;
                }
                self.steady.speed = v;
                at
            }
            // The pen follows part of the way each point.
            _ => {
                let follow = 1.0 - amount;
                (pen.0 + (raw.0 - pen.0) * follow, pen.1 + (raw.1 - pen.1) * follow)
            }
        }
    }
}
