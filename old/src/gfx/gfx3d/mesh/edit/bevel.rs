//! Bevel: cuts off edges or points, flat or round.
//!
//! Around each point of a bevelled edge, every face gets its corner moved in. The new corners of one point make its
//! ring. Where a bevelled edge arrives, two neighbours in the ring are its two sides, and a profile (a curve of as many
//! pieces as the bevel has) joins them. Two profiles make the strip along the edge, and what is left open within the
//! ring is capped.
use crate::gfx::gfx3d::mesh::{
    Mesh,
    draft::{Corner, Draft, Made, Origin},
    edge,
    layers::{Role, SEAM, UV},
    topology::Fan,
    within::shares,
};
use glam::{Vec2, Vec3};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    f32::consts::TAU,
};

/// More pieces are never seen in a game.
pub const MOST_SEGMENTS: u32 = 64;
/// Two edges this near to one line (the sine of their angle) have no crossing to go by.
const STRAIGHT: f32 = 0.02;
/// How near clamped corners may come to each other, as a part of the edge.
const CLOSEST: f32 = 0.999;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bevel {
    /// How far the new edges are from the old one.
    pub width: f32,
    pub segments: u32,
    /// 0.5 is round, 0 is flat and 1 keeps the old edge.
    pub shape: f32,
    /// Stops the width where new corners would run into each other.
    pub clamp: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Edges,
    Points,
}

/// A corner that a face gets instead of its old one.
#[derive(Clone)]
struct Place {
    point: u32,
    at: Vec3,
    from: Origin,
}
/// A point with its surroundings, and what comes in its place.
struct Around {
    point: u32,
    fan: Fan,
    /// Of each edge of the fan how wide it is bevelled; 0 for not at all.
    wide: Vec<f32>,
    /// For each corner of the fan, from its first edge to its second.
    corners: Vec<Vec<Place>>,
}
/// The points between two neighbours of a ring.
struct Profile {
    first: u32,
    between: Vec<u32>,
    /// What the curve is pulled towards, and how strongly.
    pull: (Vec3, f32),
}

struct Work<'a> {
    mesh: &'a Mesh,
    draft: Draft<'a>,
    segments: u32,
    shape: f32,
    /// By the two points it runs between, the lower one first.
    profiles: HashMap<(u32, u32), Profile>,
}

impl Mesh {
    /// Bevels edges or points. `share` says how much of the width each edge gets. None when nothing can be bevelled:
    /// edges need a face on both sides. The new faces are chosen afterwards.
    pub fn bevel(&self, what: What, chosen: &BTreeSet<u32>, how: Bevel, share: impl Fn(u32) -> f32) -> Option<Made> {
        let mut around = self.around(what, chosen, &share);
        if around.is_empty() || how.width <= 0.0 {
            return None;
        }
        let ends: BTreeMap<u32, usize> = around.iter().enumerate().map(|(i, a)| (a.point, i)).collect();
        // Everything moves in proportion to the width, so one factor makes it all fit.
        let mut width = how.width;
        if how.clamp {
            let mut along: HashMap<u32, f32> = HashMap::new();
            for a in &around {
                for (i, far) in self.reach(a) {
                    *along.entry(a.fan.edges[i]).or_default() += far;
                }
            }
            for (e, far) in along {
                let (a, b) = self.edges()[e as usize];
                width = width.min(self.point(a).distance(self.point(b)) * CLOSEST / far);
            }
        }
        let mut work = Work {
            mesh: self,
            draft: Draft::new(self),
            segments: how.segments.clamp(1, MOST_SEGMENTS),
            shape: how.shape.clamp(0.0, 1.0),
            profiles: HashMap::new(),
        };
        for a in &mut around {
            work.place_corners(a, width, what);
            work.make_profiles(a, what);
        }
        let mut made = vec![];
        if what == What::Edges {
            let bevelled: BTreeSet<u32> = around.iter().flat_map(|a| a.bevelled()).map(|(_, e)| e).collect();
            for e in bevelled {
                let (a, b) = self.edges()[e as usize];
                made.extend(work.strip(e, &around[ends[&a]], &around[ends[&b]]));
            }
        }
        for a in around.iter().filter(|a| a.fan.closed || !a.is_point()) {
            for part in a.openings() {
                made.extend(work.cap(a, part));
            }
        }
        work.replace_corners(&around);
        work.keep_edges(&around, &ends);
        Some(work.draft.finish().choose_faces(made))
    }

