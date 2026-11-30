use super::emesh::{self, EMesh, Face, v3};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Handle {
    #[default]
    Auto,
    Vector,
    Aligned,
    Free,
}
impl Handle {
    pub const ALL: [(Handle, &'static str); 4] =
        [(Handle::Auto, "Automatic"), (Handle::Vector, "Straight"), (Handle::Aligned, "Aligned"), (Handle::Free, "Free")];
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Knot {
    pub co: [f32; 3],
    #[serde(default)]
    pub left: [f32; 3],
    #[serde(default)]
    pub right: [f32; 3],
    #[serde(default)]
    pub kind: Handle,
    #[serde(default = "one")]
    pub radius: f32,
    #[serde(default)]
    pub tilt: f32,
}
impl Knot {
    pub fn at(co: Vec3) -> Knot {
        Knot { co: co.to_array(), left: co.to_array(), right: co.to_array(), kind: Handle::Auto, radius: 1.0, tilt: 0.0 }
    }
    pub fn point(&self, part: Part) -> Vec3 {
        v3(match part {
            Part::Knot => self.co,
            Part::Left => self.left,
            Part::Right => self.right,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Knot,
    Left,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spline {
    pub knots: Vec<Knot>,
    #[serde(default)]
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    pub splines: Vec<Spline>,
    pub resolution: u32,
    pub depth: f32,
    pub sides: u32,
    #[serde(default)]
    pub extrude: f32,
    #[serde(default)]
    pub caps: bool,
    #[serde(default = "one")]
    pub start_scale: f32,
    #[serde(default = "one")]
    pub end_scale: f32,
}
impl Default for Curve {
    fn default() -> Self {
        Curve { splines: vec![], resolution: 12, depth: 0.0, sides: 8, extrude: 0.0, caps: true, start_scale: 1.0, end_scale: 1.0 }
    }
}

pub const PRESETS: [(&str, &str); 4] =
    [("bezier", "Bezier curve"), ("circle", "Bezier circle"), ("path", "Straight path"), ("spiral", "Spiral")];

pub fn preset(key: &str) -> Curve {
    let mut c = Curve::default();
    let spline = match key {
        "circle" => {
            let k = 0.552_284_8;
            let knots = [(1.0f32, 0.0f32), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0)]
                .iter()
                .map(|&(x, z)| {
                    let co = Vec3::new(x, 0.0, z);
                    let along = Vec3::new(z, 0.0, -x);
                    Knot {
                        co: co.to_array(),
                        left: (co - along * k).to_array(),
                        right: (co + along * k).to_array(),
                        kind: Handle::Aligned,
                        radius: 1.0,
                        tilt: 0.0,
                    }
                })
                .collect();
            Spline { knots, closed: true }
        }
        "path" => {
            let mut s = Spline { knots: (0..5).map(|i| Knot::at(Vec3::new(i as f32 - 2.0, 0.0, 0.0))).collect(), closed: false };
            for k in &mut s.knots {
                k.kind = Handle::Vector;
            }
            s
        }
        "spiral" => Spline {
            knots: (0..=24)
                .map(|i| {
                    let a = i as f32 / 8.0 * std::f32::consts::TAU;
                    Knot::at(Vec3::new(a.cos(), i as f32 / 12.0, a.sin()))
                })
                .collect(),
            closed: false,
        },
        _ => Spline {
            knots: vec![
                Knot {
                    co: [-1.0, 0.0, 0.0],
                    left: [-1.5, 0.0, 0.5],
                    right: [-0.5, 0.0, -0.5],
                    kind: Handle::Aligned,
                    radius: 1.0,
                    tilt: 0.0,
                },
                Knot { co: [1.0, 0.0, 0.0], left: [0.5, 0.0, -0.5], right: [1.5, 0.0, 0.5], kind: Handle::Aligned, radius: 1.0, tilt: 0.0 },
            ],
            closed: false,
        },
    };
    c.splines.push(spline);
    settle(&mut c);
    c
}

pub fn settle(c: &mut Curve) {
    for s in &mut c.splines {
        let n = s.knots.len();
        if n == 0 {
            continue;
        }
        let at: Vec<Vec3> = s.knots.iter().map(|k| v3(k.co)).collect();
        for i in 0..n {
            let here = at[i];
            let before = if i > 0 {
                Some(at[i - 1])
            } else if s.closed {
                Some(at[n - 1])
            } else {
                None
            };
            let after = if i + 1 < n {
                Some(at[i + 1])
            } else if s.closed {
                Some(at[0])
            } else {
                None
            };
            let b = before.unwrap_or_else(|| after.map_or(here, |a| here * 2.0 - a));
            let a = after.unwrap_or_else(|| before.map_or(here, |b| here * 2.0 - b));
            let k = &mut s.knots[i];
            match k.kind {
                Handle::Auto => {
                    let along = ((a - here).normalize_or_zero() + (here - b).normalize_or_zero()).normalize_or_zero();
                    k.left = (here - along * here.distance(b) / 3.0).to_array();
                    k.right = (here + along * here.distance(a) / 3.0).to_array();
                }
                Handle::Vector => {
                    k.left = here.lerp(b, 1.0 / 3.0).to_array();
                    k.right = here.lerp(a, 1.0 / 3.0).to_array();
                }
                Handle::Aligned | Handle::Free => {}
            }
        }
    }
}

pub fn move_part(c: &mut Curve, spline: usize, knot: usize, part: Part, to: Vec3) {
    let Some(k) = c.splines.get_mut(spline).and_then(|s| s.knots.get_mut(knot)) else { return };
    match part {
        Part::Knot => {
            let by = to - v3(k.co);
            k.co = to.to_array();
            k.left = (v3(k.left) + by).to_array();
            k.right = (v3(k.right) + by).to_array();
        }
        Part::Left | Part::Right => {
            if matches!(k.kind, Handle::Auto | Handle::Vector) {
                k.kind = Handle::Aligned;
            }
            let here = v3(k.co);
            let (moved, other) = if part == Part::Left { (&mut k.left, &mut k.right) } else { (&mut k.right, &mut k.left) };
            *moved = to.to_array();
            if k.kind == Handle::Aligned {
                let length = v3(*other).distance(here);
                if let Some(dir) = (here - to).try_normalize() {
                    *other = (here + dir * length).to_array();
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub at: Vec3,
    pub radius: f32,
    pub tilt: f32,
}

fn bezier(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 {
    let u = 1.0 - t;
    a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t)
}

pub fn segments(s: &Spline) -> usize {
    let n = s.knots.len();
    if n < 2 {
        0
    } else if s.closed {
        n
    } else {
        n - 1
    }
}

pub fn sample(s: &Spline, resolution: u32) -> Vec<Sample> {
    let n = s.knots.len();
    if n == 0 {
        return vec![];
    }
    let res = resolution.clamp(1, 128);
    let mut out = vec![];
    for i in 0..segments(s) {
        let (a, b) = (&s.knots[i], &s.knots[(i + 1) % n]);
        let straight = a.kind == Handle::Vector && b.kind == Handle::Vector;
        let steps = if straight { 1 } else { res };
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            out.push(Sample {
                at: bezier(v3(a.co), v3(a.right), v3(b.left), v3(b.co), t),
                radius: a.radius + (b.radius - a.radius) * t,
                tilt: a.tilt + (b.tilt - a.tilt) * t,
            });
        }
    }
    if !s.closed || segments(s) == 0 {
        let last = &s.knots[n - 1];
        out.push(Sample { at: v3(last.co), radius: last.radius, tilt: last.tilt });
    }
    out
}

fn frames(points: &[Sample], closed: bool) -> Vec<(Vec3, Vec3, Vec3)> {
    let n = points.len();
    let tangent: Vec<Vec3> = (0..n)
        .map(|i| {
            let before = if i > 0 {
                points[i - 1].at
            } else if closed {
                points[n - 1].at
            } else {
                points[i].at
            };
            let after = if i + 1 < n {
                points[i + 1].at
            } else if closed {
                points[0].at
            } else {
                points[i].at
            };
            (after - before).try_normalize().unwrap_or(Vec3::X)
        })
        .collect();
    let first = tangent.first().copied().unwrap_or(Vec3::X);
    let mut side = first.cross(Vec3::Y).try_normalize().unwrap_or_else(|| first.cross(Vec3::Z).normalize_or_zero());
    let mut out = vec![];
    let mut previous = first;
    for t in tangent {
        side = Quat::from_rotation_arc(previous, t) * side;
        side = (side - t * side.dot(t)).try_normalize().unwrap_or(side);
        out.push((t, side, t.cross(side)));
        previous = t;
    }
    out
}

pub fn build(c: &Curve, material: Option<u32>) -> EMesh {
    let mut m = EMesh::default();
    for s in &c.splines {
        let points = sample(s, c.resolution);
        if points.len() < 2 {
            if let Some(p) = points.first() {
                m.add_vert(p.at.to_array());
            }
            continue;
        }
        let closed = s.closed;
        let spans = if closed { points.len() } else { points.len() - 1 };
        if c.depth <= 0.0 && c.extrude <= 0.0 {
            let base = m.verts.len() as u32;
            for p in &points {
                m.verts.push(p.at.to_array());
            }
            for i in 0..spans {
                m.add_wire(base + i as u32, base + ((i + 1) % points.len()) as u32);
            }
            continue;
        }
        let frame = frames(&points, closed);
        let mut length = vec![0.0f32];
        for i in 1..=spans {
            let step = points[i % points.len()].at.distance(points[i - 1].at);
            length.push(length[i - 1] + step);
        }
        let total = length[spans].max(1e-6);
        let scale = |i: usize| points[i].radius * (c.start_scale + (c.end_scale - c.start_scale) * (length[i] / total));
        let profile: Vec<(f32, f32)> = if c.depth > 0.0 {
            let sides = c.sides.clamp(3, 64);
            (0..sides)
                .map(|k| {
                    let a = std::f32::consts::TAU * k as f32 / sides as f32;
                    (a.cos() * c.depth, a.sin() * c.depth)
                })
                .collect()
        } else {
            vec![(0.0, -c.extrude), (0.0, c.extrude)]
        };
        let around = profile.len();
        let tube = c.depth > 0.0;
        let base = m.verts.len() as u32;
        for (i, p) in points.iter().enumerate() {
            let (_, side, up) = frame[i];
            let (s_, c_) = p.tilt.to_radians().sin_cos();
            let (side, up) = (side * c_ + up * s_, up * c_ - side * s_);
            for &(x, y) in &profile {
                let y_extra = if tube { y + y.signum() * c.extrude * if y.abs() > 1e-6 { 1.0 } else { 0.0 } } else { y };
                m.verts.push((p.at + (side * x + up * y_extra) * scale(i)).to_array());
            }
        }
        let id = |i: usize, k: usize| base + (i * around + k) as u32;
        let rings = if tube { around } else { around - 1 };
        let round = profile.len() as f32;
        for i in 0..spans {
            let j = (i + 1) % points.len();
            for k in 0..rings {
                let next = (k + 1) % around;
                let mut f = Face::new(vec![id(i, k), id(i, next), id(j, next), id(j, k)], material);
                let (u0, u1) = (length[i] / total, length[i + 1] / total);
                let (w0, w1) = (k as f32 / if tube { round } else { round - 1.0 }, (k + 1) as f32 / if tube { round } else { round - 1.0 });
                f.uv = vec![[u0, w0], [u0, w1], [u1, w1], [u1, w0]];
                f.tx.auto = false;
                m.faces.push(f);
            }
        }
        if tube && c.caps && !closed {
            let last = points.len() - 1;
            if scale(0) > 1e-4 {
                let mut f = Face::new((0..around).rev().map(|k| id(0, k)).collect(), material);
                f.tx.auto = true;
                m.faces.push(f);
            }
            if scale(last) > 1e-4 {
                let mut f = Face::new((0..around).map(|k| id(last, k)).collect(), material);
                f.tx.auto = true;
                m.faces.push(f);
            }
        }
    }
    emesh::tidy_wires(&mut m);
    m
}

pub fn extrude_end(c: &mut Curve, spline: usize, knot: usize, to: Vec3) -> (usize, usize) {
    let Some(s) = c.splines.get_mut(spline) else {
        c.splines.push(Spline { knots: vec![Knot::at(to)], closed: false });
        return (c.splines.len() - 1, 0);
    };
    let mut new = Knot::at(to);
    if let Some(k) = s.knots.get(knot) {
        new.kind = k.kind;
        new.radius = k.radius;
        if matches!(new.kind, Handle::Aligned | Handle::Free) {
            new.kind = Handle::Auto;
        }
    }
    let at = if knot == 0 && s.knots.len() > 1 {
        s.knots.insert(0, new);
        0
    } else if knot + 1 >= s.knots.len() {
        s.knots.push(new);
        s.knots.len() - 1
    } else {
        let from = s.knots[knot];
        c.splines.push(Spline { knots: vec![from, new], closed: false });
        settle(c);
        return (c.splines.len() - 1, 1);
    };
    settle(c);
    (spline, at)
}

pub fn delete_knots(c: &mut Curve, chosen: &[(usize, usize)]) {
    let mut list = chosen.to_vec();
    list.sort_unstable();
    list.dedup();
    for &(s, k) in list.iter().rev() {
        if let Some(sp) = c.splines.get_mut(s) {
            if k < sp.knots.len() {
                sp.knots.remove(k);
                if sp.knots.len() < 3 {
                    sp.closed = false;
                }
            }
        }
    }
    c.splines.retain(|s| !s.knots.is_empty());
    settle(c);
}

pub fn subdivide(c: &mut Curve, spline: usize, segment: usize) -> Option<usize> {
    let s = c.splines.get_mut(spline)?;
    if segment >= segments(s) {
        return None;
    }
    let n = s.knots.len();
    let (a, b) = (s.knots[segment], s.knots[(segment + 1) % n]);
    let (p0, p1, p2, p3) = (v3(a.co), v3(a.right), v3(b.left), v3(b.co));
    let (q0, q1, q2) = (p0.lerp(p1, 0.5), p1.lerp(p2, 0.5), p2.lerp(p3, 0.5));
    let (r0, r1) = (q0.lerp(q1, 0.5), q1.lerp(q2, 0.5));
    let middle = r0.lerp(r1, 0.5);
    let free = |k: &mut Knot| {
        if matches!(k.kind, Handle::Auto) {
            k.kind = Handle::Aligned;
        }
    };
    if a.kind != Handle::Vector || b.kind != Handle::Vector {
        free(&mut s.knots[segment]);
        s.knots[segment].right = q0.to_array();
        let next = (segment + 1) % n;
        free(&mut s.knots[next]);
        s.knots[next].left = q2.to_array();
    }
    let kind = if a.kind == Handle::Vector && b.kind == Handle::Vector { Handle::Vector } else { Handle::Aligned };
    s.knots.insert(
        segment + 1,
        Knot {
            co: middle.to_array(),
            left: r0.to_array(),
            right: r1.to_array(),
            kind,
            radius: (a.radius + b.radius) * 0.5,
            tilt: (a.tilt + b.tilt) * 0.5,
        },
    );
    settle(c);
    Some(segment + 1)
}

pub fn from_wires(m: &EMesh) -> Option<Curve> {
    let edges = m.wire_edges().collect();
    let chains = super::meshtools::chains(&edges);
    if chains.is_empty() {
        return None;
    }
    let mut c = Curve::default();
    for (ring, closed) in chains {
        let mut knots: Vec<Knot> = ring.iter().map(|&v| Knot::at(v3(m.verts[v as usize]))).collect();
        for k in &mut knots {
            k.kind = Handle::Vector;
        }
        c.splines.push(Spline { knots, closed });
    }
    settle(&mut c);
    Some(c)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/curves/tests.rs"]
mod tests;
