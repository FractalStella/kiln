use super::{Cam, Rooms};
use crate::{
    modules::{Level, notify},
    theme,
};
use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Stroke, pos2, vec2};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

pub(super) const PURPOSES: [(&str, [u8; 3]); 8] = [
    ("Room", [130, 150, 170]),
    ("Start", [110, 190, 100]),
    ("Exit", [230, 190, 80]),
    ("Combat", [214, 96, 80]),
    ("Puzzle", [150, 120, 220]),
    ("Story", [90, 160, 230]),
    ("Reward", [230, 150, 70]),
    ("Hub", [80, 180, 170]),
];
pub(super) const TEXTURES: [&str; 5] = ["Grid", "Checker", "Bricks", "Stripes", "Flat"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Area {
    pub id: u32,
    pub name: String,
    pub points: Vec<[f32; 2]>,
    pub purpose: u8,
    pub texture: u8,
    pub height: f32,
    pub notes: String,
    pub gives: String,
    pub beats: Vec<(bool, String)>,
}
impl Default for Area {
    fn default() -> Self {
        Area {
            id: 0,
            name: "Room".into(),
            points: vec![],
            purpose: 0,
            texture: 0,
            height: 2.8,
            notes: String::new(),
            gives: String::new(),
            beats: vec![],
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Opening {
    pub id: u32,
    pub area: u32,
    pub edge: usize,
    pub t: f32,
    pub width: f32,
    pub window: bool,
    pub needs: String,
}
impl Default for Opening {
    fn default() -> Self {
        Opening { id: 0, area: 0, edge: 0, t: 0.5, width: 1.0, window: false, needs: String::new() }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Block {
    pub id: u32,
    pub label: String,
    pub min: [f32; 2],
    pub size: [f32; 2],
    pub base: f32,
    pub height: f32,
    pub texture: u8,
    pub color: [u8; 3],
}
impl Default for Block {
    fn default() -> Self {
        Block { id: 0, label: "Block".into(), min: [0.0; 2], size: [1.0; 2], base: 0.0, height: 1.0, texture: 0, color: [232, 140, 70] }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(super) struct Link {
    pub id: u32,
    pub from: u32,
    pub to: u32,
    pub label: String,
    pub needs: String,
    pub one_way: bool,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(super) struct Plan {
    pub areas: Vec<Area>,
    pub openings: Vec<Opening>,
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
    pub next: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pick {
    Area(u32),
    Opening(u32),
    Block(u32),
    Link(u32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tool {
    Select,
    Rect,
    Shape,
    Door,
    Window,
    Block,
    Link,
}
#[derive(Clone, PartialEq)]
enum Held {
    Rect(Vec2),
    Block(Vec2),
    Move(Pick, Vec2, Vec<[f32; 2]>),
    Corner(u32, usize),
    Wall(u32, usize, Vec2, [f32; 2], [f32; 2]),
    Size(u32),
    Link(u32),
    Pan,
}

pub(super) struct PlanUi {
    pub tool: Tool,
    pub pick: Option<Pick>,
    held: Option<Held>,
    pub draft: Vec<[f32; 2]>,
    pub zoom: f32,
    pub pan: Vec2,
    pub three_d: bool,
    pub snap: f32,
    orbit: [f32; 3],
    tex: Option<(egui::TextureHandle, u64)>,
    beat: String,
}
impl Default for PlanUi {
    fn default() -> Self {
        PlanUi {
            tool: Tool::Select,
            pick: None,
            held: None,
            draft: vec![],
            zoom: 48.0,
            pan: Vec2::new(-2.0, -2.0),
            three_d: false,
            snap: 0.25,
            orbit: [35.0, 48.0, 1.0],
            tex: None,
            beat: String::new(),
        }
    }
}

fn v(p: [f32; 2]) -> Vec2 {
    Vec2::from(p)
}
pub(super) fn surface(points: &[[f32; 2]]) -> f32 {
    (0..points.len()).map(|i| v(points[i]).perp_dot(v(points[(i + 1) % points.len()]))).sum::<f32>().abs() * 0.5
}
pub(super) fn contains(points: &[[f32; 2]], q: Vec2) -> bool {
    crate::geom::inside_polygon(q.to_array(), points.iter().copied())
}
fn along(a: Vec2, b: Vec2, q: Vec2) -> (f32, f32) {
    crate::geom::nearest_on_segment(q.to_array(), a.to_array(), b.to_array())
}
pub(super) fn centre(points: &[[f32; 2]]) -> Vec2 {
    points.iter().map(|p| v(*p)).sum::<Vec2>() / points.len().max(1) as f32
}
fn rect_points(a: Vec2, b: Vec2) -> Vec<[f32; 2]> {
    let (lo, hi) = (a.min(b), a.max(b));
    vec![[lo.x, lo.y], [hi.x, lo.y], [hi.x, hi.y], [lo.x, hi.y]]
}
pub(super) fn l_shape(at: Vec2) -> Vec<[f32; 2]> {
    [[0.0, 0.0], [6.0, 0.0], [6.0, 3.0], [3.0, 3.0], [3.0, 6.0], [0.0, 6.0]].iter().map(|p: &[f32; 2]| [p[0] + at.x, p[1] + at.y]).collect()
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.areas.is_empty() && self.blocks.is_empty()
    }
    fn fresh_id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
    pub fn area(&self, id: u32) -> Option<&Area> {
        self.areas.iter().find(|a| a.id == id)
    }
    pub fn add_area(&mut self, points: Vec<[f32; 2]>) -> Option<u32> {
        if points.len() < 3 || surface(&points) < 0.2 {
            return None;
        }
        let id = self.fresh_id();
        let first = self.areas.is_empty();
        self.areas.push(Area {
            id,
            name: if first { "Start".into() } else { format!("Room {}", self.areas.len() + 1) },
            purpose: first as u8,
            points,
            ..Area::default()
        });
        Some(id)
    }
    pub fn add_block(&mut self, min: Vec2, size: Vec2) -> u32 {
        let id = self.fresh_id();
        self.blocks.push(Block {
            id,
            label: format!("Block {}", self.blocks.len() + 1),
            min: min.into(),
            size: size.into(),
            ..Block::default()
        });
        id
    }
    pub fn edge(&self, area: u32, edge: usize) -> Option<(Vec2, Vec2)> {
        let a = self.area(area)?;
        let n = a.points.len();
        (edge < n).then(|| (v(a.points[edge]), v(a.points[(edge + 1) % n])))
    }
    pub fn opening_ends(&self, o: &Opening) -> Option<(Vec2, Vec2)> {
        let (a, b) = self.edge(o.area, o.edge)?;
        let len = a.distance(b);
        if len < 0.05 {
            return None;
        }
        let half = (o.width.min(len) * 0.5) / len;
        let t = o.t.clamp(half, 1.0 - half);
        Some((a.lerp(b, t - half), a.lerp(b, t + half)))
    }
    pub fn nearest_wall(&self, q: Vec2, within: f32) -> Option<(u32, usize, f32)> {
        self.areas
            .iter()
            .flat_map(|a| {
                (0..a.points.len()).map(move |i| {
                    let (t, d) = along(v(a.points[i]), v(a.points[(i + 1) % a.points.len()]), q);
                    (a.id, i, t, d)
                })
            })
            .filter(|x| x.3 <= within)
            .min_by(|a, b| a.3.total_cmp(&b.3))
            .map(|x| (x.0, x.1, x.2))
    }
    pub fn add_opening(&mut self, at: Vec2, window: bool, within: f32) -> Option<u32> {
        let (area, edge, t) = self.nearest_wall(at, within)?;
        let id = self.fresh_id();
        self.openings.push(Opening { id, area, edge, t, window, width: if window { 1.2 } else { 1.0 }, needs: String::new() });
        Some(id)
    }
    pub fn other_side(&self, o: &Opening) -> Option<u32> {
        let (a, b) = self.opening_ends(o)?;
        let mid = (a + b) * 0.5;
        self.areas
            .iter()
            .filter(|r| r.id != o.area)
            .find(|r| (0..r.points.len()).any(|i| along(v(r.points[i]), v(r.points[(i + 1) % r.points.len()]), mid).1 < 0.08))
            .map(|r| r.id)
    }
    pub fn cuts(&self, a: Vec2, b: Vec2) -> Vec<(f32, f32, bool)> {
        let len = a.distance(b);
        if len < 0.05 {
            return vec![];
        }
        let mut out: Vec<(f32, f32, bool)> = self
            .openings
            .iter()
            .filter_map(|o| {
                let (p, q) = self.opening_ends(o)?;
                let (tp, dp) = along(a, b, p);
                let (tq, dq) = along(a, b, q);
                let (mp, md) = along(a, b, (p + q) * 0.5);
                let _ = mp;
                (md < 0.08 && dp < 0.6 && dq < 0.6 && (tq - tp).abs() * len > 0.05).then(|| (tp.min(tq), tp.max(tq), o.window))
            })
            .collect();
        out.sort_by(|x, y| x.0.total_cmp(&y.0));
        out
    }
    pub fn ways(&self) -> Vec<(u32, u32, String, bool)> {
        let doors = self
            .openings
            .iter()
            .filter(|o| !o.window)
            .filter_map(|o| Some((o.area, self.other_side(o)?, o.needs.trim().to_lowercase(), false)));
        doors.chain(self.links.iter().map(|l| (l.from, l.to, l.needs.trim().to_lowercase(), l.one_way))).collect()
    }
    pub fn walk(&self) -> (Vec<u32>, Vec<String>) {
        let starts: Vec<u32> = self.areas.iter().filter(|a| a.purpose == 1).map(|a| a.id).collect();
        if starts.is_empty() {
            return (vec![], if self.areas.is_empty() { vec![] } else { vec!["No room is marked as Start".into()] });
        }
        let ways = self.ways();
        let mut order: Vec<u32> = vec![];
        let mut have: BTreeSet<String> = BTreeSet::new();
        let items = |a: &Area| -> Vec<String> { a.gives.split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect() };
        let mut seen: HashSet<u32> = HashSet::new();
        for s in &starts {
            if seen.insert(*s) {
                order.push(*s);
                if let Some(a) = self.area(*s) {
                    have.extend(items(a));
                }
            }
        }
        loop {
            let next = ways.iter().find_map(|(a, b, needs, one_way)| {
                if !needs.is_empty() && !have.contains(needs) {
                    return None;
                }
                if seen.contains(a) && !seen.contains(b) {
                    Some(*b)
                } else if !one_way && seen.contains(b) && !seen.contains(a) {
                    Some(*a)
                } else {
                    None
                }
            });
            let Some(n) = next else { break };
            seen.insert(n);
            order.push(n);
            if let Some(a) = self.area(n) {
                have.extend(items(a));
            }
        }
        let mut problems = vec![];
        for a in &self.areas {
            if !seen.contains(&a.id) {
                let locked: Vec<&str> = ways
                    .iter()
                    .filter(|w| (w.0 == a.id && !w.3) || w.1 == a.id)
                    .filter(|w| !w.2.is_empty() && !have.contains(&w.2))
                    .map(|w| w.2.as_str())
                    .collect();
                problems.push(if locked.is_empty() {
                    format!("{} cannot be reached from the start", a.name)
                } else {
                    format!("{} is locked: the player cannot get “{}” first", a.name, locked.join("”, “"))
                });
            }
        }
        if self.areas.iter().any(|a| a.purpose == 2) && !self.areas.iter().any(|a| a.purpose == 2 && seen.contains(&a.id)) {
            problems.push("No Exit can be reached".into());
        }
        (order, problems)
    }
    pub fn remove(&mut self, pick: Pick) {
        match pick {
            Pick::Area(id) => {
                self.areas.retain(|a| a.id != id);
                self.openings.retain(|o| o.area != id);
                self.links.retain(|l| l.from != id && l.to != id);
            }
            Pick::Opening(id) => self.openings.retain(|o| o.id != id),
            Pick::Block(id) => self.blocks.retain(|b| b.id != id),
            Pick::Link(id) => self.links.retain(|l| l.id != id),
        }
    }
    pub fn duplicate(&mut self, pick: Pick) -> Option<Pick> {
        match pick {
            Pick::Area(id) => {
                let mut a = self.area(id)?.clone();
                a.id = self.fresh_id();
                a.name = format!("{} copy", a.name);
                for p in &mut a.points {
                    p[0] += 1.0;
                    p[1] += 1.0;
                }
                let new = a.id;
                self.areas.push(a);
                Some(Pick::Area(new))
            }
            Pick::Block(id) => {
                let mut b = self.blocks.iter().find(|b| b.id == id)?.clone();
                b.id = self.fresh_id();
                b.min = [b.min[0] + 0.5, b.min[1] + 0.5];
                let new = b.id;
                self.blocks.push(b);
                Some(Pick::Block(new))
            }
            _ => None,
        }
    }
    pub fn add_corner(&mut self, area: u32, edge: usize) {
        let n = match self.area(area) {
            Some(a) if edge < a.points.len() => a.points.len(),
            _ => return,
        };
        for o in self.openings.iter_mut().filter(|o| o.area == area && o.edge > edge) {
            o.edge += 1;
        }
        for o in self.openings.iter_mut().filter(|o| o.area == area && o.edge == edge) {
            if o.t > 0.5 {
                o.edge += 1;
                o.t = (o.t - 0.5) * 2.0;
            } else {
                o.t *= 2.0;
            }
        }
        if let Some(a) = self.areas.iter_mut().find(|a| a.id == area) {
            let mid = (v(a.points[edge]) + v(a.points[(edge + 1) % n])) * 0.5;
            a.points.insert(edge + 1, mid.into());
        }
    }

    pub fn solids(&self) -> Vec<([Vec3; 3], [u8; 3], u8)> {
        let mut out = vec![];
        let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: [u8; 3], tex: u8| {
            out.push(([a, b, c], col, tex));
            out.push(([a, c, d], col, tex));
        };
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let mut walls: Vec<(Vec2, Vec2)> = vec![];
        for area in &self.areas {
            let flat: Vec<Vec2> = area.points.iter().map(|p| v(*p)).collect();
            let col = PURPOSES[area.purpose as usize % PURPOSES.len()].1;
            for t in crate::gfx::scene3d::shapes::triangulate(&flat) {
                quad(at(flat[t[0]], 0.0), at(flat[t[1]], 0.0), at(flat[t[2]], 0.0), at(flat[t[2]], 0.0), col, area.texture);
            }
            for i in 0..flat.len() {
                let (a, b) = (flat[i], flat[(i + 1) % flat.len()]);
                if walls
                    .iter()
                    .any(|(p, q)| (p.distance(a) < 0.05 && q.distance(b) < 0.05) || (p.distance(b) < 0.05 && q.distance(a) < 0.05))
                {
                    continue;
                }
                walls.push((a, b));
                let h = area.height.max(0.1);
                let mut from = 0.0f32;
                let mut piece = |t0: f32, t1: f32, y0: f32, y1: f32| {
                    if t1 - t0 > 1e-3 && y1 - y0 > 1e-3 {
                        quad(
                            at(a.lerp(b, t0), y0),
                            at(a.lerp(b, t1), y0),
                            at(a.lerp(b, t1), y1),
                            at(a.lerp(b, t0), y1),
                            [188, 188, 192],
                            area.texture,
                        );
                    }
                };
                for (t0, t1, window) in self.cuts(a, b) {
                    let t0 = t0.max(from);
                    piece(from, t0, 0.0, h);
                    if window {
                        piece(t0, t1, 0.0, 0.9f32.min(h));
                    }
                    piece(t0, t1, 2.1f32.min(h), h);
                    from = from.max(t1);
                }
                piece(from, 1.0, 0.0, h);
            }
        }
        for k in &self.blocks {
            let (lo, hi) = (v(k.min), v(k.min) + v(k.size));
            let (y0, y1) = (k.base, k.base + k.height.max(0.02));
            let c = [vec2g(lo.x, lo.y), vec2g(hi.x, lo.y), vec2g(hi.x, hi.y), vec2g(lo.x, hi.y)];
            quad(at(c[0], y1), at(c[1], y1), at(c[2], y1), at(c[3], y1), k.color, k.texture);
            quad(at(c[0], y0), at(c[3], y0), at(c[2], y0), at(c[1], y0), k.color, k.texture);
            for i in 0..4 {
                quad(at(c[i], y0), at(c[(i + 1) % 4], y0), at(c[(i + 1) % 4], y1), at(c[i], y1), k.color, k.texture);
            }
        }
        out
    }
    pub fn obj(&self) -> String {
        let mut s = String::from("o blockout\n");
        let mut n = 1;
        for (t, _, _) in self.solids() {
            if (t[1] - t[0]).cross(t[2] - t[0]).length() < 1e-6 {
                continue;
            }
            for p in t {
                s += &format!("v {:.4} {:.4} {:.4}\n", p.x, p.y, p.z);
            }
            s += &format!("f {} {} {}\n", n, n + 1, n + 2);
            n += 3;
        }
        s
    }
    pub fn svg(&self) -> String {
        let all: Vec<Vec2> = self
            .areas
            .iter()
            .flat_map(|a| a.points.iter().map(|p| v(*p)))
            .chain(self.blocks.iter().flat_map(|b| [v(b.min), v(b.min) + v(b.size)]))
            .collect();
        if all.is_empty() {
            return "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>".into();
        }
        let lo = all.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p)) - Vec2::splat(1.0);
        let hi = all.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p)) + Vec2::splat(1.0);
        let k = 60.0;
        let size = (hi - lo) * k;
        let at = |p: Vec2| (p - lo) * k;
        let clean = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" font-family=\"sans-serif\" text-anchor=\"middle\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n",
            size.x, size.y
        );
        for a in &self.areas {
            let c = PURPOSES[a.purpose as usize % PURPOSES.len()].1;
            let pts: Vec<String> = a
                .points
                .iter()
                .map(|p| {
                    let q = at(v(*p));
                    format!("{:.1},{:.1}", q.x, q.y)
                })
                .collect();
            s += &format!(
                "<polygon points=\"{}\" fill=\"rgb({},{},{})\" fill-opacity=\"0.25\" stroke=\"#222\" stroke-width=\"6\"/>\n",
                pts.join(" "),
                c[0],
                c[1],
                c[2]
            );
        }
        for o in &self.openings {
            if let Some((a, b)) = self.opening_ends(o) {
                let (p, q) = (at(a), at(b));
                s += &format!(
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"8\"/>\n",
                    p.x,
                    p.y,
                    q.x,
                    q.y,
                    if o.window {
                        "#6fb7e8"
                    } else if o.needs.trim().is_empty() {
                        "#ffffff"
                    } else {
                        "#d6483c"
                    }
                );
            }
        }
        for b in &self.blocks {
            let q = at(v(b.min));
            s += &format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"rgb({},{},{})\" fill-opacity=\"0.7\" stroke=\"#222\"/>\n<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"13\">{}</text>\n",
                q.x,
                q.y,
                b.size[0] * k,
                b.size[1] * k,
                b.color[0],
                b.color[1],
                b.color[2],
                q.x + b.size[0] * k * 0.5,
                q.y + b.size[1] * k * 0.5 + 5.0,
                clean(&b.label)
            );
        }
        for l in &self.links {
            if let (Some(a), Some(b)) = (self.area(l.from), self.area(l.to)) {
                let (p, q) = (at(centre(&a.points)), at(centre(&b.points)));
                s += &format!(
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#c8641e\" stroke-width=\"3\" stroke-dasharray=\"8 6\"/>\n<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" fill=\"#c8641e\">{}</text>\n",
                    p.x,
                    p.y,
                    q.x,
                    q.y,
                    (p.x + q.x) * 0.5,
                    (p.y + q.y) * 0.5 - 6.0,
                    clean(&l.label)
                );
            }
        }
        for a in &self.areas {
            let q = at(centre(&a.points));
            s += &format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"18\" font-weight=\"bold\">{}</text>\n<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"13\" fill=\"#555\">{:.1} m²</text>\n",
                q.x,
                q.y,
                clean(&a.name),
                q.x,
                q.y + 18.0,
                surface(&a.points)
            );
        }
        s + "</svg>\n"
    }
}
fn vec2g(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

pub(super) fn picture(plan: &Plan, orbit: [f32; 3], w: usize, h: usize) -> Vec<u8> {
    let solids = plan.solids();
    let mut px = vec![0u8; w * h * 4];
    for c in px.chunks_exact_mut(4) {
        c.copy_from_slice(&[26, 21, 20, 255]);
    }
    if solids.is_empty() {
        return px;
    }
    let (lo, hi) = solids.iter().flat_map(|s| s.0).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |m, p| (m.0.min(p), m.1.max(p)));
    let mid = (lo + hi) * 0.5;
    let radius = (hi - lo).length().max(3.0) * 0.5;
    let cam = Cam::orbit(mid, orbit[0], orbit[1].clamp(8.0, 89.0), radius * 2.6 * orbit[2].clamp(0.25, 4.0), 45.0, true);
    let aspect = w as f32 / h as f32;
    let mut depth = vec![f32::MAX; w * h];
    let sun = Vec3::new(0.4, 0.8, -0.45).normalize();
    for (tri, col, tex) in &solids {
        let view = tri.map(|p| cam.view(p));
        if view.iter().any(|p| p.z < 0.05) {
            continue;
        }
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
        if n == Vec3::ZERO {
            continue;
        }
        let n = if n.dot(cam.eye - tri[0]) < 0.0 { -n } else { n };
        let light = 0.5 + 0.5 * n.dot(sun).max(0.0) + 0.08 * n.y.abs();
        let s = view.map(|p| vec2g((p.x / p.z * cam.f / aspect * 0.5 + 0.5) * w as f32, (0.5 - p.y / p.z * cam.f * 0.5) * h as f32));
        let iz = view.map(|p| 1.0 / p.z);
        let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let x0 = s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let x1 = (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(w);
        let y0 = s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let y1 = (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(h);
        for y in y0..y1 {
            for x in x0..x1 {
                let q = vec2g(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area;
                let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = 1.0 / (w0 * iz[0] + w1 * iz[1] + w2 * iz[2]);
                let i = y * w + x;
                if z >= depth[i] {
                    continue;
                }
                depth[i] = z;
                let p = (tri[0] * (w0 * iz[0]) + tri[1] * (w1 * iz[1]) + tri[2] * (w2 * iz[2])) * z;
                let (a, b) = if n.y.abs() > 0.7 {
                    (p.x, p.z)
                } else if n.x.abs() > n.z.abs() {
                    (p.z, p.y)
                } else {
                    (p.x, p.y)
                };
                let k = light * proto(*tex, a, b);
                px[i * 4..i * 4 + 3].copy_from_slice(&col.map(|c| (c as f32 * k).clamp(0.0, 255.0) as u8));
            }
        }
    }
    px
}
pub(super) fn proto(texture: u8, a: f32, b: f32) -> f32 {
    let near = |x: f32, step: f32, width: f32| {
        let r = x / step;
        (r - r.round()).abs() * step < width
    };
    match texture {
        0 => {
            if near(a, 1.0, 0.02) || near(b, 1.0, 0.02) {
                0.6
            } else if near(a, 0.25, 0.007) || near(b, 0.25, 0.007) {
                0.85
            } else {
                1.0
            }
        }
        1 => {
            if ((a * 2.0).floor() as i32 + (b * 2.0).floor() as i32).rem_euclid(2) == 0 {
                1.0
            } else {
                0.74
            }
        }
        2 => {
            let row = (b / 0.25).floor();
            if near(b, 0.25, 0.012) || near(a + if row as i32 % 2 == 0 { 0.0 } else { 0.25 }, 0.5, 0.012) { 0.64 } else { 1.0 }
        }
        3 => {
            if ((a + b) * 3.0).floor().rem_euclid(2.0) < 1.0 {
                1.0
            } else {
                0.78
            }
        }
        _ => 1.0,
    }
}

impl Rooms {
    pub(super) fn plan_mode(&mut self, ui: &mut egui::Ui) {
        crate::ui::dock::side_panel("plan_tools", crate::ui::dock::Edge::Left, crate::theme::size::DOCK_NARROW).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.plan_tools(ui));
                })
            },
        );
        crate::ui::dock::side_panel("plan_props", crate::ui::dock::Edge::Right, crate::theme::size::DOCK_MEDIUM).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.plan_inspector(ui));
                })
            },
        );
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BACKGROUND))
            .show(ui, |ui| if self.pu.three_d { self.plan_orbit(ui) } else { self.plan_canvas(ui) });
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        if !typing {
            let (del, dup, esc, enter, keys) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                    i.modifiers.command && i.key_pressed(egui::Key::D),
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                    [egui::Key::V, egui::Key::R, egui::Key::P, egui::Key::D, egui::Key::W, egui::Key::B, egui::Key::L]
                        .map(|k| !i.modifiers.command && i.key_pressed(k)),
                )
            });
            for (k, tool) in
                [Tool::Select, Tool::Rect, Tool::Shape, Tool::Door, Tool::Window, Tool::Block, Tool::Link].into_iter().enumerate()
            {
                if keys[k] {
                    self.pu.tool = tool;
                    self.pu.draft.clear();
                }
            }
            if del {
                if self.pu.draft.pop().is_none()
                    && let Some(p) = self.pu.pick.take()
                {
                    self.doc.plan.remove(p);
                }
            }
            if dup
                && let Some(p) = self.pu.pick
                && let Some(n) = self.doc.plan.duplicate(p)
            {
                self.pu.pick = Some(n);
            }
            if esc {
                if self.pu.draft.is_empty() {
                    self.pu.pick = None;
                    self.pu.tool = Tool::Select;
                } else {
                    self.pu.draft.clear();
                }
            }
            if enter {
                self.close_draft();
            }
        }
    }
    fn close_draft(&mut self) {
        let points = std::mem::take(&mut self.pu.draft);
        if let Some(id) = self.doc.plan.add_area(points) {
            self.pu.pick = Some(Pick::Area(id));
            self.pu.tool = Tool::Select;
        }
    }
    fn plan_tools(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Draw");
        for (tool, name, key, tip) in [
            (Tool::Select, "Select and move", "V", "Drag rooms, corners, walls, doors and blocks"),
            (Tool::Rect, "Square room", "R", "Drag out a rectangular room"),
            (Tool::Shape, "Any shape", "P", "Click corner by corner; click the first corner or press Enter to finish"),
            (Tool::Door, "Door", "D", "Click on a wall. A door on a shared wall joins the two rooms"),
            (Tool::Window, "Window", "W", "Click on a wall"),
            (Tool::Block, "Blockout box", "B", "Drag out a labelled box: furniture, cover, platforms, stairs-to-be"),
            (Tool::Link, "Connect rooms", "L", "Drag from one room to another: stairs, teleports, story order"),
        ] {
            if ui
                .add(
                    crate::theme::kit::Button::selectable(self.pu.tool == tool, format!("{name}   ({key})"))
                        .min_size(egui::vec2(ui.available_width(), 0.0)),
                )
                .on_hover_text(tip)
                .clicked()
            {
                self.pu.tool = tool;
                self.pu.draft.clear();
                self.pu.three_d = false;
            }
        }
        theme::section(ui, "Ready-made shapes");
        ui.horizontal_wrapped(|ui| {
            for (name, w, d) in [
                ("Small 3×3", 3.0, 3.0),
                ("Medium 5×4", 5.0, 4.0),
                ("Hall 12×8", 12.0, 8.0),
                ("Corridor 8×2", 8.0, 2.0),
                ("L-shape", 0.0, 0.0),
            ] {
                if crate::theme::btn_any(ui, name).on_hover_text("Adds it next to what you have; drag it into place").clicked() {
                    let right = self.doc.plan.areas.iter().flat_map(|a| a.points.iter().map(|p| p[0])).fold(0.0f32, f32::max);
                    let at = Vec2::new(if self.doc.plan.areas.is_empty() { 0.0 } else { right }, 0.0);
                    let points = if w > 0.0 { rect_points(at, at + Vec2::new(w, d)) } else { l_shape(at) };
                    if let Some(id) = self.doc.plan.add_area(points) {
                        self.pu.pick = Some(Pick::Area(id));
                        self.pu.tool = Tool::Select;
                    }
                }
            }
        });
        theme::section(ui, "Rooms");
        let (order, problems) = self.doc.plan.walk();
        if self.doc.plan.areas.is_empty() {
            ui.label(egui::RichText::new("None yet").color(theme::TEXT_MUTED));
        }
        let listed: Vec<u32> =
            order.iter().copied().chain(self.doc.plan.areas.iter().map(|a| a.id).filter(|id| !order.contains(id))).collect();
        for id in listed {
            if let Some(a) = self.doc.plan.area(id) {
                let step = order.iter().position(|x| *x == id).map_or("–".to_string(), |k| (k + 1).to_string());
                if ui
                    .add(
                        crate::theme::kit::Button::selectable(
                            self.pu.pick == Some(Pick::Area(id)),
                            format!("{step}.  {}  ·  {}", a.name, PURPOSES[a.purpose as usize % PURPOSES.len()].0),
                        )
                        .truncate(),
                    )
                    .on_hover_text("The number is the order a player can reach it")
                    .clicked()
                {
                    self.pu.pick = Some(Pick::Area(id));
                }
            }
        }
        if !self.doc.plan.areas.is_empty() {
            theme::section(ui, "Level check");
            if problems.is_empty() {
                ui.label(egui::RichText::new("Every room can be reached").color(theme::SUCCESS));
            }
            for p in problems {
                ui.add(egui::Label::new(egui::RichText::new(p).color(theme::DANGER)).wrap());
            }
        }
    }
    fn plan_inspector(&mut self, ui: &mut egui::Ui) {
        let names: Vec<(u32, String)> = self.doc.plan.areas.iter().map(|a| (a.id, a.name.clone())).collect();
        let name_of = |id: u32| names.iter().find(|n| n.0 == id).map_or_else(|| "?".to_string(), |n| n.1.clone());
        let Some(pick) = self.pu.pick else {
            ui.label(egui::RichText::new("Nothing picked").size(crate::theme::text::HEADING).color(theme::TEXT));
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Select a room, door or box. The level check uses room contents and door locks.")
                        .color(theme::TEXT_SECONDARY),
                )
                .wrap(),
            );
            theme::section(ui, "Save");
            if crate::theme::btn(ui, "Floor plan as SVG…").on_hover_text("A drawing with names and sizes, for sharing").clicked() {
                self.save_text("floorplan.svg", "svg", self.doc.plan.svg());
            }
            if crate::theme::btn(ui, "Blockout as OBJ…")
                .on_hover_text("Walls, floors and boxes as a 3D model; open it in Model or Level")
                .clicked()
            {
                self.save_text("blockout.obj", "obj", self.doc.plan.obj());
            }
            return;
        };
        let mut remove = false;
        let mut furnish = None;
        let mut corner = None;
        let field = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
            ui.label(egui::RichText::new(label).color(theme::TEXT_SECONDARY));
            ui.add(crate::theme::kit::TextEdit::singleline(text).desired_width(f32::INFINITY).hint_text(hint));
        };
        let textures = |ui: &mut egui::Ui, value: &mut u8| {
            ui.label(egui::RichText::new("Prototype texture").color(theme::TEXT_SECONDARY));
            ui.horizontal_wrapped(|ui| {
                for (k, t) in TEXTURES.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, value, k as u8, *t);
                }
            });
        };
        let beat = &mut self.pu.beat;
        match pick {
            Pick::Area(id) => {
                let Some(a) = self.doc.plan.areas.iter_mut().find(|a| a.id == id) else {
                    self.pu.pick = None;
                    return;
                };
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut a.name)
                        .id(egui::Id::unique("rooms_name"))
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
                );
                ui.label(
                    egui::RichText::new(format!("{:.1} m²  ·  {} walls", surface(&a.points), a.points.len())).color(theme::TEXT_MUTED),
                );
                ui.label(egui::RichText::new("Purpose").color(theme::TEXT_SECONDARY));
                ui.horizontal_wrapped(|ui| {
                    for (k, p) in PURPOSES.iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, &mut a.purpose, k as u8, p.0);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Wall height");
                    ui.add(theme::drag_value(&mut a.height).range(0.1..=30.0).speed(0.02).suffix(" m"));
                });
                textures(ui, &mut a.texture);
                theme::section(ui, "Level planning");
                field(ui, "The player finds here", &mut a.gives, "red key, lever (separate with commas)");
                ui.label(egui::RichText::new("What happens").color(theme::TEXT_SECONDARY));
                ui.add(
                    crate::theme::kit::TextEdit::multiline(&mut a.notes)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Enemies, dialogue, the idea of the room"),
                );
                ui.label(egui::RichText::new("To build").color(theme::TEXT_SECONDARY));
                let mut drop = None;
                for (k, b) in a.beats.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        crate::theme::kit::checkbox(ui, &mut b.0, "");
                        ui.add(egui::Label::new(&b.1).truncate());
                        if crate::theme::small(ui, "✖").on_hover_text("Remove").clicked() {
                            drop = Some(k);
                        }
                    });
                }
                if let Some(k) = drop {
                    a.beats.remove(k);
                }
                if ui
                    .add(crate::theme::kit::TextEdit::singleline(beat).desired_width(f32::INFINITY).hint_text("Add a step, then Enter"))
                    .lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !beat.trim().is_empty()
                {
                    a.beats.push((false, beat.trim().to_string()));
                    beat.clear();
                }
                theme::section(ui, "Shape");
                ui.horizontal_wrapped(|ui| {
                    for i in 0..a.points.len() {
                        let (p, q) = (v(a.points[i]), v(a.points[(i + 1) % a.points.len()]));
                        if crate::theme::small(ui, format!("Split wall {} ({:.2} m)", i + 1, p.distance(q)))
                            .on_hover_text("Adds a corner in the middle of this wall, to bend it into a new shape")
                            .clicked()
                        {
                            corner = Some(i);
                        }
                    }
                });
                if a.points.len() == 4
                    && crate::theme::btn_any(ui, "Furnish and photograph this room")
                        .on_hover_text("Opens it in Background shot with this size; furniture you already placed there stays")
                        .clicked()
                {
                    let lo = a.points.iter().map(|p| v(*p)).fold(Vec2::splat(f32::MAX), Vec2::min);
                    let hi = a.points.iter().map(|p| v(*p)).fold(Vec2::splat(f32::MIN), Vec2::max);
                    furnish = Some((hi - lo, a.height));
                }
            }
            Pick::Opening(id) => {
                let other = self.doc.plan.openings.iter().find(|o| o.id == id).and_then(|o| self.doc.plan.other_side(o));
                let Some(o) = self.doc.plan.openings.iter_mut().find(|o| o.id == id) else {
                    self.pu.pick = None;
                    return;
                };
                ui.label(egui::RichText::new(if o.window { "Window" } else { "Door" }).size(crate::theme::text::HEADING).strong());
                ui.horizontal(|ui| {
                    ui.label("Width");
                    ui.add(theme::drag_value(&mut o.width).range(0.3..=20.0).speed(0.02).suffix(" m"));
                });
                crate::theme::kit::checkbox(ui, &mut o.window, "It is a window");
                if !o.window {
                    ui.label(
                        egui::RichText::new(match other {
                            Some(b) => format!("Joins {} and {}", name_of(o.area), name_of(b)),
                            None => format!("Leads out of {}. Put it on a wall two rooms share to join them", name_of(o.area)),
                        })
                        .color(theme::TEXT_MUTED),
                    );
                    field(ui, "Locked: needs", &mut o.needs, "empty means open");
                }
            }
            Pick::Block(id) => {
                let Some(b) = self.doc.plan.blocks.iter_mut().find(|b| b.id == id) else {
                    self.pu.pick = None;
                    return;
                };
                field(ui, "Label", &mut b.label, "Crate, bed, ledge…");
                ui.horizontal(|ui| {
                    ui.label("Size");
                    ui.add(theme::drag_value(&mut b.size[0]).range(0.05..=200.0).speed(0.02).suffix(" m"));
                    ui.label("×");
                    ui.add(theme::drag_value(&mut b.size[1]).range(0.05..=200.0).speed(0.02).suffix(" m"));
                });
                ui.horizontal(|ui| {
                    ui.label("Height");
                    ui.add(theme::drag_value(&mut b.height).range(0.02..=50.0).speed(0.02).suffix(" m"));
                    ui.label("Off the floor");
                    ui.add(theme::drag_value(&mut b.base).range(-20.0..=50.0).speed(0.02).suffix(" m"));
                });
                ui.horizontal(|ui| {
                    ui.label("Colour");
                    crate::theme::kit::color_edit_button_srgb(ui, &mut b.color);
                    for c in [[232u8, 140, 70], [90, 160, 230], [110, 190, 100], [214, 96, 80], [170, 170, 176]] {
                        let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(18.0, 18.0), egui::Sense::click(), "Colour swatch");
                        ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
                        if resp.clicked() {
                            b.color = c;
                        }
                    }
                });
                textures(ui, &mut b.texture);
            }
            Pick::Link(id) => {
                let Some(l) = self.doc.plan.links.iter_mut().find(|l| l.id == id) else {
                    self.pu.pick = None;
                    return;
                };
                ui.label(
                    egui::RichText::new(format!("{} → {}", name_of(l.from), name_of(l.to))).size(crate::theme::text::HEADING).strong(),
                );
                field(ui, "Label", &mut l.label, "Stairs, lift, after the boss…");
                field(ui, "Locked: needs", &mut l.needs, "empty means open");
                crate::theme::kit::checkbox(ui, &mut l.one_way, "One way only");
                if crate::theme::btn(ui, "Turn it around").clicked() {
                    std::mem::swap(&mut l.from, &mut l.to);
                }
            }
        }
        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            if matches!(pick, Pick::Area(_) | Pick::Block(_))
                && crate::theme::btn(ui, "Duplicate").on_hover_text("Ctrl+D").clicked()
                && let Some(n) = self.doc.plan.duplicate(pick)
            {
                self.pu.pick = Some(n);
            }
            if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).on_hover_text("Del").clicked() {
                remove = true;
            }
        });
        if let (Some(i), Pick::Area(id)) = (corner, pick) {
            self.doc.plan.add_corner(id, i);
        }
        if remove {
            self.doc.plan.remove(pick);
            self.pu.pick = None;
        }
        if let Some((size, height)) = furnish {
            self.doc.w = size.x.max(1.0);
            self.doc.d = size.y.max(1.0);
            self.doc.h = height.max(2.0);
            let d = self.doc.clone();
            for it in &mut self.doc.items {
                Rooms::snap(&d, it);
            }
            self.doc.mode = 1;
        }
    }
    fn save_text(&mut self, name: &str, ext: &'static str, text: String) {
        let name = name.to_string();
        crate::ui::files::save_bytes(
            move || crate::ui::files::Dialog::new().for_module(Some("rooms")).add_filter(ext.to_uppercase(), &[ext]).set_file_name(name),
            text.into_bytes(),
        );
    }
    fn plan_orbit(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        if resp.dragged() {
            let d = resp.drag_delta();
            self.pu.orbit[0] -= d.x * 0.4;
            self.pu.orbit[1] = (self.pu.orbit[1] + d.y * 0.35).clamp(8.0, 89.0);
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 {
                self.pu.orbit[2] = (self.pu.orbit[2] * (1.0 - s * 0.0015)).clamp(0.25, 4.0);
            }
        }
        let small = if resp.dragged() { 2.0 } else { 1.0 };
        let (w, h) = (((rect.width() / small) as usize).clamp(64, 1200), ((rect.height() / small) as usize).clamp(64, 900));
        let key = {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_string(&self.doc.plan).unwrap_or_default().hash(&mut s);
            (w, h, self.pu.orbit.map(f32::to_bits)).hash(&mut s);
            s.finish()
        };
        if self.pu.tex.as_ref().is_none_or(|t| t.1 != key) {
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &picture(&self.doc.plan, self.pu.orbit, w, h));
            self.pu.tex = Some((ui.ctx().load_texture("plan_3d", img, egui::TextureOptions::LINEAR), key));
        }
        if let Some(t) = &self.pu.tex {
            ui.painter().image(t.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        }
        ui.painter().text(
            rect.left_bottom() + vec2(10.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "Drag to turn, wheel to move closer",
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
        );
    }
    pub(super) fn plan_canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::BACKGROUND);
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        if resp.hovered() {
            let (scroll, at) = ui.input(|i| (i.smooth_scroll_delta.y, i.pointer.hover_pos()));
            if scroll != 0.0
                && let Some(at) = at
            {
                let z0 = self.pu.zoom;
                let z1 = (z0 * (1.0 + scroll * 0.002)).clamp(8.0, 200.0);
                let off = Vec2::new(at.x - rect.left(), at.y - rect.top());
                self.pu.pan += off / z0 - off / z1;
                self.pu.zoom = z1;
            }
        }
        let (zoom, pan) = (self.pu.zoom, self.pu.pan);
        let s = |q: Vec2| pos2(rect.left() + (q.x - pan.x) * zoom, rect.top() + (q.y - pan.y) * zoom);
        let back = |q: Pos2| Vec2::new((q.x - rect.left()) / zoom + pan.x, (q.y - rect.top()) / zoom + pan.y);
        let step = self.pu.snap.max(0.01);
        let snap = |q: Vec2| (q / step).round() * step;
        let every = if zoom < 20.0 { 5.0 } else { 1.0 };
        let mut x = (pan.x / every).floor() * every;
        while s(Vec2::new(x, 0.0)).x < rect.right() {
            p.line_segment(
                [pos2(s(Vec2::new(x, 0.0)).x, rect.top()), pos2(s(Vec2::new(x, 0.0)).x, rect.bottom())],
                Stroke::new(1.0, theme::SEPARATOR.gamma_multiply(if x.rem_euclid(5.0) < 0.5 { 0.9 } else { 0.4 })),
            );
            x += every;
        }
        let mut y = (pan.y / every).floor() * every;
        while s(Vec2::new(0.0, y)).y < rect.bottom() {
            p.line_segment(
                [pos2(rect.left(), s(Vec2::new(0.0, y)).y), pos2(rect.right(), s(Vec2::new(0.0, y)).y)],
                Stroke::new(1.0, theme::SEPARATOR.gamma_multiply(if y.rem_euclid(5.0) < 0.5 { 0.9 } else { 0.4 })),
            );
            y += every;
        }
        let reach = 10.0 / zoom;
        let plan = &self.doc.plan;
        let hit = |q: Vec2| -> Option<Pick> {
            if let Some(o) = plan.openings.iter().rev().find(|o| plan.opening_ends(o).is_some_and(|(a, b)| along(a, b, q).1 < reach)) {
                return Some(Pick::Opening(o.id));
            }
            if let Some(b) = plan.blocks.iter().rev().find(|b| {
                let (lo, hi) = (v(b.min), v(b.min) + v(b.size));
                q.x >= lo.x && q.y >= lo.y && q.x <= hi.x && q.y <= hi.y
            }) {
                return Some(Pick::Block(b.id));
            }
            if let Some(l) = plan.links.iter().find(|l| {
                plan.area(l.from).zip(plan.area(l.to)).is_some_and(|(a, b)| {
                    let (t, d) = along(centre(&a.points), centre(&b.points), q);
                    d < reach && t > 0.2 && t < 0.8
                })
            }) {
                return Some(Pick::Link(l.id));
            }
            plan.areas
                .iter()
                .rev()
                .find(|a| {
                    contains(&a.points, q)
                        || (0..a.points.len()).any(|i| along(v(a.points[i]), v(a.points[(i + 1) % a.points.len()]), q).1 < reach)
                })
                .map(|a| Pick::Area(a.id))
        };
        let room_at = |q: Vec2| plan.areas.iter().rev().find(|a| contains(&a.points, q)).map(|a| a.id);
        let tool = self.pu.tool;
        let corner_hit = |q: Vec2| -> Option<(u32, usize)> {
            let Some(Pick::Area(id)) = self.pu.pick else { return None };
            plan.area(id)?.points.iter().position(|c| v(*c).distance(q) < reach).map(|i| (id, i))
        };
        let wall_hit = |q: Vec2| -> Option<(u32, usize)> {
            let Some(Pick::Area(id)) = self.pu.pick else { return None };
            let a = plan.area(id)?;
            (0..a.points.len()).find(|i| along(v(a.points[*i]), v(a.points[(*i + 1) % a.points.len()]), q).1 < reach).map(|i| (id, i))
        };
        let size_hit = |q: Vec2| -> Option<u32> {
            let Some(Pick::Block(id)) = self.pu.pick else { return None };
            plan.blocks.iter().find(|b| b.id == id && (v(b.min) + v(b.size)).distance(q) < reach).map(|b| b.id)
        };
        let mut start: Option<Held> = None;
        let mut chosen: Option<Option<Pick>> = None;
        if resp.drag_started_by(PointerButton::Middle) || resp.drag_started_by(PointerButton::Secondary) {
            start = Some(Held::Pan);
        } else if resp.drag_started_by(PointerButton::Primary)
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            let q = back(at);
            start = match tool {
                Tool::Rect => Some(Held::Rect(snap(q))),
                Tool::Block => Some(Held::Block(snap(q))),
                Tool::Link => room_at(q).map(Held::Link),
                Tool::Select => {
                    if let Some((id, i)) = corner_hit(q) {
                        Some(Held::Corner(id, i))
                    } else if let Some(id) = size_hit(q) {
                        Some(Held::Size(id))
                    } else if let Some((id, i)) = wall_hit(q) {
                        let (a, b) = plan.edge(id, i).unwrap_or_default();
                        Some(Held::Wall(id, i, q, a.into(), b.into()))
                    } else {
                        match hit(q) {
                            Some(pick) => {
                                chosen = Some(Some(pick));
                                let pts = match pick {
                                    Pick::Area(id) => plan.area(id).map(|a| a.points.clone()).unwrap_or_default(),
                                    Pick::Block(id) => plan.blocks.iter().find(|b| b.id == id).map(|b| vec![b.min]).unwrap_or_default(),
                                    _ => vec![],
                                };
                                Some(Held::Move(pick, q, pts))
                            }
                            None => Some(Held::Pan),
                        }
                    }
                }
                _ => None,
            };
        }
        let clicked_at = resp.clicked().then(|| pointer.map(back)).flatten();
        if start.is_some() {
            self.pu.held = start;
        }
        if let Some(c) = chosen {
            self.pu.pick = c;
        }
        if let Some(q) = clicked_at {
            match tool {
                Tool::Select => {
                    let found = {
                        let plan = &self.doc.plan;
                        plan.openings
                            .iter()
                            .rev()
                            .find(|o| plan.opening_ends(o).is_some_and(|(a, b)| along(a, b, q).1 < reach))
                            .map(|o| Pick::Opening(o.id))
                            .or_else(|| {
                                plan.blocks
                                    .iter()
                                    .rev()
                                    .find(|b| {
                                        q.x >= b.min[0] && q.y >= b.min[1] && q.x <= b.min[0] + b.size[0] && q.y <= b.min[1] + b.size[1]
                                    })
                                    .map(|b| Pick::Block(b.id))
                            })
                            .or_else(|| {
                                plan.links
                                    .iter()
                                    .find(|l| {
                                        plan.area(l.from).zip(plan.area(l.to)).is_some_and(|(a, b)| {
                                            let (t, d) = along(centre(&a.points), centre(&b.points), q);
                                            d < reach && t > 0.2 && t < 0.8
                                        })
                                    })
                                    .map(|l| Pick::Link(l.id))
                            })
                            .or_else(|| plan.areas.iter().rev().find(|a| contains(&a.points, q)).map(|a| Pick::Area(a.id)))
                    };
                    self.pu.pick = found;
                }
                Tool::Door | Tool::Window => {
                    if let Some(id) = self.doc.plan.add_opening(q, tool == Tool::Window, reach * 2.0) {
                        self.pu.pick = Some(Pick::Opening(id));
                    } else {
                        notify(Level::Info, "Click on a wall");
                    }
                }
                Tool::Shape => {
                    let q = snap(q);
                    if self.pu.draft.len() > 2 && v(self.pu.draft[0]).distance(q) < reach.max(step) {
                        self.close_draft();
                    } else if self.pu.draft.last().is_none_or(|l| v(*l).distance(q) > 0.01) {
                        self.pu.draft.push(q.into());
                    }
                }
                _ => {}
            }
        }
        if let (Some(held), Some(at)) = (self.pu.held.clone(), pointer) {
            let q = back(at);
            match &held {
                Held::Pan => {
                    let d = resp.drag_delta();
                    self.pu.pan -= Vec2::new(d.x, d.y) / zoom;
                }
                Held::Move(pick, from, orig) => {
                    let delta = snap(q - *from);
                    match pick {
                        Pick::Area(id) => {
                            if let Some(a) = self.doc.plan.areas.iter_mut().find(|a| a.id == *id)
                                && a.points.len() == orig.len()
                            {
                                for (p, o) in a.points.iter_mut().zip(orig) {
                                    *p = (v(*o) + delta).into();
                                }
                            }
                        }
                        Pick::Block(id) => {
                            if let Some(b) = self.doc.plan.blocks.iter_mut().find(|b| b.id == *id)
                                && let Some(o) = orig.first()
                            {
                                b.min = (v(*o) + delta).into();
                            }
                        }
                        Pick::Opening(id) => {
                            let wall = self.doc.plan.nearest_wall(q, reach * 3.0);
                            if let Some((area, edge, t)) = wall
                                && let Some(o) = self.doc.plan.openings.iter_mut().find(|o| o.id == *id)
                            {
                                o.area = area;
                                o.edge = edge;
                                o.t = t;
                            }
                        }
                        Pick::Link(_) => {}
                    }
                }
                Held::Corner(id, i) => {
                    if let Some(a) = self.doc.plan.areas.iter_mut().find(|a| a.id == *id)
                        && let Some(c) = a.points.get_mut(*i)
                    {
                        *c = snap(q).into();
                    }
                }
                Held::Wall(id, i, from, a0, b0) => {
                    if let Some(a) = self.doc.plan.areas.iter_mut().find(|a| a.id == *id) {
                        let n = a.points.len();
                        let dir = (v(*b0) - v(*a0)).normalize_or_zero();
                        let side = Vec2::new(-dir.y, dir.x);
                        let amount = ((q - *from).dot(side) / step).round() * step;
                        if *i < n {
                            a.points[*i] = (v(*a0) + side * amount).into();
                            a.points[(*i + 1) % n] = (v(*b0) + side * amount).into();
                        }
                    }
                }
                Held::Size(id) => {
                    if let Some(b) = self.doc.plan.blocks.iter_mut().find(|b| b.id == *id) {
                        b.size = (snap(q) - v(b.min)).max(Vec2::splat(step)).into();
                    }
                }
                Held::Rect(from) | Held::Block(from) => {
                    let to = snap(q);
                    let r = Rect::from_two_pos(s(*from), s(to));
                    p.rect_stroke(r, 0.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Middle);
                    p.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{:.2} × {:.2} m", (to.x - from.x).abs(), (to.y - from.y).abs()),
                        egui::FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT,
                    );
                }
                Held::Link(from) => {
                    if let Some(a) = self.doc.plan.area(*from) {
                        p.line_segment([s(centre(&a.points)), at], Stroke::new(2.0, theme::ACCENT));
                    }
                }
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                match held {
                    Held::Rect(from) => {
                        if let Some(id) = self.doc.plan.add_area(rect_points(from, snap(q))) {
                            self.pu.pick = Some(Pick::Area(id));
                        }
                    }
                    Held::Block(from) => {
                        let to = snap(q);
                        let (lo, hi) = (from.min(to), from.max(to));
                        if hi.x - lo.x >= step && hi.y - lo.y >= step {
                            let id = self.doc.plan.add_block(lo, hi - lo);
                            self.pu.pick = Some(Pick::Block(id));
                        }
                    }
                    Held::Link(from) => {
                        let target = self.doc.plan.areas.iter().rev().find(|a| contains(&a.points, q)).map(|a| a.id);
                        if let Some(to) = target.filter(|t| *t != from) {
                            let id = self.doc.plan.fresh_id();
                            self.doc.plan.links.push(Link { id, from, to, ..Link::default() });
                            self.pu.pick = Some(Pick::Link(id));
                        }
                    }
                    _ => {}
                }
                self.pu.held = None;
            }
        }
        self.paint_plan(&p, &s, zoom);
        if self.pu.tool == Tool::Shape && !self.pu.draft.is_empty() {
            let mut pts: Vec<Pos2> = self.pu.draft.iter().map(|q| s(v(*q))).collect();
            if let Some(at) = resp.hover_pos() {
                pts.push(s(snap(back(at))));
            }
            p.add(egui::Shape::line(pts, Stroke::new(2.0, theme::ACCENT)));
            for q in &self.pu.draft {
                p.circle_filled(s(v(*q)), 4.0, theme::ACCENT);
            }
        }
        if self.doc.plan.is_empty() && self.pu.draft.is_empty() && self.pu.held.is_none() {
            let card = Rect::from_center_size(rect.center(), vec2(380.0f32.min(rect.width() - 20.0), 190.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(card.width() - 24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("Start your floor plan").size(crate::theme::text::HEADING).strong());
                        if ui.add(crate::theme::kit::Button::new("Draw a square room (drag)").min_size(egui::vec2(240.0, 0.0))).clicked() {
                            self.pu.tool = Tool::Rect;
                        }
                        if ui
                            .add(crate::theme::kit::Button::new("Draw any shape (corner by corner)").min_size(egui::vec2(240.0, 0.0)))
                            .clicked()
                        {
                            self.pu.tool = Tool::Shape;
                        }
                        if ui.add(crate::theme::kit::Button::new("Show me an example level").min_size(egui::vec2(240.0, 0.0))).clicked() {
                            self.doc.plan = example();
                        }
                    });
                });
            });
        }
        let hint = match self.pu.tool {
            Tool::Select => "",
            Tool::Rect => "Drag to draw a room",
            Tool::Shape => "Click each corner. Click the first one again, or Enter, to finish. Backspace removes the last",
            Tool::Door => "Click a wall to add a door",
            Tool::Window => "Click a wall to add a window",
            Tool::Block => "Drag to draw a box",
            Tool::Link => "Drag from one room to another",
        };
        theme::text_fit(
            &p,
            rect.left_bottom() + vec2(10.0, -12.0),
            egui::Align2::LEFT_CENTER,
            hint,
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
            rect.width() - 20.0,
            false,
        );
    }
    fn paint_plan(&self, p: &egui::Painter, s: &dyn Fn(Vec2) -> Pos2, zoom: f32) {
        let plan = &self.doc.plan;
        let (order, _) = plan.walk();
        let pick = self.pu.pick;
        for a in &plan.areas {
            let c = PURPOSES[a.purpose as usize % PURPOSES.len()].1;
            let colour = Color32::from_rgb(c[0], c[1], c[2]);
            let flat: Vec<Vec2> = a.points.iter().map(|q| v(*q)).collect();
            let mut mesh = egui::Mesh::default();
            for q in &flat {
                mesh.colored_vertex(s(*q), colour.gamma_multiply(0.22));
            }
            for t in crate::gfx::scene3d::shapes::triangulate(&flat) {
                mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
            }
            p.add(mesh);
        }
        for a in &plan.areas {
            let on = pick == Some(Pick::Area(a.id));
            let n = a.points.len();
            for i in 0..n {
                let (x, y) = (v(a.points[i]), v(a.points[(i + 1) % n]));
                let mut from = 0.0;
                let width = (0.14 * zoom).clamp(3.0, 12.0);
                let col = if on { theme::ACCENT } else { theme::TEXT };
                for (t0, t1, _) in plan.cuts(x, y) {
                    if t0 > from {
                        p.line_segment([s(x.lerp(y, from)), s(x.lerp(y, t0))], Stroke::new(width, col));
                    }
                    from = t1.max(from);
                }
                if from < 1.0 {
                    p.line_segment([s(x.lerp(y, from)), s(y)], Stroke::new(width, col));
                }
                let len = x.distance(y);
                if len * zoom > 56.0 && (on || zoom >= 30.0) {
                    let mid = (x + y) * 0.5;
                    let dir = (y - x).normalize_or_zero();
                    let mut side = Vec2::new(-dir.y, dir.x);
                    if contains(&a.points, mid + side * 0.05) {
                        side = -side;
                    }
                    let at = s(mid) + vec2(side.x, side.y) * 14.0;
                    p.text(
                        at,
                        egui::Align2::CENTER_CENTER,
                        format!("{len:.2}"),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        if on { theme::ACCENT } else { theme::TEXT_MUTED },
                    );
                }
            }
            if on {
                for q in &a.points {
                    p.circle(s(v(*q)), 5.5, theme::BACKGROUND, Stroke::new(2.0, theme::ACCENT));
                }
            }
        }
        for o in &plan.openings {
            if let Some((a, b)) = plan.opening_ends(o) {
                let on = pick == Some(Pick::Opening(o.id));
                let dir = (b - a).normalize_or_zero();
                let side = Vec2::new(-dir.y, dir.x);
                if o.window {
                    for k in [-0.05, 0.05] {
                        p.line_segment(
                            [s(a + side * k), s(b + side * k)],
                            Stroke::new(2.0, if on { theme::ACCENT } else { crate::theme::GROUP_6 }),
                        );
                    }
                } else {
                    let col = if on {
                        theme::ACCENT
                    } else if o.needs.trim().is_empty() {
                        theme::TEXT_SECONDARY
                    } else {
                        theme::DANGER
                    };
                    let leaf = a + side * a.distance(b);
                    p.line_segment([s(a), s(leaf)], Stroke::new(2.0, col));
                    let pts: Vec<Pos2> = (0..=12)
                        .map(|k| {
                            let t = k as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
                            s(a + (dir * t.sin() + side * t.cos()) * a.distance(b))
                        })
                        .collect();
                    p.add(egui::Shape::line(pts, Stroke::new(1.0, col)));
                    if !o.needs.trim().is_empty() && zoom > 22.0 {
                        p.text(
                            s((a + b) * 0.5) + vec2(0.0, -12.0),
                            egui::Align2::CENTER_BOTTOM,
                            format!("needs {}", o.needs.trim()),
                            egui::FontId::proportional(crate::theme::text::SMALL),
                            theme::DANGER,
                        );
                    }
                }
            }
        }
        for b in &plan.blocks {
            let r = Rect::from_two_pos(s(v(b.min)), s(v(b.min) + v(b.size)));
            let c = Color32::from_rgb(b.color[0], b.color[1], b.color[2]);
            let on = pick == Some(Pick::Block(b.id));
            p.rect_filled(r, 2.0, c.gamma_multiply(0.55));
            p.rect_stroke(r, 2.0, Stroke::new(if on { 2.5 } else { 1.0 }, if on { theme::ACCENT } else { c }), egui::StrokeKind::Inside);
            if r.width() > 26.0 && r.height() > 14.0 {
                theme::text_fit(
                    p,
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    &b.label,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT,
                    r.width() - 6.0,
                    false,
                );
            }
            if on {
                p.circle(r.right_bottom(), 5.5, theme::BACKGROUND, Stroke::new(2.0, theme::ACCENT));
            }
        }
        for l in &plan.links {
            if let (Some(a), Some(b)) = (plan.area(l.from), plan.area(l.to)) {
                let (x, y) = (s(centre(&a.points)), s(centre(&b.points)));
                let on = pick == Some(Pick::Link(l.id));
                let col = if on {
                    theme::ACCENT
                } else if l.needs.trim().is_empty() {
                    theme::ACCENT
                } else {
                    theme::DANGER
                };
                let (from, to) = (x.lerp(y, 0.18), x.lerp(y, 0.82));
                p.add(egui::Shape::dashed_line(&[from, to], Stroke::new(if on { 3.0 } else { 2.0 }, col), 8.0, 5.0));
                let dir = (to - from).normalized();
                let side = vec2(-dir.y, dir.x);
                p.add(egui::Shape::convex_polygon(vec![to + dir * 8.0, to + side * 5.0, to - side * 5.0], col, Stroke::NONE));
                if !l.one_way {
                    p.add(egui::Shape::convex_polygon(vec![from - dir * 8.0, from + side * 5.0, from - side * 5.0], col, Stroke::NONE));
                }
                let text = if l.needs.trim().is_empty() {
                    l.label.clone()
                } else if l.label.is_empty() {
                    format!("needs {}", l.needs.trim())
                } else {
                    format!("{} (needs {})", l.label, l.needs.trim())
                };
                if !text.is_empty() {
                    p.text(
                        x.lerp(y, 0.5) + vec2(0.0, -8.0),
                        egui::Align2::CENTER_BOTTOM,
                        text,
                        egui::FontId::proportional(crate::theme::text::BODY),
                        col,
                    );
                }
            }
        }
        for a in &plan.areas {
            let at = s(centre(&a.points));
            let wide =
                a.points.iter().map(|q| s(v(*q)).x).fold(f32::MIN, f32::max) - a.points.iter().map(|q| s(v(*q)).x).fold(f32::MAX, f32::min);
            if wide < 50.0 {
                continue;
            }
            let step = order.iter().position(|x| *x == a.id).map(|k| format!("{}. ", k + 1)).unwrap_or_default();
            theme::text_fit(
                p,
                at,
                egui::Align2::CENTER_CENTER,
                &format!("{step}{}", a.name),
                egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                theme::TEXT,
                wide - 12.0,
                false,
            );
            let done = a.beats.iter().filter(|b| b.0).count();
            let sub = if a.beats.is_empty() {
                format!("{:.1} m²", surface(&a.points))
            } else {
                format!("{:.1} m² · {done}/{} built", surface(&a.points), a.beats.len())
            };
            theme::text_fit(
                p,
                at + vec2(0.0, 17.0),
                egui::Align2::CENTER_CENTER,
                &sub,
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_MUTED,
                wide - 12.0,
                false,
            );
        }
    }
}

