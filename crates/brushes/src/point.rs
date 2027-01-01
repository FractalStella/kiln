//! One place of the pen along a stroke, and the numbers that the settings of a brush follow there.

use crate::settings::{
    DIST, ELEV, FADE, FUZZ_STROKE, Follow, PERSP, PRESS, PRESS_IN, RAND, ROT, SENSORS, SPEED, TANG, TILT, TILT_DIR, TILT_X, TILT_Y, TIME,
};

/// Where the pen is and what brushes can follow there.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub p: f32,
    pub tilt: f32,
    pub az: f32,
    pub speed: f32,
    /// Seconds since the stroke began (the Time sensor); 0 where the caller has no clock.
    pub time: f32,
    /// Worked out by the planner for each stamp: the most pressure so far (Pressure in), the length drawn in brush
    /// sizes (Distance, 0 to 1) and the stroke's one random number (Fuzzy stroke).
    pub pin: f32,
    pub dist: f32,
    pub fuzz: f32,
    /// The pen's barrel rotation (a turn, 0 to 1) and tangential pressure (the airbrush wheel, 0 to 1), and how far
    /// the point is from the stroke's vanishing point (0 at it, towards 1 far away; 1 where there is none).
    pub rot: f32,
    pub tang: f32,
    pub persp: f32,
}

impl Default for Point {
    fn default() -> Point {
        // A point with no reading of the pen's wheel or a vanishing point is at their full value, so a brush that
        // follows them is not dimmed by a mouse.
        Point {
            x: 0.0,
            y: 0.0,
            p: 0.0,
            tilt: 0.0,
            az: 0.0,
            speed: 0.0,
            time: 0.0,
            pin: 0.0,
            dist: 0.0,
            fuzz: 0.0,
            rot: 1.0,
            tang: 1.0,
            persp: 1.0,
        }
    }
}

/// A pen input (0 to 1) as the dynamic reads it: turned round when the dynamic is reversed.
pub fn reversed(d: Follow, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if d.reverse { 1.0 - x } else { x }
}

/// The share, 0 to 1, that a setting gets from what it follows.
pub fn followed(d: Follow, pt: &Point, r: f32, idx: usize, fade: f32) -> f32 {
    let src = d.inputs;
    // Each input answers on its own curve (`Follow::curve_of`), between the lowest value and 1.
    let k = |bit: u32, x: f32| d.min + (1.0 - d.min) * reversed(d, x).powf(d.curve_of(bit).max(0.05));
    let mut parts = [1.0f32; SENSORS];
    let mut n = 0;
    let mut put = |v: f32| {
        parts[n] = v;
        n += 1;
    };
    if src & PRESS != 0 {
        put(k(PRESS, pt.p));
    }
    if src & TILT != 0 {
        put(k(TILT, pt.tilt));
    }
    if src & SPEED != 0 {
        put(k(SPEED, 1.0 - pt.speed));
    }
    if src & FADE != 0 {
        // Reversed, the setting fades in over the steps instead of out.
        put(1.0 - (1.0 - d.min) * reversed(d, idx as f32 / fade.max(1.0)));
    }
    if src & RAND != 0 {
        put(1.0 - d.jitter * r);
    }
    if src & PRESS_IN != 0 {
        put(k(PRESS_IN, pt.pin));
    }
    if src & DIST != 0 {
        put(k(DIST, 1.0 - pt.dist));
    }
    if src & TIME != 0 {
        put(k(TIME, 1.0 - (pt.time / TIME_SPAN).min(1.0)));
    }
    if src & FUZZ_STROKE != 0 {
        put(1.0 - d.jitter * pt.fuzz);
    }
    // The lean as two numbers, each 0 to 1 with upright in the middle (a mouse leans nowhere).
    if src & TILT_X != 0 {
        put(k(TILT_X, 0.5 + 0.5 * pt.tilt * pt.az.cos()));
    }
    if src & TILT_Y != 0 {
        put(k(TILT_Y, 0.5 + 0.5 * pt.tilt * pt.az.sin()));
    }
    if src & TILT_DIR != 0 {
        put(k(TILT_DIR, pt.az.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU));
    }
    if src & ELEV != 0 {
        put(k(ELEV, 1.0 - pt.tilt));
    }
    if src & ROT != 0 {
        put(k(ROT, pt.rot));
    }
    if src & TANG != 0 {
        put(k(TANG, pt.tang));
    }
    if src & PERSP != 0 {
        put(k(PERSP, pt.persp));
    }
    combine(d.mix, &parts[..n])
}

/// The inputs of a dynamic as one value (`MIXES`); no input at all leaves the setting as it is.
fn combine(mix: u8, parts: &[f32]) -> f32 {
    let Some(&first) = parts.first() else { return 1.0 };
    let (hi, lo) = parts.iter().fold((first, first), |(h, l), &p| (h.max(p), l.min(p)));
    match mix {
        1 => parts.iter().sum::<f32>().min(1.0),
        2 => hi,
        3 => lo,
        4 => hi - lo,
        _ => parts.iter().product(),
    }
}

/// Seconds a stroke takes to run the Time sensor from its start to its end.
const TIME_SPAN: f32 = 3.0;
