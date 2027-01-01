//! A stroke, drawn on a layer as the pen moves. It keeps what was under every pixel it touched, so each stamp draws those
//! pixels again from what was there and nothing is painted twice.

use std::sync::Arc;

use kiln_base::blend::BlendSpace;
use kiln_layers::{Area, Pixels};

use crate::brush::Brush;
use crate::dab::Look;
use crate::edges::{self, Finish, Relief};
use crate::filter::Filters;
use crate::grain::Paper;
use crate::pictures::{Pics, pictures};
use crate::pigment::Mixer;
use crate::planner::Planner;
use crate::point::Point;
use crate::settings::key;
use crate::wet::Carry;

mod brings;
mod cells;
mod finish;
mod group;
mod lay;
mod path;
mod show;
mod steady;
mod tiles;

pub use brings::{Paints, Source, healed, is_first_colour};
pub use group::Group;

/// What a stroke paints with besides its brush.
#[derive(Clone, Default)]
pub struct Setup {
    pub colour: [u8; 3],
    /// The other colour, which some brushes run or mix towards.
    pub second: [u8; 3],
    /// Whether the colour and the second one are transparent: a brush that paints in a pattern erases where one is.
    pub clear: [bool; 2],
    pub erase: bool,
    /// Keeps the opacity of every pixel.
    pub lock_opacity: bool,
    /// The numbers that colours are blended in.
    pub space: BlendSpace,
    /// Where a brush that copies takes its picture from. Without it, it paints the colour.
    pub source: Option<Source>,
    /// What a wet brush that looks at all layers sees (`Stroke::looks_at_all`).
    pub all: Option<Pixels>,
    /// The paper of the canvas, which the stamps catch on.
    pub paper: Option<Paper>,
    /// The point that lines run to, for brushes that follow Perspective.
    pub vanishing: Option<(f32, f32)>,
    /// What a filter brush runs. Without it, it paints nothing.
    pub filters: Option<&'static Filters>,
    /// The area it stays inside.
    pub within: Option<Area>,
}

/// The pen at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    /// Where it is on the canvas, in pixels.
    pub at: (f32, f32),
    /// 0 to 1.
    pub pressure: f32,
    /// 0 upright to 1 flat.
    pub tilt: f32,
    /// Which way it leans, in radians.
    pub direction: f32,
    /// How fast the hand moves, in logical pixels on screen each second: zoom and a slow frame do not change it.
    pub speed: f32,
    /// How far it is turned around itself, in turns. None when it cannot tell.
    pub rotation: Option<f32>,
    /// The wheel of an airbrush, 0 to 1. None when it has none.
    pub wheel: Option<f32>,
    /// Seconds, on a clock of the caller's choice.
    pub time: f64,
}

impl Pen {
    /// A mouse, which presses fully and stands upright.
    pub fn mouse(at: (f32, f32), time: f64) -> Pen {
        Pen { at, pressure: 1.0, tilt: 0.0, direction: 0.0, speed: 0.0, rotation: None, wheel: None, time }
    }
}

/// A stroke that is being drawn.
pub struct Stroke {
    brush: Brush,
    setup: Setup,
    pictures: Arc<Pics>,
    look: Look,
    paints: Paints,
    finish: Finish,
    /// Set when the brush mixes like paint: its colour mixes with what is under it.
    mixer: Option<Mixer>,
    /// How thick paint catches the light.
    relief: Option<Relief>,
    /// How much the paint settles into the paper, 0 to 1.
    granulation: f32,
    group: Group,
    planner: Planner,
    /// The steadied points so far.
    points: Vec<Point>,
    /// How many pieces between `points` are drawn: a piece waits for the point after it (see `plan_curve`).
    drawn: usize,
    /// The last point of the pen as it came, before the steadying.
    pointer: Point,
    /// The first point the next pieces may bend through: a sharp corner cuts the curve there.
    knot: usize,
    /// Where the steadied pen is.
    steadied: (f32, f32),
    steady: steady::Steady,
    /// Which way the pen leaned when that could last be told.
    direction: f32,
    began: f64,
    /// When a resting pen last added paint.
    last_rest: f64,
}

/// A hand as fast as this, in logical pixels on screen each second, counts as full speed for brushes that follow it.
pub const FAST_HAND: f32 = 1800.0;
/// The speed of a hand at rest.
const AT_REST: f32 = 0.05;
/// Below this lean (about 4 degrees) the direction of the pen is too unsteady to follow.
const STEADY_TILT: f32 = 0.05;
/// How far from a vanishing point Perspective reaches half its value, in pixels.
const PERSPECTIVE_REACH: f32 = 300.0;

impl Stroke {
    /// A stroke that has not begun. Copies of one stroke, such as mirrored ones, have the same `group`.
    pub fn new(brush: &Brush, setup: Setup, group: &Group) -> Stroke {
        let light = |colour: [u8; 3]| colour.map(|v| f32::from(v) / 255.0);
        Stroke {
            pictures: pictures(brush),
            look: Look { main: light(setup.colour), second: light(setup.second) },
            // A stroke that erases only lifts paint: it neither dithers nor copies, whatever the brush says.
            paints: if setup.erase { Paints::Colour } else { Paints::of(brush) },
            finish: Finish::new(brush),
            mixer: brush.mixes_like_paint().then(Mixer::default),
            relief: Relief::new(brush),
            granulation: edges::granulation(brush),
            group: group.clone(),
            planner: Planner::new(brush, group.seed()),
            points: vec![],
            drawn: 0,
            pointer: Point::default(),
            knot: 0,
            steadied: (0.0, 0.0),
            steady: Default::default(),
            direction: 0.0,
            began: 0.0,
            last_rest: 0.0,
            brush: brush.clone(),
            setup,
        }
    }

