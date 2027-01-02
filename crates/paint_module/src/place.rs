//! The box round a layer that is moved, scaled and turned: its handles, and what dragging each does to where the layer lies.
//! Without a screen: points are places in the canvas.
use kiln_layers::received::Lies;

type Point = [f32; 2];

/// The handles: which side each one pulls, as across and down in -1, 0 or 1.
pub const HANDLES: [[i32; 2]; 8] = [[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]];
/// Those at the corners, in the order of `Lies::corners`. Outside each is one to turn with.
pub const CORNERS: [[i32; 2]; 4] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
/// How close to a handle a press has to be, how far outside a corner its turning handle is, and how far outside the box a press
/// still turns it. All in points on screen.
pub const GRAB: f32 = 14.0;
pub const TURN_OUT: f32 = 20.0;
const TURN_REACH: f32 = 48.0;
/// The least size, as a part of that of the picture.
const LEAST: f32 = 0.02;
/// With Shift, it turns in steps of so many degrees.
const TURN_STEP: f32 = 15.0;

/// What a press on the box takes hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Move,
    Turn,
    /// Pulls these sides.
    Scale([i32; 2]),
}

/// The keys that change what a drag does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    /// From the middle, so that the other side goes along.
    pub alt: bool,
    /// Scales both ways alike, turns in steps, and moves only across or only down.
    pub shift: bool,
}

/// How a box stands: its middle, which ways it goes across and down, and how large it is that way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub middle: Point,
    pub size: Point,
    /// Its turn in degrees, from -180 to 180.
    pub turn: f32,
    across: Point,
    down: Point,
}

fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn along(a: Point, way: Point) -> f32 {
    a[0] * way[0] + a[1] * way[1]
}

fn far(a: Point) -> f32 {
    a[0].hypot(a[1])
}

/// Degrees from -180 to 180.
fn in_round(turn: f32) -> f32 {
    (turn + 180.0).rem_euclid(360.0) - 180.0
}

/// How a box stands. `down` of a mirrored one goes the other way round, so that its first corner is always its upper left one.
pub fn stands(lies: &Lies) -> Stands {
    let [a, b, c, d] = lies.corners;
    let way = less(b, a);
    let long = far(way);
    let across = if long > 0.0 { [way[0] / long, way[1] / long] } else { [1.0, 0.0] };
    let square = [-across[1], across[0]];
    let down = if along(less(d, a), square) < 0.0 { [-square[0], -square[1]] } else { square };
    // A box that was pulled out of square is as large as all of it.
    let reach = |way: Point| {
        let all = [a, b, c, d].map(|corner| along(corner, way));
        let (least, most) = all.iter().fold((f32::MAX, f32::MIN), |(least, most), at| (least.min(*at), most.max(*at)));
        (least, most)
    };
    let ((left, right), (top, bottom)) = (reach(across), reach(down));
    let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    // A mirrored box is one turned by half a round and mirrored the other way: the smaller turn is what people call it.
    let turn = across[1].atan2(across[0]).to_degrees();
    let is_mirrored = down != square;
    Stands {
        middle: [across[0] * x + down[0] * y, across[1] * x + down[1] * y],
        size: [right - left, bottom - top],
        turn: if is_mirrored && turn.abs() > 90.0 { in_round(turn + 180.0) } else { turn },
        across,
        down,
    }
}

/// The same box with each way across and down made so many times as large, while `anchor` stays.
fn scaled(lies: &Lies, by: Point, anchor: Point) -> Lies {
    let Stands { across, down, .. } = stands(lies);
    lies.moved(|corner| {
        let from = less(corner, anchor);
        let (x, y) = (along(from, across) * by[0], along(from, down) * by[1]);
        [anchor[0] + across[0] * x + down[0] * y, anchor[1] + across[1] * x + down[1] * y]
    })
}

/// Turned by so many degrees round its middle.
pub fn turned(lies: &Lies, by: f32) -> Lies {
    let (middle, (sin, cos)) = (stands(lies).middle, by.to_radians().sin_cos());
    lies.moved(|corner| {
        let [x, y] = less(corner, middle);
        [middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos]
    })
}

/// Mirrored where it is: left to right, or top to bottom.
pub fn mirrored(lies: &Lies, left_right: bool) -> Lies {
    scaled(lies, if left_right { [-1.0, 1.0] } else { [1.0, -1.0] }, stands(lies).middle)
}

pub fn moved(lies: &Lies, by: Point) -> Lies {
    lies.moved(|[x, y]| [x + by[0], y + by[1]])
}

/// As large as this, in pixels of the canvas, round its middle.
pub fn sized(lies: &Lies, size: Point) -> Lies {
    let now = stands(lies);
    let by = [0, 1].map(|n| least(size[n], lies.size[n]) / now.size[n].max(f32::EPSILON));
    scaled(lies, by, now.middle)
}

/// A size that is not too small to see, for a picture with so many pixels that way. Below nothing it is mirrored.
fn least(size: f32, pixels: u32) -> f32 {
    let least = pixels as f32 * LEAST;
    if size.abs() < least { least.copysign(size) } else { size }
}

