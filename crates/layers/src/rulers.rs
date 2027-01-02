//! Drawing rulers: lines, curves, ellipses and perspectives that strokes follow. They are on a layer of their own, with a
//! symmetry, so that a canvas can have several sets and the eye turns each on and off.

use std::f32::consts::TAU;

use kiln_nodes::id::Id;

use crate::layer::{Kind as LayerKind, Layer};
use crate::layers::Layers;
use crate::symmetry::{Symmetry, Turn};

type Point = (f32, f32);

/// How many points the line of a curve and of an ellipse has.
const PIECES: usize = 96;

/// What is on a layer of rulers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rulers {
    pub list: Vec<Ruler>,
    pub symmetry: Symmetry,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Line,
    /// Through three points.
    Curve,
    /// Its middle, the end of one axis, and a point that says how long the other one is.
    Ellipse,
    /// One, two or three points that lines run to.
    Perspective,
}

impl Kind {
    /// Each with its name in files, and how many points it has at least and at most.
    pub const ALL: [(Kind, &str, [usize; 2]); 4] = [
        (Kind::Line, "line", [2, 2]),
        (Kind::Curve, "curve", [3, 3]),
        (Kind::Ellipse, "ellipse", [3, 3]),
        (Kind::Perspective, "perspective", [1, 3]),
    ];

    pub fn key(self) -> &'static str {
        Kind::ALL.into_iter().find(|row| row.0 == self).map_or("", |row| row.1)
    }

    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|row| row.1 == key).map(|row| row.0)
    }
}

/// One ruler. Its points are places on the canvas: those are its handles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ruler {
    pub kind: Kind,
    pub points: Vec<Point>,
}

fn less(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}
/// How far `a` goes along `b`.
fn along(a: Point, b: Point) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn far(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
/// The direction of `a`. None when it has none.
fn way(a: Point) -> Option<Point> {
    let length = a.0.hypot(a.1);
    (length > 1e-4).then(|| (a.0 / length, a.1 / length))
}

/// The place nearest to `p` on a line without ends.
fn on_line(p: Point, at: Point, direction: Point) -> Point {
    let Some(way) = way(direction) else { return at };
    let t = along(less(p, at), way);
    (at.0 + way.0 * t, at.1 + way.1 * t)
}

/// The place nearest to `p` on a line in pieces.
fn on_path(p: Point, path: &[Point]) -> Point {
    let mut best = (f32::MAX, path.first().copied().unwrap_or(p));
    for two in path.windows(2) {
        let (from, all) = (two[0], less(two[1], two[0]));
        let length = along(all, all);
        let t = if length > 0.0 { (along(less(p, from), all) / length).clamp(0.0, 1.0) } else { 0.0 };
        let at = (from.0 + all.0 * t, from.1 + all.1 * t);
        if far(p, at) < best.0 {
            best = (far(p, at), at);
        }
    }
    best.1
}

/// The form of an ellipse: half of both axes, and how far the first one is turned, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    middle: Point,
    halves: [f32; 2],
    turn: f32,
}

impl Ellipse {
    fn at(&self, angle: f32) -> Point {
        let (s, c) = self.turn.sin_cos();
        let (x, y) = (self.halves[0] * angle.cos(), self.halves[1] * angle.sin());
        (self.middle.0 + x * c - y * s, self.middle.1 + x * s + y * c)
    }
    /// The place in the direction of `p`, as seen on the circle that was squeezed: it goes steadily along with the pen, and it is
    /// the nearest one on all that is almost round.
    fn towards(&self, p: Point) -> Point {
        let ((s, c), (x, y)) = (self.turn.sin_cos(), less(p, self.middle));
        let (x, y) = (x * c + y * s, -x * s + y * c);
        self.at((y / self.halves[1].max(1e-3)).atan2(x / self.halves[0].max(1e-3)))
    }
}

