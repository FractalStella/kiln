use super::{emesh::*, meshplus, voxel};
use glam::{Mat3, Mat4, Quat, Vec3};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Air {
    pub gravity: Vec3,
    pub wind: Vec3,
    pub floor: Option<f32>,
}
impl Default for Air {
    fn default() -> Self {
        Air { gravity: Vec3::new(0.0, -9.81, 0.0), wind: Vec3::ZERO, floor: Some(0.0) }
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    pub half: Vec3,
    pub points: Vec<Vec3>,
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub mass: f32,
    pub bounce: f32,
    pub friction: f32,
    pub moves: bool,
    pub round: bool,
}

impl Body {
    pub fn from_mesh(m: &EMesh, world: Mat4, moves: bool, round: bool) -> (Body, Mat4) {
        let (scale, turn, shift) = world.to_scale_rotation_translation();
        let b = m.bounds();
        let centre = (b.min + b.max) * 0.5;
        let half = ((b.max - b.min) * 0.5 * scale.abs()).max(Vec3::splat(0.005));
        let mut points: Vec<Vec3> = m.verts.iter().map(|p| (Vec3::from(*p) - centre) * scale).collect();
        if points.len() > 160 {
            let step = points.len().div_ceil(160);
            points = points.into_iter().step_by(step).collect();
        }
        for k in 0..8 {
            points.push(Vec3::new(
                if k & 1 == 0 { -half.x } else { half.x },
                if k & 2 == 0 { -half.y } else { half.y },
                if k & 4 == 0 { -half.z } else { half.z },
            ));
        }
        if round {
            let r = half.max_element();
            points = (0..64)
                .map(|i| {
                    let y = 1.0 - (i as f32 + 0.5) / 32.0;
                    let ring = (1.0 - y * y).max(0.0).sqrt();
                    let a = i as f32 * 2.399_963;
                    Vec3::new(a.cos() * ring, y, a.sin() * ring) * r
                })
                .collect();
        }
        let at = shift + turn * (centre * scale);
        let offset = Mat4::from_translation(-centre);
        (
            Body {
                half,
                points,
                at,
                turn,
                velocity: Vec3::ZERO,
                spin: Vec3::ZERO,
                mass: (8.0 * half.x * half.y * half.z).max(0.001),
                bounce: 0.2,
                friction: 0.6,
                moves,
                round,
            },
            offset,
        )
    }
    fn inverse_mass(&self) -> f32 {
        if self.moves { 1.0 / self.mass } else { 0.0 }
    }
    fn inverse_inertia(&self) -> Mat3 {
        if !self.moves {
            return Mat3::ZERO;
        }
        let d = if self.round {
            let r = self.half.max_element();
            Vec3::splat(0.4 * self.mass * r * r)
        } else {
            let s = self.half * 2.0;
            Vec3::new(s.y * s.y + s.z * s.z, s.x * s.x + s.z * s.z, s.x * s.x + s.y * s.y) * (self.mass / 12.0)
        };
        let r = Mat3::from_quat(self.turn);
        r * Mat3::from_diagonal(Vec3::new(1.0 / d.x.max(1e-6), 1.0 / d.y.max(1e-6), 1.0 / d.z.max(1e-6))) * r.transpose()
    }
    fn speed_at(&self, p: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(p - self.at)
    }
    fn depth_of(&self, p: Vec3) -> Option<(Vec3, f32)> {
        if self.round {
            let r = self.half.max_element();
            let d = p - self.at;
            let l = d.length();
            return (l < r).then(|| (d.try_normalize().unwrap_or(Vec3::Y), r - l));
        }
        let local = self.turn.inverse() * (p - self.at);
        let gap = self.half - local.abs();
        if gap.min_element() <= 0.0 {
            return None;
        }
        let k = if gap.x <= gap.y && gap.x <= gap.z {
            0
        } else if gap.y <= gap.z {
            1
        } else {
            2
        };
        let mut n = Vec3::ZERO;
        n[k] = if local[k] >= 0.0 { 1.0 } else { -1.0 };
        Some((self.turn * n, gap[k]))
    }
}

struct Touch {
    a: usize,
    b: Option<usize>,
    at: Vec3,
    normal: Vec3,
    depth: f32,
}

fn touches(bodies: &[Body], floor: Option<f32>) -> Vec<Touch> {
    let mut out = vec![];
    let reach: Vec<f32> = bodies.iter().map(|b| b.points.iter().map(|p| p.length()).fold(b.half.length(), f32::max)).collect();
    for i in 0..bodies.len() {
        if let Some(y) = floor.filter(|_| bodies[i].moves) {
            for p in &bodies[i].points {
                let q = bodies[i].at + bodies[i].turn * *p;
                if q.y < y {
                    out.push(Touch { a: i, b: None, at: q, normal: Vec3::Y, depth: y - q.y });
                }
            }
        }
        for j in 0..bodies.len() {
            if i == j || !bodies[i].moves || bodies[i].at.distance(bodies[j].at) > reach[i] + reach[j] {
                continue;
            }
            if bodies[i].round && bodies[j].round {
                let (ra, rb) = (bodies[i].half.max_element(), bodies[j].half.max_element());
                let d = bodies[i].at - bodies[j].at;
                let l = d.length();
                if l < ra + rb && (i < j || !bodies[j].moves) {
                    let n = d.try_normalize().unwrap_or(Vec3::Y);
                    out.push(Touch { a: i, b: Some(j), at: bodies[j].at + n * rb, normal: n, depth: ra + rb - l });
                }
                continue;
            }
            for p in &bodies[i].points {
                let q = bodies[i].at + bodies[i].turn * *p;
                if let Some((normal, depth)) = bodies[j].depth_of(q) {
                    out.push(Touch { a: i, b: Some(j), at: q, normal, depth });
                }
            }
        }
    }
    out
}

pub fn step_bodies(bodies: &mut [Body], air: &Air, dt: f32) {
    for b in bodies.iter_mut().filter(|b| b.moves) {
        b.velocity += (air.gravity + (air.wind - b.velocity) * 0.02) * dt;
        b.spin *= 1.0 - 0.05 * dt;
    }
    let found = touches(bodies, air.floor);
    let mut held = vec![0.0f32; found.len()];
    for _ in 0..12 {
        for (k, c) in found.iter().enumerate() {
            let (ia, ib) = (bodies[c.a].inverse_inertia(), c.b.map_or(Mat3::ZERO, |j| bodies[j].inverse_inertia()));
            let (ma, mb) = (bodies[c.a].inverse_mass(), c.b.map_or(0.0, |j| bodies[j].inverse_mass()));
            let ra = c.at - bodies[c.a].at;
            let rb = c.b.map_or(Vec3::ZERO, |j| c.at - bodies[j].at);
            let relative = |bodies: &[Body]| bodies[c.a].speed_at(c.at) - c.b.map_or(Vec3::ZERO, |j| bodies[j].speed_at(c.at));
            let weight = |n: Vec3| ma + mb + n.dot((ia * ra.cross(n)).cross(ra)) + n.dot((ib * rb.cross(n)).cross(rb));
            let v = relative(bodies);
            let into = v.dot(c.normal);
            let bounce = c.b.map_or(bodies[c.a].bounce, |j| bodies[c.a].bounce.max(bodies[j].bounce));
            let want = if into < -1.0 { -into * bounce } else { 0.0 } + ((c.depth - 0.002).max(0.0) * 0.2 / dt).min(2.0);
            let denominator = weight(c.normal);
            if denominator < 1e-9 {
                continue;
            }
            let push = (want - into) / denominator;
            let total = (held[k] + push).max(0.0);
            let push = total - held[k];
            held[k] = total;
            let apply = |bodies: &mut [Body], impulse: Vec3| {
                if bodies[c.a].moves {
                    bodies[c.a].velocity += impulse * ma;
                    bodies[c.a].spin += ia * ra.cross(impulse);
                }
                if let Some(j) = c.b {
                    if bodies[j].moves {
                        bodies[j].velocity -= impulse * mb;
                        bodies[j].spin -= ib * rb.cross(impulse);
                    }
                }
            };
            apply(bodies, c.normal * push);
            let v = relative(bodies);
            let slide = v - c.normal * v.dot(c.normal);
            if let Some(along) = slide.try_normalize() {
                let d = weight(along);
                if d < 1e-9 {
                    continue;
                }
                let grip = c.b.map_or(bodies[c.a].friction, |j| (bodies[c.a].friction * bodies[j].friction).sqrt());
                let drag = (slide.length() / d).min(held[k] * grip);
                apply(bodies, -along * drag);
            }
        }
    }
    for b in bodies.iter_mut().filter(|b| b.moves) {
        b.at += b.velocity * dt;
        let s = b.spin;
        let angle = s.length() * dt;
        if angle > 1e-7 {
            b.turn = (Quat::from_axis_angle(s.normalize(), angle) * b.turn).normalize();
        }
        if b.velocity.length() < 0.04 && b.spin.length() < 0.08 {
            b.velocity *= 0.8;
            b.spin *= 0.8;
        }
    }
}

#[cfg(test)]
pub fn run_bodies(bodies: &mut Vec<Body>, air: &Air, frames: u32, fps: f32, substeps: u32) -> Vec<Vec<(Vec3, Quat)>> {
    let mut out: Vec<Vec<(Vec3, Quat)>> = vec![bodies.iter().map(|b| (b.at, b.turn)).collect()];
    let steps = substeps.clamp(1, 64);
    let dt = 1.0 / fps.max(1.0) / steps as f32;
    for _ in 1..=frames.min(10_000) {
        for _ in 0..steps {
            step_bodies(bodies, air, dt);
        }
        out.push(bodies.iter().map(|b| (b.at, b.turn)).collect());
    }
    out
}

pub struct Obstacles {
    shapes: Vec<(voxel::Nearest, Vec3, Vec3)>,
}
impl Obstacles {
    pub fn new(meshes: &[EMesh]) -> Obstacles {
        Obstacles {
            shapes: meshes
                .iter()
                .filter_map(|m| {
                    voxel::Nearest::new(m).map(|n| {
                        let b = m.bounds();
                        (n, b.min, b.max)
                    })
                })
                .collect(),
        }
    }
    pub fn push(&self, p: Vec3, skin: f32) -> Option<(Vec3, Vec3)> {
        for (near, lo, hi) in &self.shapes {
            if p.cmplt(*lo - Vec3::splat(skin)).any() || p.cmpgt(*hi + Vec3::splat(skin)).any() {
                continue;
            }
            let (q, n) = near.find(p);
            let out = (p - q).dot(n);
            if out < skin && p.distance(q) < (*hi - *lo).max_element() * 0.5 + skin {
                return Some((q + n * skin, n));
            }
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Fabric {
    pub stiffness: f32,
    pub bend: f32,
    pub damping: f32,
    pub thickness: f32,
    pub friction: f32,
    pub substeps: u32,
    pub pressure: f32,
    pub shape: f32,
}
impl Default for Fabric {
    fn default() -> Self {
        Fabric { stiffness: 0.9, bend: 0.2, damping: 0.02, thickness: 0.02, friction: 0.5, substeps: 12, pressure: 0.0, shape: 0.0 }
    }
}

struct Spring {
    a: usize,
    b: usize,
    rest: f32,
    strength: f32,
}

fn springs(m: &EMesh, fabric: &Fabric) -> Vec<Spring> {
    let at = |i: u32| Vec3::from(m.verts[i as usize]);
    let mut seen: HashSet<(u32, u32)> = HashSet::new();
    let mut out = vec![];
    let mut add = |a: u32, b: u32, strength: f32, out: &mut Vec<Spring>| {
        if a != b && seen.insert((a.min(b), a.max(b))) {
            out.push(Spring { a: a as usize, b: b as usize, rest: at(a).distance(at(b)), strength });
        }
    };
    for e in m.all_edges() {
        add(e.0, e.1, fabric.stiffness, &mut out);
    }
    for f in &m.faces {
        if f.v.len() >= 4 {
            for i in 0..f.v.len() {
                add(f.v[i], f.v[(i + 2) % f.v.len()], fabric.stiffness * 0.7, &mut out);
            }
        }
    }
    if fabric.bend > 0.0 {
        let links = vert_links(m);
        for (v, list) in links.iter().enumerate() {
            let here = at(v as u32);
            for (k, &a) in list.iter().enumerate() {
                let da = (at(a) - here).normalize_or_zero();
                if let Some(&b) = list
                    .iter()
                    .skip(k + 1)
                    .min_by(|x, y| da.dot((at(**x) - here).normalize_or_zero()).total_cmp(&da.dot((at(**y) - here).normalize_or_zero())))
                {
                    if da.dot((at(b) - here).normalize_or_zero()) < -0.6 {
                        add(a, b, fabric.bend, &mut out);
                    }
                }
            }
        }
    }
    out
}

fn volume(p: &[Vec3], tris: &[(u32, u32, u32, u32)]) -> f32 {
    tris.iter().map(|t| p[t.1 as usize].dot(p[t.2 as usize].cross(p[t.3 as usize])) / 6.0).sum()
}

fn best_turn(rest: &[Vec3], now: &[Vec3], rest_middle: Vec3, middle: Vec3, start: Quat) -> Quat {
    let mut a = [Vec3::ZERO; 3];
    for (r, p) in rest.iter().zip(now) {
        let (r, p) = (*r - rest_middle, *p - middle);
        a[0] += p * r.x;
        a[1] += p * r.y;
        a[2] += p * r.z;
    }
    let mut q = start;
    for _ in 0..12 {
        let r = Mat3::from_quat(q);
        let turn = r.x_axis.cross(a[0]) + r.y_axis.cross(a[1]) + r.z_axis.cross(a[2]);
        let size = (r.x_axis.dot(a[0]) + r.y_axis.dot(a[1]) + r.z_axis.dot(a[2])).abs() + 1e-9;
        let w = turn / size;
        let angle = w.length();
        if angle < 1e-6 {
            break;
        }
        q = (Quat::from_axis_angle(w / angle, angle) * q).normalize();
    }
    q
}

#[cfg(test)]
pub fn run_cloth(m: &EMesh, pins: &[f32], air: &Air, fabric: &Fabric, obstacles: &Obstacles, frames: u32, fps: f32) -> Vec<Vec<P3>> {
    run_cloth_driven(m, pins, air, fabric, obstacles, frames, fps, &mut |_| Some(Drive::default()))
}

#[derive(Default)]
pub struct Drive {
    pub obstacles: Option<Obstacles>,
    pub pins: Option<Vec<Vec3>>,
}

pub fn run_cloth_driven(
    m: &EMesh,
    pins: &[f32],
    air: &Air,
    fabric: &Fabric,
    still: &Obstacles,
    frames: u32,
    fps: f32,
    drive: &mut dyn FnMut(u32) -> Option<Drive>,
) -> Vec<Vec<P3>> {
    let rest: Vec<Vec3> = m.verts.iter().map(|p| Vec3::from(*p)).collect();
    let n = rest.len();
    if n == 0 {
        return vec![];
    }
    let mut now = rest.clone();
    let mut before = rest.clone();
    let held: Vec<f32> = (0..n).map(|i| pins.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0)).collect();
    let free = |i: usize| 1.0 - held[i];
    let links = springs(m, fabric);
    let tris = m.triangles();
    let full = volume(&rest, &tris);
    let rest_middle = rest.iter().sum::<Vec3>() / n as f32;
    let mut turn = Quat::IDENTITY;
    let steps = fabric.substeps.clamp(1, 64);
    let dt = 1.0 / fps.max(1.0) / steps as f32;
    let mut out = vec![m.verts.clone()];
    let mut goal = rest.clone();
    for frame in 1..=frames.min(10_000) {
        let Some(driven) = drive(frame) else { break };
        let obstacles = driven.obstacles.as_ref().unwrap_or(still);
        let from = goal.clone();
        if let Some(to) = driven.pins.filter(|p| p.len() == n) {
            goal = to;
        }
        for step in 0..steps {
            let along = (step + 1) as f32 / steps as f32;
            for i in 0..n {
                if held[i] >= 0.999 {
                    continue;
                }
                let velocity = (now[i] - before[i]) * (1.0 - fabric.damping.clamp(0.0, 1.0));
                before[i] = now[i];
                now[i] += velocity + (air.gravity + air.wind) * dt * dt * free(i);
            }
            for _ in 0..4 {
                for s in &links {
                    let d = now[s.b] - now[s.a];
                    let l = d.length();
                    if l < 1e-8 {
                        continue;
                    }
                    let (wa, wb) = (free(s.a), free(s.b));
                    if wa + wb <= 1e-4 {
                        continue;
                    }
                    let fix = d * ((l - s.rest) / l) * (s.strength.clamp(0.0, 1.0)) / (wa + wb);
                    now[s.a] += fix * wa;
                    now[s.b] -= fix * wb;
                }
            }
            if fabric.pressure > 0.0 && full.abs() > 1e-6 {
                let mut pull = vec![Vec3::ZERO; n];
                for t in &tris {
                    let (a, b, c) = (t.1 as usize, t.2 as usize, t.3 as usize);
                    pull[a] += now[b].cross(now[c]) / 6.0;
                    pull[b] += now[c].cross(now[a]) / 6.0;
                    pull[c] += now[a].cross(now[b]) / 6.0;
                }
                let weight: f32 = pull.iter().enumerate().map(|(i, g)| g.length_squared() * free(i)).sum();
                if weight > 1e-12 {
                    let k = (volume(&now, &tris) - full * fabric.pressure) / weight;
                    for i in 0..n {
                        now[i] -= pull[i] * k * free(i) * 0.5;
                    }
                }
            }
            if fabric.shape > 0.0 {
                let middle = now.iter().sum::<Vec3>() / n as f32;
                turn = best_turn(&rest, &now, rest_middle, middle, turn);
                let k = (fabric.shape.clamp(0.0, 1.0) * 0.25).min(1.0);
                for i in 0..n {
                    let goal = middle + turn * (rest[i] - rest_middle);
                    let part = k * free(i);
                    let here = now[i];
                    now[i] = here + (goal - here) * part;
                }
            }
            for i in 0..n {
                if held[i] >= 0.999 {
                    now[i] = from[i].lerp(goal[i], along);
                    before[i] = now[i];
                    continue;
                }
                if held[i] > 0.0 && goal[i] != from[i] {
                    let carried = (goal[i] - from[i]) * held[i] / steps as f32;
                    now[i] += carried;
                    before[i] += carried;
                }
                let mut touched = None;
                if let Some(floor) = air.floor {
                    if now[i].y < floor + fabric.thickness {
                        now[i].y = floor + fabric.thickness;
                        touched = Some(Vec3::Y);
                    }
                }
                if let Some((to, normal)) = obstacles.push(now[i], fabric.thickness) {
                    now[i] = to;
                    touched = Some(normal);
                }
                if let Some(normal) = touched {
                    let v = now[i] - before[i];
                    let slide = v - normal * v.dot(normal);
                    before[i] += slide * fabric.friction.clamp(0.0, 1.0);
                }
            }
        }
        if now.iter().any(|p| !p.is_finite()) {
            break;
        }
        out.push(now.iter().map(|p| p.to_array()).collect());
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Hair {
    pub count: u32,
    pub length: f32,
    pub width: f32,
    pub segments: u32,
    pub droop: f32,
    pub curl: f32,
    pub curl_turns: f32,
    pub clump: f32,
    pub random: f32,
    pub cards: bool,
    pub seed: u32,
}
impl Default for Hair {
    fn default() -> Self {
        Hair {
            count: 300,
            length: 0.25,
            width: 0.02,
            segments: 6,
            droop: 0.5,
            curl: 0.0,
            curl_turns: 2.0,
            clump: 0.2,
            random: 0.3,
            cards: true,
            seed: 1,
        }
    }
}

pub fn grow_hair(m: &EMesh, faces: &HashSet<usize>, density: Option<&[f32]>, h: &Hair, material: Option<u32>) -> EMesh {
    let normals = meshplus::vertex_normals(m);
    let mut tris: Vec<(usize, [u32; 3])> = m
        .triangles()
        .into_iter()
        .filter(|t| faces.is_empty() || faces.contains(&(t.0 as usize)))
        .map(|t| (t.0 as usize, [t.1, t.2, t.3]))
        .collect();
    tris.sort_by_key(|t| t.0);
    let weight = |t: &[u32; 3]| {
        let p = t.map(|v| Vec3::from(m.verts[v as usize]));
        let area = (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5;
        area * density.map_or(1.0, |d| t.iter().map(|&v| d[v as usize]).sum::<f32>() / 3.0)
    };
    let total: f32 = tris.iter().map(|t| weight(&t.1)).sum();
    let mut out = EMesh::default();
    if total <= 0.0 {
        return out;
    }
    let count = h.count.min(20_000) as usize;
    let segments = h.segments.clamp(1, 32) as usize;
    let mut roots: Vec<(Vec3, Vec3)> = vec![];
    let mut sum = 0.0;
    let mut next = 0usize;
    for (_, t) in &tris {
        sum += weight(t);
        while next < count && (next as f32 + 0.5) / count as f32 * total <= sum {
            let (mut u, mut v) = (meshplus::noise(h.seed, next as u32, 61), meshplus::noise(h.seed, next as u32, 67));
            if u + v > 1.0 {
                u = 1.0 - u;
                v = 1.0 - v;
            }
            let p = t.map(|i| Vec3::from(m.verts[i as usize]));
            let n = t.map(|i| normals[i as usize]);
            roots.push((p[0] + (p[1] - p[0]) * u + (p[2] - p[0]) * v, (n[0] * (1.0 - u - v) + n[1] * u + n[2] * v).normalize_or_zero()));
            next += 1;
        }
    }
    let guides: Vec<usize> = (0..roots.len()).step_by(12).collect();
    let strand = |i: usize| -> Vec<Vec3> {
        let (root, normal) = roots[i];
        let wobble =
            Vec3::new(meshplus::noise(h.seed, i as u32, 71), meshplus::noise(h.seed, i as u32, 73), meshplus::noise(h.seed, i as u32, 79))
                * 2.0
                - Vec3::ONE;
        let mut dir = (normal + wobble * h.random).normalize_or_zero();
        let long = h.length * (1.0 - meshplus::noise(h.seed, i as u32, 83) * h.random * 0.5);
        let step = long / segments as f32;
        let side = dir.any_orthonormal_vector();
        let other = dir.cross(side);
        let mut at = root;
        let mut points = vec![root];
        for s in 1..=segments {
            dir = (dir + Vec3::new(0.0, -1.0, 0.0) * h.droop * 2.0 / segments as f32).normalize_or_zero();
            if dir.dot(normal) < -0.2 {
                dir = (dir - normal * (dir.dot(normal) + 0.2)).normalize_or_zero();
            }
            at += dir * step;
            let t = s as f32 / segments as f32;
            let angle = t * h.curl_turns * std::f32::consts::TAU + meshplus::noise(h.seed, i as u32, 89) * std::f32::consts::TAU;
            points.push(at + (side * angle.cos() + other * angle.sin()) * h.curl * long * 0.2 * t);
        }
        points
    };
    let guide_strands: HashMap<usize, Vec<Vec3>> = guides.iter().map(|&g| (g, strand(g))).collect();
    for i in 0..roots.len() {
        let mut points = strand(i);
        if h.clump > 0.0 {
            if let Some(&g) =
                guides.iter().min_by(|a, b| roots[**a].0.distance_squared(roots[i].0).total_cmp(&roots[**b].0.distance_squared(roots[i].0)))
            {
                for (s, p) in points.iter_mut().enumerate() {
                    let t = s as f32 / segments as f32;
                    *p = p.lerp(guide_strands[&g][s], h.clump.clamp(0.0, 1.0) * t * t);
                }
            }
        }
        if !h.cards {
            let base = out.verts.len() as u32;
            for p in &points {
                out.verts.push(p.to_array());
            }
            for s in 0..segments as u32 {
                out.add_wire(base + s, base + s + 1);
            }
            continue;
        }
        let normal = roots[i].1;
        let base = out.verts.len() as u32;
        for (s, p) in points.iter().enumerate() {
            let along = if s + 1 < points.len() { points[s + 1] - *p } else { *p - points[s - 1] };
            let across = along.cross(normal).try_normalize().unwrap_or_else(|| along.normalize_or_zero().any_orthonormal_vector());
            let half = h.width * 0.5 * (1.0 - s as f32 / segments as f32 * 0.85);
            out.verts.push((*p - across * half).to_array());
            out.verts.push((*p + across * half).to_array());
        }
        for s in 0..segments {
            let a = base + s as u32 * 2;
            let (v0, v1) = (s as f32 / segments as f32, (s + 1) as f32 / segments as f32);
            let mut f = Face::new(vec![a, a + 1, a + 3, a + 2], material);
            f.uv = vec![[0.0, 1.0 - v0], [1.0, 1.0 - v0], [1.0, 1.0 - v1], [0.0, 1.0 - v1]];
            f.tx.auto = false;
            out.faces.push(f);
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Burst {
    pub count: u32,
    pub speed: f32,
    pub spread: f32,
    pub life: f32,
    pub emit_for: f32,
    pub size: f32,
    pub size_random: f32,
    pub tumble: f32,
    pub shrink: bool,
    pub seed: u32,
}
impl Default for Burst {
    fn default() -> Self {
        Burst {
            count: 60,
            speed: 2.0,
            spread: 0.3,
            life: 2.0,
            emit_for: 1.0,
            size: 0.15,
            size_random: 0.4,
            tumble: 180.0,
            shrink: true,
            seed: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub at: Vec3,
    pub turn: Quat,
    pub scale: f32,
}

pub fn particle_roots(m: &EMesh, count: u32, seed: u32) -> Vec<(Vec3, Vec3)> {
    let tris = m.triangles();
    let areas: Vec<f32> = tris
        .iter()
        .map(|t| {
            (Vec3::from(m.verts[t.2 as usize]) - Vec3::from(m.verts[t.1 as usize]))
                .cross(Vec3::from(m.verts[t.3 as usize]) - Vec3::from(m.verts[t.1 as usize]))
                .length()
                * 0.5
        })
        .collect();
    let total: f32 = areas.iter().sum();
    if total <= 0.0 {
        return vec![];
    }
    (0..count.min(2000))
        .map(|i| {
            let mut pick = meshplus::noise(seed, i, 91) * total;
            let mut k = 0;
            while k + 1 < tris.len() && pick > areas[k] {
                pick -= areas[k];
                k += 1;
            }
            let t = &tris[k];
            let (a, b, c) = (Vec3::from(m.verts[t.1 as usize]), Vec3::from(m.verts[t.2 as usize]), Vec3::from(m.verts[t.3 as usize]));
            let (mut u, mut v) = (meshplus::noise(seed, i, 93), meshplus::noise(seed, i, 97));
            if u + v > 1.0 {
                u = 1.0 - u;
                v = 1.0 - v;
            }
            (a + (b - a) * u + (c - a) * v, (b - a).cross(c - a).normalize_or_zero())
        })
        .collect()
}

pub fn particles_at(roots: &[(Vec3, Vec3)], b: &Burst, air: &Air, time: f32) -> Vec<Option<Piece>> {
    roots
        .iter()
        .enumerate()
        .map(|(i, (root, normal))| {
            let i = i as u32;
            let born = if b.emit_for <= 0.0 { 0.0 } else { i as f32 / roots.len() as f32 * b.emit_for };
            let age = time - born;
            if age < 0.0 || (b.life > 0.0 && age > b.life) {
                return None;
            }
            let wobble = Vec3::new(meshplus::noise(b.seed, i, 101), meshplus::noise(b.seed, i, 103), meshplus::noise(b.seed, i, 107)) * 2.0
                - Vec3::ONE;
            let velocity =
                (*normal + wobble * b.spread).normalize_or_zero() * b.speed * (1.0 - meshplus::noise(b.seed, i, 109) * b.spread * 0.5);
            let mut at = *root + velocity * age + (air.gravity + air.wind) * 0.5 * age * age;
            if let Some(floor) = air.floor {
                at.y = at.y.max(floor.min(root.y));
            }
            let spin = wobble.try_normalize().unwrap_or(Vec3::Y);
            let fade = if b.shrink && b.life > 0.0 { (1.0 - ((age / b.life - 0.7) / 0.3).clamp(0.0, 1.0)).max(0.02) } else { 1.0 };
            let size = b.size * (1.0 - meshplus::noise(b.seed, i, 113) * b.size_random) * fade;
            Some(Piece { at, turn: Quat::from_axis_angle(spin, (b.tumble * age).to_radians()), scale: size })
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/simulate/tests.rs"]
mod tests;