    /// Whether the brush looks at all layers: give it `Setup::all`.
    pub fn looks_at_all(brush: &Brush) -> bool {
        brush.on(key::WET_ON) && brush.on(key::WET_ALL)
    }

    /// Whether the paint on the brush goes on to the next stroke (a wet brush that is not cleaned).
    pub fn keeps_paint(brush: &Brush) -> bool {
        brush.on(key::WET_ON) && !brush.on(key::WET_CLEAN)
    }

    /// Starts from the paint that the last stroke left on the brush. Call it before the first point.
    pub fn resume(&mut self, paint: Carry) {
        self.planner.resume(paint);
    }

    /// The paint on the brush now.
    pub fn carried(&self) -> Option<Carry> {
        self.planner.carried()
    }

    /// What the brush follows of the pen, at `at`.
    fn point(&mut self, pen: &Pen, at: (f32, f32)) -> Point {
        // Near upright the direction comes from readings of a degree or two and jumps by quarter turns. The last one is kept,
        // or a tip that follows it would spin.
        if pen.tilt >= STEADY_TILT {
            self.direction = pen.direction;
        }
        Point {
            x: at.0,
            y: at.1,
            p: pen.pressure.clamp(0.0, 1.0),
            tilt: pen.tilt.clamp(0.0, 1.0),
            az: self.direction,
            speed: (pen.speed / FAST_HAND).clamp(AT_REST, 1.0),
            time: (pen.time - self.began) as f32,
            rot: pen.rotation.map_or(1.0, |turns| turns.rem_euclid(1.0)),
            tang: pen.wheel.unwrap_or(1.0).clamp(0.0, 1.0),
            // 0 on the vanishing point, closing on 1 far from it.
            persp: self.setup.vanishing.map_or(1.0, |(x, y)| {
                let far = (at.0 - x).hypot(at.1 - y);
                far / (far + PERSPECTIVE_REACH)
            }),
            ..Point::default()
        }
    }

    /// The pen lands.
    fn begin(&mut self, c: &mut Pixels, pen: &Pen) {
        (self.began, self.last_rest, self.steadied) = (pen.time, pen.time, pen.at);
        self.steady.forget(pen.time);
        let point = self.point(pen, pen.at);
        self.pointer = point;
        self.points.push(point);
        self.group.with(|g| g.drop_tail(c));
        self.walk(c, point, point);
        self.show_laid(c);
    }

    /// Takes in a point of the pen, the first one too. Nothing is drawn yet: a frame takes in every point it got, then calls
    /// [`Stroke::show`] once. `steady` false leaves out the steadying, as for the last point.
    pub fn follow(&mut self, c: &mut Pixels, pen: &Pen, steady: bool) {
        if self.points.is_empty() {
            return self.begin(c, pen);
        }
        self.group.with(|g| g.drop_tail(c));
        // A pen that moves does not rest: the airbrush waits its whole time after the last move.
        self.last_rest = pen.time;
        let at = if steady {
            self.steadied(pen.at, pen.time)
        } else {
            self.steady.forget(pen.time);
            pen.at
        };
        self.steadied = at;
        let point = self.point(pen, at);
        self.points.push(point);
        self.pointer = Point { x: pen.at.0, y: pen.at.1, ..point };
    }

    /// Call it while the pen is down and still: a brush that builds up adds a stamp each time its rate has passed. Returns
    /// whether it is such a brush, and so has to be asked again.
    pub fn rest(&mut self, c: &mut Pixels, pen: &Pen) -> bool {
        if self.points.is_empty() || !self.brush.on(key::BUILD_UP) {
            return false;
        }
        let rate = f64::from(self.brush.num(key::AIRBRUSH_RATE).max(10.0)) / 1000.0;
        if pen.time - self.last_rest >= rate {
            self.last_rest = pen.time;
            self.stamp(c, pen);
        }
        true
    }

    /// One more stamp where the steadied pen is.
    fn stamp(&mut self, c: &mut Pixels, pen: &Pen) {
        let point = self.point(pen, self.steadied);
        // The piece that led there is drawn first.
        self.flush(c);
        let dabs = self.plan(c, |stroke, under, dabs| stroke.planner.stamp_at(&stroke.brush, &stroke.look, point, under, dabs));
        self.lay(c, &dabs);
        self.show_laid(c);
    }

    /// Draws what `follow` took in since the last time and, up to the pen, the piece that is still a guess.
    pub fn show(&mut self, c: &mut Pixels) {
        Stroke::show_together(&mut [self], c);
    }
}

/// Whether the brush works on the paint that is there, and not with a colour of its own: a wet or smearing one, or one that
/// copies or filters.
pub fn works_on_paint(brush: &Brush) -> bool {
    brush.on(key::WET_ON) || crate::blurred::carries_no_paint(brush) || !matches!(Paints::of(brush), Paints::Colour | Paints::Dither)
}