impl Ruler {
    /// A new one, laid out on a canvas. `points` is for a perspective: how many points its lines run to.
    pub fn new(kind: Kind, [w, h]: [u32; 2], points: usize) -> Ruler {
        let parts: &[Point] = match (kind, points) {
            (Kind::Line, _) => &[(0.25, 0.5), (0.75, 0.5)],
            (Kind::Curve, _) => &[(0.2, 0.6), (0.5, 0.35), (0.8, 0.6)],
            (Kind::Ellipse, _) => &[(0.5, 0.5), (0.75, 0.5), (0.5, 0.35)],
            (Kind::Perspective, 0 | 1) => &[(0.5, 0.4)],
            (Kind::Perspective, 2) => &[(0.1, 0.4), (0.9, 0.4)],
            (Kind::Perspective, _) => &[(0.1, 0.4), (0.9, 0.4), (0.5, 0.95)],
        };
        Ruler { kind, points: parts.iter().map(|(x, y)| (w as f32 * x, h as f32 * y)).collect() }
    }

    /// A point, or the last one when there are fewer.
    fn point(&self, n: usize) -> Point {
        self.points.get(n).or(self.points.last()).copied().unwrap_or_default()
    }

    fn ellipse(&self) -> Ellipse {
        let (middle, axis) = (self.point(0), less(self.point(1), self.point(0)));
        let other = less(self.point(2), middle);
        let half = way(axis).map_or(other.0.hypot(other.1), |way| (other.0 * -way.1 + other.1 * way.0).abs());
        Ellipse { middle, halves: [axis.0.hypot(axis.1), half], turn: axis.1.atan2(axis.0) }
    }

    /// What to draw of it, as a line in pieces. Nothing for a perspective.
    pub fn outline(&self) -> Vec<Point> {
        let parts = (0..=PIECES).map(|n| n as f32 / PIECES as f32);
        match self.kind {
            Kind::Line => vec![self.point(0), self.point(1)],
            Kind::Curve => {
                let (a, m, b) = (self.point(0), self.point(1), self.point(2));
                // It bends towards this place, so that it runs through the handle.
                let k = (2.0 * m.0 - (a.0 + b.0) * 0.5, 2.0 * m.1 - (a.1 + b.1) * 0.5);
                let at = |t: f32, [a, k, b]: [f32; 3]| (1.0 - t) * (1.0 - t) * a + 2.0 * (1.0 - t) * t * k + t * t * b;
                parts.map(|t| (at(t, [a.0, k.0, b.0]), at(t, [a.1, k.1, b.1]))).collect()
            }
            Kind::Ellipse => {
                let ellipse = self.ellipse();
                parts.map(|t| ellipse.at(TAU * t)).collect()
            }
            Kind::Perspective => vec![],
        }
    }

    /// The track that a stroke near it follows. None for a perspective.
    fn track(&self) -> Option<Track> {
        match self.kind {
            Kind::Line => Some(Track::Line { at: self.point(0), way: less(self.point(1), self.point(0)) }),
            Kind::Curve => Some(Track::Path(self.outline())),
            Kind::Ellipse => Some(Track::Ellipse(self.ellipse())),
            Kind::Perspective => None,
        }
    }

    /// The directions that a perspective has besides its points: level and upright with one point, upright with two.
    fn ways(&self) -> &'static [Point] {
        match (self.kind, self.points.len()) {
            (Kind::Perspective, 1) => &[(1.0, 0.0), (0.0, 1.0)],
            (Kind::Perspective, 2) => &[(0.0, 1.0)],
            _ => &[],
        }
    }

    /// The horizon of a perspective: a place on it, and its direction.
    pub fn horizon(&self) -> Option<(Point, Point)> {
        match (self.kind, self.points.len()) {
            (Kind::Perspective, 1) => Some((self.point(0), (1.0, 0.0))),
            (Kind::Perspective, 2..) => Some((self.point(0), less(self.point(1), self.point(0)))),
            _ => None,
        }
    }
}

/// What a stroke follows.
#[derive(Clone, Debug, PartialEq)]
pub enum Track {
    Line {
        at: Point,
        way: Point,
    },
    Path(Vec<Point>),
    Ellipse(Ellipse),
    /// In a perspective: it waits where it began until the hand shows which way it goes.
    Waits {
        start: Point,
        points: Vec<Point>,
        ways: Vec<Point>,
    },
}