    /// The points that a bevel works on. Edges that end where the surface is no single fan are left out.
    fn around(&self, what: What, chosen: &BTreeSet<u32>, share: &impl Fn(u32) -> f32) -> Vec<Around> {
        let of_point = |point: u32, wide: &dyn Fn(u32) -> f32| {
            let fan = self.fan(point)?;
            let wide = fan.edges.iter().map(|e| wide(*e)).collect();
            Some(Around { point, fan, wide, corners: vec![] })
        };
        if what == What::Points {
            return chosen.iter().filter_map(|p| of_point(*p, &|_| 0.0)).filter(|a| a.fan.edges.len() > 2).collect();
        }
        let has_fan = |p: u32| self.fan(p).is_some();
        let fits = |e: &u32| {
            let (a, b) = self.edges()[*e as usize];
            self.edge_faces(*e).count() == 2 && share(*e) > 0.0 && has_fan(a) && has_fan(b)
        };
        let edges: HashSet<u32> = chosen.iter().copied().filter(fits).collect();
        let points: BTreeSet<u32> = edges.iter().map(|e| self.edges()[*e as usize]).flat_map(|e| [e.0, e.1]).collect();
        points.into_iter().filter_map(|p| of_point(p, &|e| if edges.contains(&e) { share(e) } else { 0.0 })).collect()
    }

    /// The way along an edge of the fan, away from the point.
    fn way(&self, a: &Around, i: usize) -> Vec3 {
        (self.point(self.other_end(a.fan.edges[i], a.point)) - self.point(a.point)).normalize_or_zero()
    }
    /// Where the corner between two edges goes: this far along the first and along the second, for a width of 1.
    /// `None` for two edges in one line.
    fn meet(&self, a: &Around, corner: usize) -> Option<(f32, f32)> {
        let next = (corner + 1) % a.fan.edges.len();
        let face = self.topology().corner_face[a.fan.corners[corner] as usize];
        // The corners of a face turn left, and its first edge here is the one that comes in.
        let turn = self.face_normal(face).dot(self.way(a, next).cross(self.way(a, corner)));
        (turn.abs() > STRAIGHT).then(|| (a.wide[next] / turn, a.wide[corner] / turn))
    }
    /// How far along each edge of the fan the bevel gets, for a width of 1.
    fn reach(&self, a: &Around) -> Vec<(usize, f32)> {
        let count = a.fan.edges.len();
        let mut far = vec![0.0f32; count];
        for corner in 0..a.fan.corners.len() {
            let next = (corner + 1) % count;
            if a.is_point() {
                far[corner] = 1.0;
                far[next] = 1.0;
            } else if let Some((first, second)) = self.meet(a, corner) {
                // In a hollow corner the crossing is behind the point: an edge that stays is cut short all the same.
                let along = |i: usize, far: f32| if a.wide[i] == 0.0 { far.abs() } else { far };
                far[corner] = far[corner].max(along(corner, first));
                far[next] = far[next].max(along(next, second));
            } else {
                // The edge that goes on in line with the bevelled one is shortened by the width itself.
                for (i, other) in [(corner, next), (next, corner)] {
                    if a.wide[i] == 0.0 {
                        far[i] = far[i].max(a.wide[other]);
                    }
                }
            }
        }
        far.into_iter().enumerate().filter(|(_, f)| *f > 0.0).collect()
    }
}

impl Around {
    fn is_point(&self) -> bool {
        self.wide.iter().all(|w| *w == 0.0)
    }
    /// The bevelled edges that arrive here, with their place in the fan.
    fn bevelled(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.fan.edges.iter().copied().enumerate().filter(|(i, _)| self.wide[*i] > 0.0)
    }
    fn next(&self, i: usize) -> usize {
        (i + 1) % self.fan.edges.len()
    }
    /// The two new corners beside a bevelled edge: in the face after it and in the face before it.
    fn sides(&self, i: usize) -> (&Place, &Place) {
        let before = &self.corners[(i + self.corners.len() - 1) % self.corners.len()];
        (&self.corners[i][0], &before[before.len() - 1])
    }
    /// What is open within the ring: all of it, or where the old point is still there and the ring comes back to it
    /// several times, a part between every two.
    fn openings(&self) -> Vec<Vec<Place>> {
        let mut ring = self.ring();
        let Some(first) = ring.iter().position(|p| p.point == self.point) else { return vec![ring] };
        ring.rotate_left(first);
        let mut parts: Vec<Vec<Place>> = vec![];
        for place in ring {
            if place.point == self.point || parts.is_empty() {
                parts.push(vec![]);
            }
            let last = parts.len() - 1;
            parts[last].push(place);
        }
        parts
    }
    /// The new corners all around.
    fn ring(&self) -> Vec<Place> {
        let mut out: Vec<Place> = vec![];
        for place in self.corners.iter().flatten() {
            if out.last().is_none_or(|l| l.point != place.point) {
                out.push(place.clone());
            }
        }
        while out.len() > 1 && out[0].point == out[out.len() - 1].point {
            out.pop();
        }
        out
    }
}