/// Where a handle is, on the edge of a box that was pulled out of square too.
pub fn handle(lies: &Lies, [across, down]: [i32; 2]) -> Point {
    let [a, b, c, d] = lies.corners;
    let (u, v) = ((across + 1) as f32 / 2.0, (down + 1) as f32 / 2.0);
    let mix = |from: Point, to: Point, part: f32| [0, 1].map(|n| from[n] + (to[n] - from[n]) * part);
    mix(mix(a, b, u), mix(d, c, u), v)
}

/// Where the handle to turn with is, `out` outside a corner.
pub fn turn_handle(lies: &Lies, corner: [i32; 2], out: f32) -> Point {
    let at = handle(lies, corner);
    let way = less(at, stands(lies).middle);
    let long = far(way).max(f32::EPSILON);
    [at[0] + way[0] / long * out, at[1] + way[1] / long * out]
}

/// Whether a point is in the box.
pub fn is_inside(lies: &Lies, at: Point) -> bool {
    let corners = &lies.corners;
    let side = |n: usize| {
        let (way, to) = (less(corners[(n + 1) % 4], corners[n]), less(at, corners[n]));
        way[0] * to[1] - way[1] * to[0]
    };
    let sides = [0, 1, 2, 3].map(side);
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

/// How far a point is from the edge of the box.
fn from_edge(lies: &Lies, at: Point) -> f32 {
    let from_side = |n: usize| {
        let (from, way) = (lies.corners[n], less(lies.corners[(n + 1) % 4], lies.corners[n]));
        let long = along(way, way);
        let part = if long > 0.0 { (along(less(at, from), way) / long).clamp(0.0, 1.0) } else { 0.0 };
        far(less(at, [from[0] + way[0] * part, from[1] + way[1] * part]))
    };
    [0, 1, 2, 3].map(from_side).into_iter().fold(f32::MAX, f32::min)
}

/// What a press here takes hold of. `zoom` is how many points on screen a pixel of the canvas is wide.
pub fn grip_at(lies: &Lies, at: Point, zoom: f32) -> Option<Grip> {
    if lies.is_waiting() {
        return None;
    }
    let is_near = |to: Point| far(less(at, to)) * zoom <= GRAB;
    // Between handles that are this close nothing would be left to move it by. Then they are taken from outside.
    if is_inside(lies, at) && stands(lies).size.iter().any(|side| side * zoom < 3.0 * GRAB) {
        return Some(Grip::Move);
    }
    if let Some(way) = HANDLES.into_iter().find(|way| is_near(handle(lies, *way))) {
        return Some(Grip::Scale(way));
    }
    if CORNERS.into_iter().any(|corner| is_near(turn_handle(lies, corner, TURN_OUT / zoom))) {
        return Some(Grip::Turn);
    }
    if is_inside(lies, at) {
        return Some(Grip::Move);
    }
    (from_edge(lies, at) * zoom <= TURN_REACH).then_some(Grip::Turn)
}

/// Where it lies when it was dragged by `grip` from one point to another.
pub fn dragged(was: &Lies, grip: Grip, from: Point, to: Point, keys: Keys) -> Lies {
    let by = less(to, from);
    let now = stands(was);
    match grip {
        Grip::Move => {
            // By whole pixels: between them a picture that was sharp would blur.
            let mut by = by.map(f32::round);
            if keys.shift {
                by[usize::from(by[0].abs() >= by[1].abs())] = 0.0;
            }
            moved(was, by)
        }
        Grip::Turn => {
            let angle = |at: Point| {
                let [x, y] = less(at, now.middle);
                y.atan2(x).to_degrees()
            };
            let mut turn = angle(to) - angle(from);
            if keys.shift {
                turn = ((now.turn + turn) / TURN_STEP).round() * TURN_STEP - now.turn;
            }
            turned(was, in_round(turn))
        }
        Grip::Scale(way) => {
            // By how far the pointer went, as a handle is seldom pressed right in its middle.
            let pull = [along(by, now.across), along(by, now.down)];
            let twice = if keys.alt { 2.0 } else { 1.0 };
            let full = now.size.map(|size| size.max(f32::EPSILON));
            let mut part = [0, 1].map(|n| (full[n] + pull[n] * way[n] as f32 * twice) / full[n]);
            if keys.shift && way[0] != 0 && way[1] != 0 {
                let most = part[0].abs().max(part[1].abs());
                part = part.map(|part| most.copysign(part));
            }
            let part = [0, 1].map(|n| if way[n] == 0 { 1.0 } else { least(part[n] * full[n], was.size[n]) / full[n] });
            // The other side stays.
            let side = way.map(|way| if keys.alt { 0.0 } else { -way as f32 / 2.0 });
            let (x, y) = (side[0] * now.size[0], side[1] * now.size[1]);
            let anchor = [0, 1].map(|n| now.middle[n] + now.across[n] * x + now.down[n] * y);
            scaled(was, part, anchor)
        }
    }
}