pub(super) fn example() -> Plan {
    let mut p = Plan::default();
    let r = |p: &mut Plan, x: f32, y: f32, w: f32, d: f32, name: &str, purpose: u8| {
        let id = p.add_area(rect_points(Vec2::new(x, y), Vec2::new(x + w, y + d))).unwrap_or(0);
        if let Some(a) = p.areas.iter_mut().find(|a| a.id == id) {
            a.name = name.into();
            a.purpose = purpose;
        }
        id
    };
    let start = r(&mut p, 0.0, 0.0, 4.0, 4.0, "Cell", 1);
    let hall = r(&mut p, 4.0, 0.0, 6.0, 4.0, "Guard room", 3);
    let store = r(&mut p, 4.0, 4.0, 6.0, 3.0, "Store", 6);
    let out = r(&mut p, 10.0, 0.0, 3.0, 4.0, "Way out", 2);
    p.add_opening(Vec2::new(4.0, 2.0), false, 0.2);
    p.add_opening(Vec2::new(7.0, 4.0), false, 0.2);
    let locked = p.add_opening(Vec2::new(10.0, 2.0), false, 0.2);
    p.add_opening(Vec2::new(0.0, 2.0), true, 0.2);
    if let Some(o) = p.openings.iter_mut().find(|o| Some(o.id) == locked) {
        o.needs = "iron key".into();
    }
    if let Some(a) = p.areas.iter_mut().find(|a| a.id == store) {
        a.gives = "iron key".into();
        a.notes = "The key hangs behind the shelves".into();
    }
    let table = p.add_block(Vec2::new(6.0, 1.5), Vec2::new(2.0, 1.0));
    if let Some(b) = p.blocks.iter_mut().find(|b| b.id == table) {
        b.label = "Table (cover)".into();
        b.height = 0.8;
    }
    let _ = (start, hall, out);
    p
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/tabs/rooms/plan/tests.rs"]
mod tests;