impl Work<'_> {
    fn face_of(&self, corner: u32) -> u32 {
        self.mesh.topology().corner_face[corner as usize]
    }
    fn new_point(&mut self, near: u32, at: Vec3) -> u32 {
        self.draft.add_point(at, Origin::like(near))
    }

    fn place_corners(&mut self, a: &mut Around, width: f32, what: What) {
        let m = self.mesh;
        let middle = m.point(a.point);
        // An edge that stays, next to one that goes, is cut short: both faces on it get the same point.
        let reach: HashMap<usize, f32> = m.reach(a).into_iter().collect();
        let mut on_edge: HashMap<usize, (u32, Vec3)> = HashMap::new();
        for i in 0..a.fan.edges.len() {
            if a.wide[i] == 0.0
                && let Some(far) = reach.get(&i)
            {
                let at = middle + m.way(a, i) * *far * width;
                let other = m.other_end(a.fan.edges[i], a.point);
                let whole = middle.distance(m.point(other)).max(f32::MIN_POSITIVE);
                let from = Origin::like(a.point).toward(&Origin::like(other), (far * width / whole).min(1.0));
                let from = if let Origin::Same(p) = from { Origin::like(p) } else { from };
                on_edge.insert(i, (self.draft.add_point(at, from), at));
            }
        }
        for (k, &corner) in a.fan.corners.iter().enumerate() {
            let face = self.face_of(corner);
            let next = a.next(k);
            let mut places: Vec<(u32, Vec3)> = vec![];
            if a.wide[k] > 0.0 && a.wide[next] > 0.0 {
                let at = match m.meet(a, k) {
                    Some((first, second)) => middle + (m.way(a, k) * first + m.way(a, next) * second) * width,
                    None => middle + m.way(a, next).cross(-m.face_normal(face)).normalize_or_zero() * a.wide[k].max(a.wide[next]) * width,
                };
                places.push((self.new_point(a.point, at), at));
            } else {
                let (first, second) = (on_edge.get(&k), on_edge.get(&next));
                let old = (a.point, middle);
                places.extend(first.filter(|_| a.wide[k] == 0.0));
                if what == What::Edges && a.wide[k] == 0.0 && a.wide[next] == 0.0 && (first.is_none() || second.is_none()) {
                    places.push(old);
                }
                places.extend(second.filter(|_| a.wide[next] == 0.0));
            }
            let from = |at: Vec3| if at == middle { Origin::Same(corner) } else { m.corner_at(face, at) };
            a.corners.push(places.into_iter().map(|(point, at)| Place { point, at, from: from(at) }).collect());
        }
    }

    fn make_profiles(&mut self, a: &Around, what: What) {
        let middle = self.mesh.point(a.point);
        let ring = a.ring();
        if what == What::Points {
            let closed = if a.fan.closed { ring.len() } else { ring.len() - 1 };
            for k in 0..closed {
                self.make_profile(a.point, &ring[k], &ring[(k + 1) % ring.len()], middle);
            }
            return;
        }
        for (i, _) in a.bevelled() {
            let (after, before) = a.sides(i);
            let way = self.mesh.way(a, i);
            // In a corner of three or more, each profile is pulled towards its own edge, beside the profile.
            let far = if ring.len() > 2 { ((after.at - middle).dot(way) + (before.at - middle).dot(way)) / 2.0 } else { 0.0 };
            self.make_profile(a.point, after, before, middle + way * far);
        }
    }
    fn make_profile(&mut self, old: u32, a: &Place, b: &Place, corner: Vec3) {
        let key = edge(a.point, b.point);
        if a.point == b.point || self.profiles.contains_key(&key) {
            return;
        }
        let (first, last) = if a.point == key.0 { (a, b) } else { (b, a) };
        // A circle where both sides are as long: then this is half the angle's sine.
        let (u, v) = ((a.at - corner).normalize_or_zero(), (b.at - corner).normalize_or_zero());
        let round = ((1.0 - u.dot(v)) / 2.0).max(0.0).sqrt();
        let strength = pull(round, self.shape);
        let between = (1..self.segments)
            .map(|s| {
                let t = s as f32 / self.segments as f32;
                let (near, mid, far) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * strength, t * t);
                let at = (first.at * near + corner * mid + last.at * far) / (near + mid + far);
                self.new_point(old, at)
            })
            .collect::<Vec<u32>>();
        self.profiles.insert(key, Profile { first: first.point, between, pull: (corner, strength) });
    }
    /// The points from one end of a profile to the other, both included. The same point again and again where a strip
    /// ends in a tip.
    fn line(&self, from: u32, to: u32) -> Vec<u32> {
        match self.profiles.get(&edge(from, to)) {
            Some(p) if p.first == from => [&[from], p.between.as_slice(), &[to]].concat(),
            Some(p) => std::iter::once(from).chain(p.between.iter().rev().copied()).chain([to]).collect(),
            None if from == to => vec![from; self.segments as usize + 1],
            None => vec![from, to],
        }
    }

    /// Whether UVs run on across an edge without a cut.
    fn runs_on(&self, e: u32) -> bool {
        let m = self.mesh;
        let (a, b) = m.edges()[e as usize];
        m.layers().iter().filter(|l| l.role == Role::Uv).filter_map(|l| m.layer(UV, &l.name)).all(|uv| {
            [a, b].into_iter().all(|p| {
                let mut at = m.edge_faces(e).filter_map(|f| m.corners(f).find(|c| m.corner_point(*c as u32) == p)).map(|c| uv[c]);
                let first = at.next();
                at.all(|v| Some(v) == first)
            })
        })
    }
    /// The faces along a bevelled edge from `a` to `b`.
    fn strip(&mut self, e: u32, a: &Around, b: &Around) -> Vec<u32> {
        let place = |x: &Around| x.fan.edges.iter().position(|o| *o == e).unwrap_or(0);
        let (i, k) = (place(a), place(b));
        // The face after the edge at one end is the one before it at the other.
        let ((a0, a1), (b1, b0)) = (a.sides(i), b.sides(k));
        let face = self.face_of(a.fan.corners[i]);
        let (from_a, from_b) = (self.line(a0.point, a1.point), self.line(b0.point, b1.point));
        let runs_on = self.runs_on(e);
        let steps = self.segments as usize;
        // Across a cut in the UV map all of the strip belongs to the first face, up to its old edge.
        let corner = |line: &[u32], s: usize, near: &Place, far: &Place, old: Vec3| {
            let t = s as f32 / steps as f32;
            let from = if runs_on { near.from.toward(&far.from, t) } else { self.mesh.corner_at(face, near.at.lerp(old, t)) };
            Corner { point: line[s], from }
        };
        let (old_a, old_b) = (self.mesh.point(a.point), self.mesh.point(b.point));
        let on_a: Vec<Corner> = (0..=steps).map(|s| corner(&from_a, s, a0, a1, old_a)).collect();
        let on_b: Vec<Corner> = (0..=steps).map(|s| corner(&from_b, s, b0, b1, old_b)).collect();
        let is_seam = self.mesh.layer(SEAM, "").is_some_and(|s| s[e as usize]);
        if is_seam {
            self.draft.edge_like(a1.point, b1.point, e);
        }
        let mut made = vec![];
        for s in 0..steps {
            let mut corners = vec![on_a[s].clone(), on_b[s].clone(), on_b[s + 1].clone(), on_a[s + 1].clone()];
            corners.dedup_by(|x, y| x.point == y.point);
            if corners.len() > 1 && corners[0].point == corners[corners.len() - 1].point {
                corners.pop();
            }
            made.push(self.draft.add_face(corners, Origin::Same(face)));
        }
        made
    }

    /// Closes an opening.
    fn cap(&mut self, a: &Around, mut ring: Vec<Place>) -> Vec<u32> {
        if ring.len() < 3 {
            return vec![];
        }
        // The fan goes around the other way than the corners of a face.
        ring.reverse();
        let face = Origin::Same(self.face_of(a.fan.corners[0]));
        let runs_on = a.fan.edges.iter().all(|e| self.runs_on(*e));
        let one = Origin::Same(a.fan.corners[0]);
        let from = |parts: &[f32]| {
            if !runs_on {
                return one.clone();
            }
            let mut whole = 0.0;
            parts.iter().zip(&ring).filter(|(part, _)| **part > 0.0).fold(Origin::New, |sum, (part, place)| {
                whole += part;
                sum.toward(&place.from, part / whole)
            })
        };
        let count = ring.len();
        let sides: Vec<Vec<u32>> = (0..count).map(|k| self.line(ring[k].point, ring[(k + 1) % count].point)).collect();
        let steps = self.segments as usize;
        let mut made = vec![];
        if steps == 1 || sides.iter().any(|s| s.len() != steps + 1) {
            let mut corners = vec![];
            for (k, side) in sides.iter().enumerate() {
                for (s, point) in side[..side.len() - 1].iter().enumerate() {
                    let mut parts = vec![0.0; count];
                    let t = s as f32 / (side.len() - 1) as f32;
                    parts[k] = 1.0 - t;
                    parts[(k + 1) % count] = t;
                    corners.push(Corner { point: *point, from: from(&parts) });
                }
            }
            made.push(self.draft.add_face(corners, face));
            return made;
        }

        // A square grid from every corner of the ring to the middle. `half` steps on each side of it; the squares of two
        // neighbours share a line, or with an odd count have a row of faces between them.
        let half = steps / 2;
        let odd = steps % 2 == 1;
        let round = |k: usize| {
            let (sin, cos) = (TAU * k as f32 / count as f32).sin_cos();
            Vec2::new(cos, sin)
        };
        let outline: Vec<Vec2> = (0..count).map(round).collect();
        let bulge = self.bulge(a, &ring);
        let mut grid: HashMap<(usize, usize, usize), Corner> = HashMap::new();
        let mut middle: Option<u32> = None;
        for k in 0..count {
            let (next, before) = ((k + 1) % count, (k + count - 1) % count);
            for along in 0..=half {
                for back in 0..=half {
                    let (s, t) = (along as f32 * 2.0 / steps as f32, back as f32 * 2.0 / steps as f32);
                    let (to_next, to_last) = ((outline[k] + outline[next]) / 2.0, (outline[k] + outline[before]) / 2.0);
                    let flat = outline[k].lerp(to_next, s).lerp(to_last.lerp(Vec2::ZERO, s), t);
                    let parts = shares(&outline, flat);
                    let point = if back == 0 {
                        sides[k][along]
                    } else if along == 0 {
                        sides[before][steps - back]
                    } else if !odd
                        && along == half
                        && back == half
                        && let Some(p) = middle
                    {
                        p
                    } else if !odd && back == half {
                        // On the line that the neighbour before has made already, or will share with the last one.
                        match grid.get(&(before, half, along)) {
                            Some(c) => c.point,
                            None => self.new_point(a.point, self.patch(&ring, &parts, self.mesh.point(a.point), bulge)),
                        }
                    } else if !odd && along == half && k == count - 1 {
                        grid[&(0, back, half)].point
                    } else {
                        self.new_point(a.point, self.patch(&ring, &parts, self.mesh.point(a.point), bulge))
                    };
                    if !odd && along == half && back == half {
                        middle = Some(point);
                    }
                    grid.insert((k, along, back), Corner { point, from: from(&parts) });
                }
            }
        }
        let at = |k: usize, along: usize, back: usize| grid[&(k % count, along, back)].clone();
        for k in 0..count {
            for along in 0..half {
                for back in 0..half {
                    let square = vec![at(k, along, back), at(k, along + 1, back), at(k, along + 1, back + 1), at(k, along, back + 1)];
                    made.push(self.draft.add_face(square, face.clone()));
                }
            }
            for back in (0..half).filter(|_| odd) {
                let square = vec![at(k, half, back), at(k + 1, back, half), at(k + 1, back + 1, half), at(k, half, back + 1)];
                made.push(self.draft.add_face(square, face.clone()));
            }
        }
        if odd {
            made.push(self.draft.add_face((0..count).map(|k| at(k, half, half)).collect(), face));
        }
        made
    }
    /// A place on the round cap of a ring, whose corners count by `parts`: a surface with the profiles as its border.
    fn patch(&self, ring: &[Place], parts: &[f32], old: Vec3, bulge: Vec3) -> Vec3 {
        let count = ring.len();
        let (mut sum, mut whole) = (Vec3::ZERO, 0.0);
        let mut add = |at: Vec3, weight: f32| {
            sum += at * weight;
            whole += weight;
        };
        for i in 0..count {
            add(ring[i].at, parts[i] * parts[i]);
            for j in i + 1..count {
                let beside = j == i + 1 || (i == 0 && j == count - 1);
                let profile = self.profiles.get(&edge(ring[i].point, ring[j].point)).filter(|_| beside);
                let (at, strength) = profile.map_or((old, 1.0), |p| p.pull);
                add(at, 2.0 * parts[i] * parts[j] * strength);
            }
        }
        // Full in the middle, nothing at the border.
        let inside: f32 = parts.iter().map(|p| p * count as f32).product();
        sum / whole + bulge * inside
    }
    /// What the middle of a corner of three lacks to be round: three sides alone would leave a dent there.
    fn bulge(&self, a: &Around, ring: &[Place]) -> Vec3 {
        let [x, y, z] = ring else { return Vec3::ZERO };
        if a.is_point() {
            return Vec3::ZERO;
        }
        // Think of a cube's corner: the ring is the three ends of a ball's eighth, the old point the cube's corner. Two
        // coordinates of a profile's middle are the same, and three of the surface's; the power that makes the profile
        // (2 for a circle) makes the surface too.
        let old = self.mesh.point(a.point);
        let middle = (x.at + y.at + z.at - old) / 2.0;
        let strength = pull(std::f32::consts::FRAC_1_SQRT_2, self.shape);
        let on_profile = (0.5 + strength) / (1.0 + strength);
        let on_surface = 3f32.powf(on_profile.log2());
        let round = middle + (x.at + y.at + z.at - middle * 3.0) * on_surface;
        round - self.patch(ring, &[1.0 / 3.0; 3], old, Vec3::ZERO)
    }

    /// Puts the new corners into the faces that were there, with the profiles that run along them.
    fn replace_corners(&mut self, around: &[Around]) {
        let mut new: BTreeMap<u32, HashMap<u32, &Vec<Place>>> = BTreeMap::new();
        for a in around {
            for (corner, places) in a.fan.corners.iter().zip(&a.corners) {
                new.entry(self.face_of(*corner)).or_default().insert(*corner, places);
            }
        }
        for (face, new) in new {
            let mut corners = vec![];
            for c in self.mesh.corners(face).map(|c| c as u32) {
                let Some(places) = new.get(&c) else {
                    corners.push(Corner { point: self.mesh.corner_point(c), from: Origin::Same(c) });
                    continue;
                };
                for (k, place) in places.iter().enumerate() {
                    corners.push(Corner { point: place.point, from: place.from.clone() });
                    let Some(next) = places.get(k + 1) else { continue };
                    let line = self.line(place.point, next.point);
                    for s in 1..line.len() - 1 {
                        let from = place.from.toward(&next.from, s as f32 / (line.len() - 1) as f32);
                        corners.push(Corner { point: line[s], from });
                    }
                }
            }
            self.draft.set_face(face, corners);
        }
    }
    /// Edges that are only shorter now keep their seam, crease and such.
    fn keep_edges(&mut self, around: &[Around], ends: &BTreeMap<u32, usize>) {
        let kept: BTreeSet<u32> =
            around.iter().flat_map(|a| a.fan.edges.iter().zip(&a.wide)).filter(|(_, w)| **w == 0.0).map(|(e, _)| *e).collect();
        for e in kept {
            let (a, b) = self.mesh.edges()[e as usize];
            let end = |p: u32| {
                let Some(a) = ends.get(&p).map(|i| &around[*i]) else { return p };
                let i = a.fan.edges.iter().position(|o| *o == e).unwrap_or(0);
                // The corner after the edge, or on a border the one before it.
                match a.corners.get(i) {
                    Some(places) => places[0].point,
                    None => a.corners.last().and_then(|c| c.last()).map_or(p, |c| c.point),
                }
            };
            self.draft.edge_like(end(a), end(b), e);
        }
    }
}

/// How strongly a corner pulls the curve beside it: `round` makes a circle, at a shape of 0.5.
fn pull(round: f32, shape: f32) -> f32 {
    round * shape / (1.0 - shape).max(1e-3)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/bevel/tests.rs"]
mod tests;
