use super::emesh::{self, EMesh, Edge, VGroup, v3};
use glam::{Quat, Vec3};
use std::collections::{HashMap, HashSet};

pub const MASK: &str = ".sculpt_mask";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Draw,
    DrawSharp,
    Clay,
    ClayStrips,
    ClayThumb,
    Layer,
    Inflate,
    Blob,
    Crease,
    Smooth,
    Flatten,
    Fill,
    Scrape,
    Pinch,
    Grab,
    ElasticGrab,
    SnakeHook,
    Thumb,
    Nudge,
    Rotate,
    SlideRelax,
    Pose,
    Cloth,
    Mask,
}
pub const KINDS: [(Kind, &str, &str); 24] = [
    (Kind::Draw, "Draw", "Push the surface along its normal (Shift digs in)"),
    (Kind::DrawSharp, "Draw Sharp", "A thin, hard stroke: folds and cuts"),
    (Kind::Clay, "Clay", "Builds up flat layers, like pressing clay on"),
    (Kind::ClayStrips, "Clay Strips", "Square-ended strips of clay: block out muscle"),
    (Kind::ClayThumb, "Clay Thumb", "Flattens and drags like a thumb in clay"),
    (Kind::Layer, "Layer", "Raises to one even height, however often you go over it"),
    (Kind::Inflate, "Inflate", "Move every point along its own normal"),
    (Kind::Blob, "Blob", "Swells into a ball under the brush"),
    (Kind::Crease, "Crease", "Cuts a pinched groove (Shift makes a ridge)"),
    (Kind::Smooth, "Smooth", "Relax bumps (Shift with any brush)"),
    (Kind::Flatten, "Flatten", "Pull points onto the average plane under the brush"),
    (Kind::Fill, "Fill", "Raises only what lies below the surface: fills dents"),
    (Kind::Scrape, "Scrape", "Lowers only what sticks out: shaves bumps"),
    (Kind::Pinch, "Pinch", "Draw points together, for creases"),
    (Kind::Grab, "Grab", "Pick up the surface and drag it"),
    (Kind::ElasticGrab, "Elastic Grab", "Drags like rubber: the whole form gives a little"),
    (Kind::SnakeHook, "Snake Hook", "Pulls out horns, tails and tendrils"),
    (Kind::Thumb, "Thumb", "Smears the surface along itself"),
    (Kind::Nudge, "Nudge", "Pushes points along the stroke"),
    (Kind::Rotate, "Rotate", "Twists what is under the brush"),
    (Kind::SlideRelax, "Slide Relax", "Evens out the points without changing the shape"),
    (Kind::Cloth, "Cloth", "Drags like fabric: the surface keeps its size and folds"),
    (Kind::Pose, "Pose", "Bends a limb round the edge of the brush"),
    (Kind::Mask, "Mask", "Paint where brushes cannot reach (Shift erases)"),
];
impl Kind {
    pub fn drags(self) -> bool {
        matches!(self, Kind::Grab | Kind::ElasticGrab | Kind::Thumb | Kind::Pose | Kind::Rotate)
    }
    pub fn follows(self) -> bool {
        matches!(self, Kind::SnakeHook | Kind::Nudge | Kind::ClayThumb | Kind::Cloth)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Falloff {
    #[default]
    Smooth,
    Sphere,
    Root,
    Sharp,
    Linear,
    Constant,
}
impl Falloff {
    pub const ALL: [(Falloff, &'static str); 6] = [
        (Falloff::Smooth, "Smooth"),
        (Falloff::Sphere, "Round"),
        (Falloff::Root, "Root"),
        (Falloff::Sharp, "Sharp"),
        (Falloff::Linear, "Straight"),
        (Falloff::Constant, "Flat"),
    ];
    pub fn weight(self, distance: f32, radius: f32) -> f32 {
        let t = (1.0 - distance / radius.max(1e-6)).clamp(0.0, 1.0);
        match self {
            Falloff::Smooth => t * t * (3.0 - 2.0 * t),
            Falloff::Sphere => (t * (2.0 - t)).max(0.0).sqrt(),
            Falloff::Root => t.sqrt(),
            Falloff::Sharp => t * t,
            Falloff::Linear => t,
            Falloff::Constant => {
                if distance < radius {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct BrushSet {
    pub kind: Kind,
    pub radius: f32,
    pub strength: f32,
    pub sym: [bool; 3],
    pub radial: u32,
    pub radial_axis: usize,
    pub falloff: Falloff,
    pub spacing: f32,
    pub pressure: bool,
    pub dynamic: bool,
    pub detail: f32,
    pub voxel: f32,
}
impl Default for BrushSet {
    fn default() -> Self {
        BrushSet {
            kind: Kind::Draw,
            radius: 0.25,
            strength: 0.5,
            sym: [false; 3],
            radial: 1,
            radial_axis: 1,
            falloff: Falloff::Smooth,
            spacing: 0.15,
            pressure: true,
            dynamic: false,
            detail: 0.05,
            voxel: 0.08,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Image {
    pub flip: Vec3,
    pub turn: Quat,
}
impl Image {
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.turn * (p * self.flip)
    }
}

pub fn images(b: &BrushSet) -> Vec<Image> {
    let mut flips = vec![Vec3::ONE];
    for k in 0..3 {
        if b.sym[k] {
            let mut f = Vec3::ONE;
            f[k] = -1.0;
            let more: Vec<Vec3> = flips.iter().map(|x| *x * f).collect();
            flips.extend(more);
        }
    }
    let n = b.radial.clamp(1, 64);
    let mut axis = Vec3::ZERO;
    axis[b.radial_axis.min(2)] = 1.0;
    flips
        .into_iter()
        .flat_map(|flip| {
            (0..n).map(move |i| Image { flip, turn: Quat::from_axis_angle(axis, std::f32::consts::TAU * i as f32 / n as f32) })
        })
        .collect()
}

pub fn vertex_normals(m: &EMesh) -> Vec<Vec3> {
    super::meshplus::vertex_normals(m)
}

pub fn mask_of(m: &EMesh) -> Vec<f32> {
    m.group(MASK).map_or_else(|| vec![0.0; m.verts.len()], |g| g.dense(m.verts.len()))
}
pub fn store_mask(m: &mut EMesh, values: &[f32]) {
    let w: Vec<(u32, f32)> = values.iter().enumerate().filter(|(_, v)| **v > 0.001).map(|(i, v)| (i as u32, v.min(1.0))).collect();
    m.groups.retain(|g| g.name != MASK);
    if !w.is_empty() {
        m.groups.push(VGroup { name: MASK.into(), w });
    }
}
pub fn mask_all(m: &mut EMesh, value: f32) {
    let n = m.verts.len();
    store_mask(m, &vec![value; n]);
}
pub fn mask_invert(m: &mut EMesh) {
    let v: Vec<f32> = mask_of(m).iter().map(|v| 1.0 - v).collect();
    store_mask(m, &v);
}
pub fn mask_blur(m: &mut EMesh) {
    let old = mask_of(m);
    let links = emesh::vert_links(m);
    let next: Vec<f32> = old
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let l = &links[i];
            if l.is_empty() { *v } else { (*v + l.iter().map(|&j| old[j as usize]).sum::<f32>() / l.len() as f32) * 0.5 }
        })
        .collect();
    store_mask(m, &next);
}

#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub center: Vec3,
    pub radius: f32,
    pub amount: f32,
    pub invert: bool,
    pub travel: Vec3,
}

pub struct Stroke {
    pub base: Vec<Vec3>,
    pub layer: HashMap<usize, f32>,
}
impl Stroke {
    pub fn start(m: &EMesh) -> Stroke {
        Stroke { base: m.verts.iter().map(|p| v3(*p)).collect(), layer: HashMap::new() }
    }
}

pub fn stroke(m: &mut EMesh, b: &BrushSet, kind: Kind, stamp: Stamp, memory: &mut Stroke) -> usize {
    let normals = vertex_normals(m);
    let links = if matches!(kind, Kind::Smooth | Kind::SlideRelax) { emesh::vert_links(m) } else { vec![] };
    let mask = mask_of(m);
    let hidden = super::model_ops::hidden_only(m);
    let sign = if stamp.invert { -1.0 } else { 1.0 };
    let mut new_mask = (kind == Kind::Mask).then(|| mask.clone());
    let mut touched = 0;
    let mut done: Vec<Vec3> = vec![];
    for image in images(b) {
        let c = image.point(stamp.center);
        let travel = image.point(stamp.travel);
        if done.iter().any(|d| d.distance(c) < stamp.radius * 0.05) {
            continue;
        }
        done.push(c);
        let near: Vec<(usize, f32)> = m
            .verts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                if hidden.contains(&(i as u32)) {
                    return None;
                }
                let d = (v3(*p) - c).length();
                (d < stamp.radius).then(|| (i, b.falloff.weight(d, stamp.radius)))
            })
            .collect();
        if near.is_empty() {
            continue;
        }
        let total: f32 = near.iter().map(|x| x.1).sum::<f32>().max(1e-6);
        let normal = near.iter().fold(Vec3::ZERO, |a, (i, w)| a + normals[*i] * *w).normalize_or_zero();
        let middle = near.iter().fold(Vec3::ZERO, |a, (i, w)| a + v3(m.verts[*i]) * *w) / total;
        let old: HashMap<usize, Vec3> = if links.is_empty() {
            HashMap::new()
        } else {
            near.iter()
                .flat_map(|(i, _)| std::iter::once(*i).chain(links[*i].iter().map(|&j| j as usize)))
                .map(|i| (i, v3(m.verts[i])))
                .collect()
        };
        let along = (travel - normal * travel.dot(normal)).try_normalize();
        for &(i, w) in &near {
            if let Some(values) = &mut new_mask {
                let step = (stamp.amount / stamp.radius.max(1e-6) * 6.0).clamp(0.0, 1.0) * w;
                values[i] = (values[i] + step * sign).clamp(0.0, 1.0);
                touched += 1;
                continue;
            }
            let free = 1.0 - mask[i];
            if free <= 0.001 {
                continue;
            }
            let w = w * free;
            let p = v3(m.verts[i]);
            let amount = stamp.amount;
            let height = (p - middle).dot(normal);
            let settle = (amount * 8.0 * w).min(1.0);
            let q = match kind {
                Kind::Draw => p + normal * amount * w * sign,
                Kind::DrawSharp => {
                    let d = (p - c).length() / stamp.radius;
                    p + normals[i] * amount * (1.0 - d).max(0.0).powi(3) * free * 1.8 * sign
                }
                Kind::Clay => {
                    let lift = stamp.radius * 0.18 * sign;
                    let want = lift - height;
                    if want * sign > 0.0 { p + normal * want * settle } else { p }
                }
                Kind::ClayStrips => {
                    let across = along.map(|a| a.cross(normal));
                    let d = p - c;
                    let square = match (along, across) {
                        (Some(a), Some(s)) => d.dot(a).abs().max(d.dot(s).abs()) / (stamp.radius * 0.75),
                        _ => d.length() / stamp.radius,
                    };
                    if square > 1.0 {
                        p
                    } else {
                        let want = stamp.radius * 0.15 * sign - height;
                        if want * sign > 0.0 { p + normal * want * (amount * 10.0 * free * (1.0 - square.powi(4))).min(1.0) } else { p }
                    }
                }
                Kind::ClayThumb => {
                    let flat = p - normal * height * settle;
                    flat + travel * w * 0.6
                }
                Kind::Layer => {
                    let reach = stamp.radius * 0.2;
                    let held = memory.layer.entry(i).or_insert(0.0);
                    *held = (*held + w * amount * 6.0 / reach.max(1e-6) * reach).clamp(0.0, reach);
                    let from = memory.base.get(i).copied().unwrap_or(p);
                    from + normals[i] * *held * sign
                }
                Kind::Inflate => p + normals[i] * amount * w * sign,
                Kind::Blob => {
                    let out = (p - (c - normal * stamp.radius * 0.5)).normalize_or_zero();
                    p + out * amount * w * sign
                }
                Kind::Crease => {
                    let to = c - p;
                    let sideways = to - normal * to.dot(normal);
                    p + sideways * (amount * 2.0 * w).min(1.0) - normal * amount * w * w * sign
                }
                Kind::Smooth => {
                    let ns = &links[i];
                    if ns.is_empty() {
                        p
                    } else {
                        let mean = ns.iter().map(|&j| old[&(j as usize)]).sum::<Vec3>() / ns.len() as f32;
                        p + (mean - p) * settle
                    }
                }
                Kind::Flatten => p - normal * height * settle,
                Kind::Fill => {
                    let (h, below) = (height, height * sign < 0.0);
                    if below { p - normal * h * settle } else { p }
                }
                Kind::Scrape => {
                    let (h, above) = (height, height * sign > 0.0);
                    if above { p - normal * h * settle } else { p }
                }
                Kind::Pinch => {
                    let to = c - p;
                    let sideways = to - normal * to.dot(normal);
                    p + sideways * (amount * 3.0 * w).min(1.0) * sign
                }
                Kind::SnakeHook | Kind::Cloth => p + travel * w,
                Kind::Nudge => p + (travel - normals[i] * travel.dot(normals[i])) * w,
                Kind::SlideRelax => {
                    let ns = &links[i];
                    if ns.is_empty() {
                        p
                    } else {
                        let mean = ns.iter().map(|&j| old[&(j as usize)]).sum::<Vec3>() / ns.len() as f32;
                        let slide = mean - p;
                        p + (slide - normals[i] * slide.dot(normals[i])) * settle
                    }
                }
                Kind::Grab | Kind::ElasticGrab | Kind::Thumb | Kind::Rotate | Kind::Pose | Kind::Mask => p,
            };
            if q.is_finite() {
                m.verts[i] = q.to_array();
                touched += 1;
            }
        }
    }
    if let Some(values) = new_mask {
        store_mask(m, &values);
    }
    if kind == Kind::Cloth && memory.base.len() == m.verts.len() {
        for image in images(b) {
            keep_lengths(m, &memory.base, image.point(stamp.center), stamp.radius * 2.0, &mask, &hidden, 12);
        }
    }
    touched
}

pub fn keep_lengths(
    m: &mut EMesh,
    rest: &[Vec3],
    centre: Vec3,
    reach: f32,
    mask: &[f32],
    hidden: &HashSet<u32>,
    rounds: usize,
) {
    let free: Vec<f32> = (0..m.verts.len())
        .map(|i| {
            if hidden.contains(&(i as u32)) {
                return 0.0;
            }
            let d = rest[i].distance(centre) / reach.max(1e-6);
            (1.0 - mask.get(i).copied().unwrap_or(0.0)) * (1.0 - d * d).clamp(0.0, 1.0)
        })
        .collect();
    let edges: Vec<Edge> =
        m.all_edges().into_iter().filter(|e| free[e.0 as usize] > 0.0 || free[e.1 as usize] > 0.0).collect();
    let mut now: Vec<Vec3> = m.verts.iter().map(|p| v3(*p)).collect();
    for _ in 0..rounds {
        for e in &edges {
            let (a, b) = (e.0 as usize, e.1 as usize);
            let want = rest[a].distance(rest[b]);
            let apart = now[b] - now[a];
            let length = apart.length();
            let share = free[a] + free[b];
            if length < 1e-7 || share < 1e-6 {
                continue;
            }
            let fix = apart * ((length - want) / length) * 0.5;
            now[a] += fix * (free[a] / share) * free[a].min(1.0).sqrt();
            now[b] -= fix * (free[b] / share) * free[b].min(1.0).sqrt();
        }
    }
    for (i, p) in now.into_iter().enumerate() {
        if free[i] > 0.0 && p.is_finite() {
            m.verts[i] = p.to_array();
        }
    }
}

pub struct Held {
    pub image: Image,
    pub set: Vec<(usize, f32)>,
    pub centre: Vec3,
    pub normal: Vec3,
    pub pivot: Vec3,
}

pub struct Drag {
    pub held: Vec<Held>,
    pub base: HashMap<usize, Vec3>,
    pub kind: Kind,
    pub radius: f32,
}

pub fn grab_start(m: &EMesh, b: &BrushSet, kind: Kind, start: Vec3, radius: f32) -> Drag {
    let normals = vertex_normals(m);
    let mask = mask_of(m);
    let hidden = super::model_ops::hidden_only(m);
    let mut held: Vec<Held> = vec![];
    let mut base = HashMap::new();
    let mut taken: HashSet<usize> = HashSet::new();
    let reach = if kind == Kind::ElasticGrab { radius * 3.0 } else { radius };
    for image in images(b) {
        let centre = image.point(start);
        let mut set = vec![];
        for (i, p) in m.verts.iter().enumerate() {
            if hidden.contains(&(i as u32)) || taken.contains(&i) {
                continue;
            }
            let d = (v3(*p) - centre).length();
            if d >= reach {
                continue;
            }
            let w = match kind {
                Kind::ElasticGrab => {
                    let t = d / (radius * 0.75);
                    (1.0 / (1.0 + t * t * t)) * Falloff::Smooth.weight(d, reach).sqrt()
                }
                Kind::Pose => {
                    if d < radius * 0.5 {
                        1.0
                    } else {
                        Falloff::Smooth.weight(d - radius * 0.5, radius * 0.5)
                    }
                }
                _ => b.falloff.weight(d, radius),
            } * (1.0 - mask[i]);
            if w <= 0.0001 {
                continue;
            }
            set.push((i, w));
            base.insert(i, v3(*p));
            taken.insert(i);
        }
        if set.is_empty() {
            continue;
        }
        let normal = set.iter().fold(Vec3::ZERO, |a, (i, w)| a + normals[*i] * *w).normalize_or_zero();
        let pivot = if kind == Kind::Pose {
            let rim: Vec<Vec3> = m
                .verts
                .iter()
                .map(|p| v3(*p))
                .filter(|p| {
                    let d = p.distance(centre);
                    d >= radius * 0.9 && d < radius * 1.3
                })
                .collect();
            if rim.is_empty() { centre - normal * radius } else { rim.iter().sum::<Vec3>() / rim.len() as f32 }
        } else {
            centre
        };
        held.push(Held { image, set, centre, normal, pivot });
    }
    Drag { held, base, kind, radius }
}

pub fn grab_apply(m: &mut EMesh, drag: &Drag, start: Vec3, delta: Vec3) {
    for h in &drag.held {
        let moved = h.image.point(delta);
        for &(i, w) in &h.set {
            let Some(&from) = drag.base.get(&i) else { continue };
            let to = match drag.kind {
                Kind::Thumb => {
                    let slide = moved - h.normal * moved.dot(h.normal);
                    from + slide * w
                }
                Kind::Rotate => {
                    let angle = delta.length() / drag.radius.max(1e-6) * if delta.dot(Vec3::new(1.0, 0.0, 1.0)) < 0.0 { -1.0 } else { 1.0 };
                    let turned =
                        Quat::from_axis_angle(if h.normal == Vec3::ZERO { Vec3::Y } else { h.normal }, angle * w) * (from - h.centre);
                    h.centre + turned
                }
                Kind::Pose => {
                    let (a, b) = ((h.centre - h.pivot).normalize_or_zero(), (h.centre + moved - h.pivot).normalize_or_zero());
                    if a == Vec3::ZERO || b == Vec3::ZERO {
                        from
                    } else {
                        let turn = Quat::IDENTITY.slerp(Quat::from_rotation_arc(a, b), w);
                        h.pivot + turn * (from - h.pivot)
                    }
                }
                _ => from + moved * w,
            };
            let _ = start;
            if to.is_finite() {
                m.verts[i] = to.to_array();
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Smooth,
    Inflate,
    Deflate,
    Random,
    Sharpen,
    Relax,
}
pub const FILTERS: [(Filter, &str); 6] = [
    (Filter::Smooth, "Smooth"),
    (Filter::Inflate, "Inflate"),
    (Filter::Deflate, "Deflate"),
    (Filter::Random, "Roughen"),
    (Filter::Sharpen, "Sharpen"),
    (Filter::Relax, "Relax"),
];

pub fn filter(m: &mut EMesh, what: Filter, strength: f32, seed: u32) {
    let normals = vertex_normals(m);
    let mask = mask_of(m);
    let links = emesh::vert_links(m);
    let old: Vec<Vec3> = m.verts.iter().map(|p| v3(*p)).collect();
    let step = {
        let edges = m.all_edges();
        if edges.is_empty() {
            0.01
        } else {
            edges.iter().map(|e| old[e.0 as usize].distance(old[e.1 as usize])).sum::<f32>() / edges.len() as f32
        }
    };
    for (i, p) in m.verts.iter_mut().enumerate() {
        let w = (1.0 - mask[i]) * strength;
        if w == 0.0 || links[i].is_empty() {
            continue;
        }
        let mean = links[i].iter().map(|&j| old[j as usize]).sum::<Vec3>() / links[i].len() as f32;
        let to = mean - old[i];
        let q = match what {
            Filter::Smooth => old[i] + to * w.clamp(0.0, 1.0),
            Filter::Sharpen => old[i] - to * w.clamp(0.0, 1.0) * 0.5,
            Filter::Relax => old[i] + (to - normals[i] * to.dot(normals[i])) * w.clamp(0.0, 1.0),
            Filter::Inflate => old[i] + normals[i] * step * w * 0.4,
            Filter::Deflate => old[i] - normals[i] * step * w * 0.4,
            Filter::Random => old[i] + normals[i] * (super::meshplus::noise(seed, i as u32, 21) - 0.5) * step * w,
        };
        *p = q.to_array();
    }
}

pub fn refine(m: &mut EMesh, centre: Vec3, radius: f32, detail: f32) -> usize {
    let detail = detail.max(1e-4);
    let mut made = 0;
    for _ in 0..12 {
        if m.verts.len() > 600_000 {
            break;
        }
        let near = |m: &EMesh, f: &emesh::Face| {
            let c = m.face_center(f);
            let reach = f.v.iter().map(|&v| v3(m.verts[v as usize]).distance(c)).fold(0.0, f32::max);
            c.distance(centre) < radius + reach
        };
        let wanted: HashSet<usize> = (0..m.faces.len()).filter(|&i| near(m, &m.faces[i])).collect();
        if wanted.is_empty() {
            break;
        }
        if wanted.iter().any(|&i| m.faces[i].v.len() > 3) {
            super::meshtools::triangulate(m, &wanted);
            continue;
        }
        let mut long: Vec<(f32, Edge)> = wanted
            .iter()
            .flat_map(|&i| {
                let f = &m.faces[i];
                (0..f.v.len()).map(|k| emesh::edge_key(f.v[k], f.v[(k + 1) % f.v.len()])).collect::<Vec<_>>()
            })
            .map(|e| (v3(m.verts[e.0 as usize]).distance(v3(m.verts[e.1 as usize])), e))
            .filter(|(l, _)| *l > detail * 1.33)
            .collect();
        long.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        long.dedup_by_key(|x| x.1);
        if long.is_empty() {
            break;
        }
        let mut sides: HashMap<Edge, Vec<usize>> = HashMap::new();
        for (i, f) in m.faces.iter().enumerate() {
            for k in 0..f.v.len() {
                sides.entry(emesh::edge_key(f.v[k], f.v[(k + 1) % f.v.len()])).or_default().push(i);
            }
        }
        let mut busy: HashSet<usize> = HashSet::new();
        for (_, e) in long {
            let Some(list) = sides.get(&e) else { continue };
            if list.iter().any(|f| busy.contains(f) || m.faces[*f].v.len() != 3) {
                continue;
            }
            let p = v3(m.verts[e.0 as usize]).lerp(v3(m.verts[e.1 as usize]), 0.5);
            m.verts.push(p.to_array());
            let mid = m.verts.len() as u32 - 1;
            m.split_marked(e.0, e.1, &[mid]);
            for &fi in list {
                let f = m.faces[fi].clone();
                let Some(k) = (0..3).find(|&k| emesh::edge_key(f.v[k], f.v[(k + 1) % 3]) == e) else { continue };
                let (i, j, o) = (k, (k + 1) % 3, (k + 2) % 3);
                let uv = [(f.uv[i][0] + f.uv[j][0]) * 0.5, (f.uv[i][1] + f.uv[j][1]) * 0.5];
                let colour = f.c.as_ref().map(|c| [0, 1, 2].map(|x| (c[i][x] + c[j][x]) * 0.5));
                let part = |ids: [Option<usize>; 3]| {
                    let mut t = f.clone();
                    t.v = ids.iter().map(|x| x.map_or(mid, |x| f.v[x])).collect();
                    t.uv = ids.iter().map(|x| x.map_or(uv, |x| f.uv[x])).collect();
                    t.c = f.c.as_ref().map(|c| ids.iter().map(|x| x.map_or(colour.unwrap_or([1.0; 3]), |x| c[x])).collect());
                    t
                };
                m.faces[fi] = part([Some(i), None, Some(o)]);
                m.faces.push(part([None, Some(j), Some(o)]));
                busy.insert(fi);
            }
            made += 1;
        }
    }
    made
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/sculptmesh/tests.rs"]
mod tests;