impl Track {
    /// For a stroke that begins at `p`: the nearest line, curve or ellipse that is not farther than `reach`, or else the
    /// perspectives. Also gives where the stroke begins then.
    pub fn begin<'a>(rulers: impl Iterator<Item = &'a Ruler> + Clone, p: Point, reach: f32) -> Option<(Track, Point)> {
        let tracks = rulers.clone().filter_map(Ruler::track).map(|mut track| {
            let at = track.follow(p, 0.0);
            (far(p, at), track, at)
        });
        if let Some((_, track, at)) = tracks.filter(|(far, ..)| *far <= reach).min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some((track, at));
        }
        let all = rulers.filter(|ruler| ruler.kind == Kind::Perspective);
        let (mut points, mut ways) = (vec![], vec![]);
        for ruler in all {
            points.extend(&ruler.points);
            for way in ruler.ways() {
                if !ways.contains(way) {
                    ways.push(*way);
                }
            }
        }
        (!points.is_empty()).then_some((Track::Waits { start: p, points, ways }, p))
    }

    /// Where the stroke goes when the pen is at `p`. In a perspective it picks its way once the pen is `least` away from where it
    /// began.
    pub fn follow(&mut self, p: Point, least: f32) -> Point {
        match self {
            Track::Line { at, way } => on_line(p, *at, *way),
            Track::Path(path) => on_path(p, path),
            Track::Ellipse(ellipse) => ellipse.towards(p),
            Track::Waits { start, points, ways } => {
                let start = *start;
                let Some(hand) = way(less(p, start)).filter(|_| far(p, start) >= least) else { return start };
                let all = points.iter().filter_map(|point| way(less(*point, start))).chain(ways.iter().copied());
                let nearest = all.max_by(|a, b| along(*a, hand).abs().total_cmp(&along(*b, hand).abs()));
                let Some(way) = nearest else { return start };
                *self = Track::Line { at: start, way };
                on_line(p, start, way)
            }
        }
    }
}

impl Layers {
    /// The layers of rulers that show, from the lowest up.
    fn with_rulers(&self) -> impl DoubleEndedIterator<Item = (&Layer, &Rulers)> + Clone {
        let all = self.list().iter().filter(|layer| layer.shown && !self.is_in_hidden(layer.id));
        all.filter_map(|layer| layer.rulers().map(|rulers| (layer, rulers)))
    }

    /// The rulers that strokes follow: those of every layer that shows.
    pub fn rulers(&self) -> impl Iterator<Item = &Ruler> + Clone {
        self.with_rulers().flat_map(|(_, rulers)| &rulers.list)
    }

    /// The layer of rulers that a change goes to, and whose symmetry counts: the current one when it has rulers that show, or else
    /// the topmost that shows.
    pub fn rulers_in_use(&self, current: Option<Id>) -> Option<(Id, &Rulers)> {
        let own = self.with_rulers().find(|(layer, _)| Some(layer.id) == current);
        own.or_else(|| self.with_rulers().next_back()).map(|(layer, rulers)| (layer.id, rulers))
    }

    /// The copies that a stroke is drawn as. The first is the stroke itself.
    pub fn copies(&self, current: Option<Id>) -> Vec<Turn> {
        self.rulers_in_use(current).map_or_else(|| vec![Turn::NONE], |(_, rulers)| rulers.symmetry.copies(self.size()))
    }

    /// Changes the rulers in use. When none show, the topmost hidden ones show again, and when there are none at all they get a
    /// layer on top: so what was changed can be seen. Gives the layer.
    pub fn change_rulers(&mut self, current: Option<Id>, change: impl FnOnce(&mut Rulers)) -> Id {
        let hidden =
            || self.list().iter().rev().find(|layer| layer.rulers().is_some() && !self.is_in_hidden(layer.id)).map(|layer| layer.id);
        let there = self.rulers_in_use(current).map(|(id, _)| id).or_else(hidden);
        let id = there.unwrap_or_else(|| {
            let layer = Layer::new(self.free_name("Rulers"), LayerKind::Rulers(Rulers::default()));
            let id = layer.id;
            self.list_mut().push(layer);
            id
        });
        if let Some(layer) = self.get_mut(id) {
            layer.shown = true;
            if let LayerKind::Rulers(rulers) = &mut layer.kind {
                change(rulers);
            }
        }
        id
    }
}
