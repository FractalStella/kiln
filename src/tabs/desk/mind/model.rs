//! Mind board data: objects (stickies, text, shapes, mind-map nodes, pen strokes, images, frames, stamps), connectors that hang on
//! object anchors, groups and frame membership; the geometry the canvas and the exports share; old-file migration. No UI in here.
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type Col = [u8; 4];
pub const NONE: Col = [0, 0, 0, 0];
/// The board palette: (name, colour). Index 0 is "no colour".
pub const PALETTE: [(&str, Col); 14] = [("None", NONE), ("Paper", [248, 242, 232, 255]), ("Cream", [242, 227, 194, 255]), ("Amber", [246, 201, 110, 255]), ("Ember", [246, 160, 104, 255]),
    ("Rose", [236, 152, 146, 255]), ("Moss", [184, 214, 140, 255]), ("Teal", [138, 208, 194, 255]), ("Sky", [146, 186, 226, 255]), ("Lilac", [188, 166, 220, 255]),
    ("Ash", [196, 184, 176, 255]), ("Soot", [64, 50, 46, 255]), ("Char", [36, 28, 26, 255]), ("Forge", [255, 122, 46, 255])];
pub const BONE: Col = [246, 236, 224, 255];
pub const BONE2: Col = [206, 189, 175, 255];
pub const SOOT: Col = [64, 50, 46, 255];
pub const FRAME_FILL: Col = [44, 35, 33, 255];
/// Branch colours for mind-map children of a root, in order.
pub const BRANCH: [Col; 6] = [[246, 201, 110, 255], [138, 208, 194, 255], [236, 152, 146, 255], [146, 186, 226, 255], [184, 214, 140, 255], [188, 166, 220, 255]];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)] #[serde(rename_all = "snake_case")]
pub enum Kind { #[default] Sticky, Text, Shape, Node, Pen, Image, Frame, Stamp }
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)] #[serde(rename_all = "snake_case")]
pub enum Form { #[default] Rect, Round, Ellipse, Diamond, Triangle, Star, Bubble, Hexagon, Parallelogram }
pub const FORMS: [(Form, &str); 9] = [(Form::Rect, "Rectangle"), (Form::Round, "Rounded"), (Form::Ellipse, "Ellipse"), (Form::Diamond, "Diamond"), (Form::Triangle, "Triangle"),
    (Form::Star, "Star"), (Form::Bubble, "Speech bubble"), (Form::Hexagon, "Hexagon"), (Form::Parallelogram, "Parallelogram")];
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)] #[serde(rename_all = "snake_case")]
pub enum Side { #[default] Auto, Top, Right, Bottom, Left }
pub const SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)] #[serde(rename_all = "snake_case")]
pub enum Route { Straight, Elbow, #[default] Curved }
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)] #[serde(rename_all = "snake_case")]
pub enum Head { #[default] None, Arrow, Triangle, Dot, Bar }
pub const HEADS: [(Head, &str); 5] = [(Head::None, "None"), (Head::Arrow, "Arrow"), (Head::Triangle, "Filled arrow"), (Head::Dot, "Dot"), (Head::Bar, "Bar")];

/// One end of a connector: stuck to an object's side (`obj` != 0, `Side::Auto` = whichever side faces the other end) or a free point.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)] #[serde(default)]
pub struct End { pub obj: u32, pub side: Side, pub x: f32, pub y: f32 }
impl End { pub fn on(obj: u32, side: Side) -> End { End { obj, side, x: 0.0, y: 0.0 } } pub fn at(p: Pos2) -> End { End { obj: 0, side: Side::Auto, x: p.x, y: p.y } } }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
pub struct Conn { pub id: u32, pub a: End, pub b: End, pub route: Route, pub head_a: Head, pub head_b: Head, pub color: Col, pub width: f32, pub dash: bool, pub label: String,
    /** a mind-map branch (parent -> child): Tab / Enter, Tidy and the outline follow these */ pub tree: bool }
impl Default for Conn { fn default() -> Self { Conn { id: 0, a: End::default(), b: End::default(), route: Route::Curved, head_a: Head::None, head_b: Head::Arrow, color: BONE2, width: 2.0, dash: false, label: String::new(), tree: false } } }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
pub struct Obj {
    pub id: u32, pub kind: Kind, pub x: f32, pub y: f32, pub w: f32, pub h: f32, /** radians, about the centre */ pub rot: f32, pub text: String,
    pub fill: Col, pub stroke: Col, /** text colour; alpha 0 = pick light or dark from the fill */ pub ink: Col, pub stroke_w: f32,
    /** font size in board units; 0 = fit the text to the box (stickies) */ pub font: f32, pub bold: bool, /** 0 left, 1 centre, 2 right */ pub align: u8, pub form: Form,
    /** pen points, 0..1 of the box so strokes scale with it */ pub pts: Vec<[f32; 2]>, /** highlighter stroke */ pub marker: bool,
    /** picture id (pictures live beside the board) */ pub img: u32, pub group: u32, /** the frame this sits in (0 = none) */ pub frame: u32, pub locked: bool,
}
impl Default for Obj { fn default() -> Self { Obj { id: 0, kind: Kind::Sticky, x: 0.0, y: 0.0, w: 160.0, h: 160.0, rot: 0.0, text: String::new(), fill: PALETTE[3].1, stroke: NONE, ink: NONE, stroke_w: 2.0, font: 0.0, bold: false, align: 1, form: Form::Rect, pts: vec![], marker: false, img: 0, group: 0, frame: 0, locked: false } } }

/// The Mind files written before 2026-11-17 (`items` + `links`); read once and converted by `Doc::migrate`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct OldItem { pub id: u32, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub text: String, pub kind: u8, pub color: u8 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct OldLink { pub a: u32, pub b: u32 }
const OLD_COLORS: [[u8; 3]; 7] = [[58, 60, 66], [176, 122, 40], [168, 72, 60], [70, 128, 84], [56, 110, 168], [122, 84, 164], [150, 150, 156]];

pub const VERSION: u32 = 2;
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct Doc {
    pub version: u32, pub objs: Vec<Obj>, pub conns: Vec<Conn>, pub next: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub items: Vec<OldItem>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub links: Vec<OldLink>,
}

pub fn rot(v: Vec2, a: f32) -> Vec2 { if a == 0.0 { v } else { let (s, c) = a.sin_cos(); vec2(v.x * c - v.y * s, v.x * s + v.y * c) } }
/// A shape's outline around (0, 0), for a w x h box.
pub fn outline(form: Form, w: f32, h: f32) -> Vec<Vec2> {
    let (hw, hh) = (w * 0.5, h * 0.5);
    let ell = |n: usize, cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32| -> Vec<Vec2> { (0..=n).map(|i| { let t = a0 + (a1 - a0) * i as f32 / n as f32; vec2(cx + rx * t.cos(), cy + ry * t.sin()) }).collect() };
    use std::f32::consts::{FRAC_PI_2, PI};
    match form {
        Form::Rect => vec![vec2(-hw, -hh), vec2(hw, -hh), vec2(hw, hh), vec2(-hw, hh)],
        Form::Round => { let r = (w.min(h) * 0.18).min(24.0); let mut v = vec![]; for (cx, cy, a0) in [(hw - r, -hh + r, -FRAC_PI_2), (hw - r, hh - r, 0.0), (-hw + r, hh - r, FRAC_PI_2), (-hw + r, -hh + r, PI)] { v.extend(ell(6, cx, cy, r, r, a0, a0 + FRAC_PI_2)); } v }
        Form::Ellipse => { let mut v = ell(48, 0.0, 0.0, hw, hh, 0.0, 2.0 * PI); v.pop(); v }
        Form::Diamond => vec![vec2(0.0, -hh), vec2(hw, 0.0), vec2(0.0, hh), vec2(-hw, 0.0)],
        Form::Triangle => vec![vec2(0.0, -hh), vec2(hw, hh), vec2(-hw, hh)],
        Form::Star => (0..10).map(|i| { let a = -FRAC_PI_2 + i as f32 * PI / 5.0; let r = if i % 2 == 0 { 1.0 } else { 0.42 }; vec2(a.cos() * hw * r, a.sin() * hh * r * 1.1 + hh * 0.06) }).collect(),
        Form::Bubble => { let (b, r) = (hh * 0.62, (w.min(h) * 0.16).min(20.0)); let mut v = vec![]; for (cx, cy, a0) in [(hw - r, -hh + r, -FRAC_PI_2), (hw - r, b - r, 0.0)] { v.extend(ell(5, cx, cy, r, r, a0, a0 + FRAC_PI_2)); }
            v.extend([vec2(-hw * 0.2, b), vec2(-hw * 0.45, hh), vec2(-hw * 0.5, b)]); for (cx, cy, a0) in [(-hw + r, b - r, FRAC_PI_2), (-hw + r, -hh + r, PI)] { v.extend(ell(5, cx, cy, r, r, a0, a0 + FRAC_PI_2)); } v }
        Form::Hexagon => vec![vec2(-hw, 0.0), vec2(-hw * 0.5, -hh), vec2(hw * 0.5, -hh), vec2(hw, 0.0), vec2(hw * 0.5, hh), vec2(-hw * 0.5, hh)],
        Form::Parallelogram => vec![vec2(-hw * 0.6, -hh), vec2(hw, -hh), vec2(hw * 0.6, hh), vec2(-hw, hh)],
    }
}
pub fn convex(form: Form) -> bool { !matches!(form, Form::Star | Form::Bubble) }
/// Where a ray from the centre along `dir` leaves the outline.
fn ray_hit(poly: &[Vec2], dir: Vec2) -> Vec2 {
    let mut best = f32::MAX;
    for i in 0..poly.len() { let (a, b) = (poly[i], poly[(i + 1) % poly.len()]); let e = b - a; let den = dir.x * e.y - dir.y * e.x; if den.abs() < 1e-6 { continue; }
        let t = (a.x * e.y - a.y * e.x) / den; let u = (a.x * dir.y - a.y * dir.x) / den; if t > 0.0 && (-1e-4..=1.0001).contains(&u) { best = best.min(t); } }
    if best == f32::MAX { Vec2::ZERO } else { dir * best }
}
fn side_dir(s: Side) -> Vec2 { match s { Side::Top => vec2(0.0, -1.0), Side::Right => vec2(1.0, 0.0), Side::Bottom => vec2(0.0, 1.0), _ => vec2(-1.0, 0.0) } }

impl Obj {
    pub fn rect(&self) -> Rect { Rect::from_min_size(pos2(self.x, self.y), vec2(self.w, self.h)) }
    pub fn center(&self) -> Pos2 { pos2(self.x + self.w * 0.5, self.y + self.h * 0.5) }
    pub fn rotatable(&self) -> bool { matches!(self.kind, Kind::Sticky | Kind::Text | Kind::Shape | Kind::Image | Kind::Stamp) }
    pub fn has_text(&self) -> bool { matches!(self.kind, Kind::Sticky | Kind::Text | Kind::Shape | Kind::Node | Kind::Frame) }
    pub fn local(&self, p: Pos2) -> Vec2 { rot(p - self.center(), -self.rot) }
    pub fn world(&self, v: Vec2) -> Pos2 { self.center() + rot(v, self.rot) }
    /// The four corners in board space (turned with the object).
    pub fn corners(&self) -> [Pos2; 4] { let (hw, hh) = (self.w * 0.5, self.h * 0.5); [vec2(-hw, -hh), vec2(hw, -hh), vec2(hw, hh), vec2(-hw, hh)].map(|v| self.world(v)) }
    /// Axis-aligned bounds after turning.
    pub fn aabb(&self) -> Rect { if self.rot == 0.0 { self.rect() } else { Rect::from_points(&self.corners()) } }
    pub fn form_of(&self) -> Form { match self.kind { Kind::Shape => self.form, Kind::Stamp => Form::Ellipse, Kind::Node => Form::Round, _ => Form::Rect } }
    /// Pen points in board space.
    pub fn pen_points(&self) -> Vec<Pos2> { self.pts.iter().map(|p| pos2(self.x + p[0] * self.w, self.y + p[1] * self.h)).collect() }
    pub fn hit(&self, p: Pos2, tol: f32) -> bool {
        match self.kind {
            Kind::Pen => { let pts = self.pen_points(); let r = self.stroke_w * 0.5 + tol; self.rect().expand(r).contains(p) && (pts.len() == 1 && pts[0].distance(p) <= r || pts.windows(2).any(|w| seg_dist(p, w[0], w[1]) <= r)) }
            Kind::Frame => false,
            _ => { let l = self.local(p); if self.form_of() == Form::Ellipse { let (a, b) = (self.w * 0.5 + tol, self.h * 0.5 + tol); (l.x / a).powi(2) + (l.y / b).powi(2) <= 1.0 } else { l.x.abs() <= self.w * 0.5 + tol && l.y.abs() <= self.h * 0.5 + tol } }
        }
    }
    /// An anchor point on the outline and the outward direction there.
    pub fn anchor(&self, s: Side) -> (Pos2, Vec2) {
        let d = side_dir(s); let poly = outline(self.form_of(), self.w, self.h); let mut p = ray_hit(&poly, d); if p == Vec2::ZERO { p = d * vec2(self.w, self.h) * 0.5; }
        (self.world(p), rot(d, self.rot))
    }
    /// The side facing `toward`.
    pub fn facing(&self, toward: Pos2) -> Side { let l = self.local(toward); if l.x.abs() / self.w.max(1.0) > l.y.abs() / self.h.max(1.0) { if l.x > 0.0 { Side::Right } else { Side::Left } } else if l.y > 0.0 { Side::Bottom } else { Side::Top } }
}
pub fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 { let ab = b - a; let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0); p.distance(a + ab * t) }
pub fn poly_dist(p: Pos2, pts: &[Pos2]) -> f32 { pts.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f32::MAX, f32::min) }
/// Point at fraction `t` of a polyline's length, and the direction there.
pub fn along(pts: &[Pos2], t: f32) -> (Pos2, Vec2) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum(); let mut left = total * t;
    for w in pts.windows(2) { let l = w[0].distance(w[1]); if left <= l && l > 0.0 { return (w[0] + (w[1] - w[0]) * (left / l), (w[1] - w[0]) / l); } left -= l; }
    (pts.last().copied().unwrap_or(Pos2::ZERO), Vec2::X)
}
pub fn luminance(c: Col) -> f32 { (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.0 }

impl Doc {
    pub fn new_id(&mut self) -> u32 { self.next += 1; self.next }
    pub fn at(&self, id: u32) -> Option<usize> { self.objs.iter().position(|o| o.id == id) }
    pub fn get(&self, id: u32) -> Option<&Obj> { self.objs.iter().find(|o| o.id == id) }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Obj> { self.objs.iter_mut().find(|o| o.id == id) }
    pub fn conn(&self, id: u32) -> Option<&Conn> { self.conns.iter().find(|c| c.id == id) }
    pub fn conn_mut(&mut self, id: u32) -> Option<&mut Conn> { self.conns.iter_mut().find(|c| c.id == id) }
    /// Add an object (gets a fresh id and joins the frame under its centre). Returns the id.
    pub fn push(&mut self, mut o: Obj) -> u32 { o.id = self.new_id(); let id = o.id; if o.kind != Kind::Frame { o.frame = self.frame_at(o.center(), &[]).unwrap_or(0); } self.objs.push(o); id }
    pub fn link(&mut self, a: End, b: End, tree: bool) -> u32 { let id = self.new_id(); self.conns.push(Conn { id, a, b, tree, ..Conn::default() }); id }

    /// Turn a pre-2026-11-17 file (`items` + `links`) into objects and connectors. Linked notes become mind-map nodes; the other notes
    /// stickies; box / ellipse / diamond shapes; text stays text. Colours and arrows are kept. Safe to call on any doc.
    pub fn migrate(&mut self) {
        if self.items.is_empty() && self.links.is_empty() { self.version = VERSION; return; }
        let linked: HashSet<u32> = self.links.iter().flat_map(|l| [l.a, l.b]).collect();
        for it in std::mem::take(&mut self.items) {
            let c = OLD_COLORS[(it.color as usize).min(OLD_COLORS.len() - 1)]; let fill = [c[0], c[1], c[2], 255];
            let base = Obj { id: it.id, x: it.x, y: it.y, w: if it.w > 0.0 { it.w } else { 160.0 }, h: if it.h > 0.0 { it.h } else { 64.0 }, text: it.text, fill, font: 14.0, ..Obj::default() };
            let o = match it.kind {
                0 if linked.contains(&it.id) => Obj { kind: Kind::Node, ..base }, 0 => Obj { kind: Kind::Sticky, ..base },
                1 | 2 | 3 => Obj { kind: Kind::Shape, form: [Form::Rect, Form::Ellipse, Form::Diamond][it.kind as usize - 1], stroke: NONE, ..base },
                _ => Obj { kind: Kind::Text, fill: NONE, ink: BONE, align: 1, ..base },
            };
            self.next = self.next.max(o.id); self.objs.push(o);
        }
        for l in std::mem::take(&mut self.links) { let id = self.new_id(); self.conns.push(Conn { id, a: End::on(l.a, Side::Auto), b: End::on(l.b, Side::Auto), route: Route::Straight, tree: true, ..Conn::default() }); }
        self.version = VERSION;
    }
    /// Read a saved board (any version).
    pub fn load(bytes: &[u8]) -> Option<Doc> { let mut d: Doc = crate::project::parse(bytes)?; d.migrate(); Some(d) }

    // ---- connectors
    /// Where an end sits and the direction it leaves in; `toward` picks the side for `Side::Auto`.
    pub fn end_point(&self, e: &End, toward: Pos2) -> (Pos2, Vec2) {
        match self.get(e.obj) { Some(o) if e.obj != 0 => { let s = if e.side == Side::Auto { o.facing(toward) } else { e.side }; o.anchor(s) } _ => (pos2(e.x, e.y), Vec2::ZERO) }
    }
    fn end_target(&self, e: &End) -> Pos2 { match self.get(e.obj) { Some(o) if e.obj != 0 => o.center(), _ => pos2(e.x, e.y) } }
    /// The connector's path in board space (a polyline; curves are flattened).
    pub fn path(&self, c: &Conn) -> Vec<Pos2> {
        let (ta, tb) = (self.end_target(&c.a), self.end_target(&c.b));
        let (p0, mut d0) = self.end_point(&c.a, tb); let (p1, mut d1) = self.end_point(&c.b, ta);
        route(p0, &mut d0, p1, &mut d1, c.route)
    }
    // ---- mind-map trees (connectors marked `tree`)
    pub fn children(&self, id: u32) -> Vec<u32> {
        let mut k: Vec<u32> = self.conns.iter().filter(|c| c.tree && c.a.obj == id && c.b.obj != 0 && self.get(c.b.obj).is_some()).map(|c| c.b.obj).collect();
        k.sort_by(|a, b| self.get(*a).map(|o| o.y).partial_cmp(&self.get(*b).map(|o| o.y)).unwrap_or(std::cmp::Ordering::Equal)); k
    }
    pub fn parent(&self, id: u32) -> Option<u32> { self.conns.iter().find(|c| c.tree && c.b.obj == id && c.a.obj != 0 && self.get(c.a.obj).is_some()).map(|c| c.a.obj) }
    pub fn root_of(&self, mut id: u32) -> u32 { let mut seen = HashSet::new(); while let Some(p) = self.parent(id) { if !seen.insert(id) { break; } id = p; } id }
    /// Tree roots: things with no parent that have branches, plus lone mind-map nodes. Top to bottom.
    pub fn roots(&self) -> Vec<u32> {
        let mut r: Vec<&Obj> = self.objs.iter().filter(|o| self.parent(o.id).is_none() && (o.kind == Kind::Node || !self.children(o.id).is_empty())).collect();
        r.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal)); r.iter().map(|o| o.id).collect()
    }
    /// Lay a tree out left to right: depth sets the column (after the parent's width), leaves stack downwards, a parent sits beside the
    /// middle of its children. The root stays where it is. `None` = every tree.
    pub fn tidy(&mut self, root: Option<u32>) {
        fn place(d: &mut Doc, id: u32, x: f32, y: &mut f32, seen: &mut HashSet<u32>) -> f32 {
            if !seen.insert(id) { return *y; } let Some(i) = d.at(id) else { return *y }; let (w, h) = (d.objs[i].w, d.objs[i].h);
            let kids: Vec<u32> = d.children(id).into_iter().filter(|k| !seen.contains(k)).collect();
            let mid = if kids.is_empty() { let m = *y + h * 0.5; *y += h + 18.0; m } else { let ys: Vec<f32> = kids.iter().map(|k| place(d, *k, x + w + 64.0, y, seen)).collect(); (ys[0] + ys[ys.len() - 1]) * 0.5 };
            let o = &mut d.objs[i]; o.x = x; o.y = mid - h * 0.5; mid
        }
        let roots = match root { Some(r) => vec![self.root_of(r)], None => self.roots() };
        let mut seen = HashSet::new();
        for r in roots { let Some(o) = self.get(r) else { continue }; let before = o.center(); let mut y = 0.0; place(self, r, o.x, &mut y, &mut seen);
            let after = self.get(r).map(|o| o.center()).unwrap_or(before); let dy = before.y - after.y; let ids = self.subtree(r); for id in ids { if let Some(o) = self.get_mut(id) { o.y += dy; } } }
    }
    pub fn subtree(&self, id: u32) -> Vec<u32> { let (mut out, mut stack, mut seen) = (vec![], vec![id], HashSet::new()); while let Some(i) = stack.pop() { if seen.insert(i) { out.push(i); stack.extend(self.children(i)); } } out }
    /// Every tree as an indented Markdown list.
    pub fn outline(&self) -> String {
        fn walk(d: &Doc, id: u32, depth: usize, seen: &mut HashSet<u32>, out: &mut String) { if !seen.insert(id) { return; } if let Some(o) = d.get(id) { out.push_str(&format!("{}- {}\n", "  ".repeat(depth), o.text.replace('\n', " "))); } for k in d.children(id) { walk(d, k, depth + 1, seen, out); } }
        let (mut out, mut seen) = (String::new(), HashSet::new()); for r in self.roots() { walk(self, r, 0, &mut seen, &mut out); } out
    }
    /// Add an indented list as mind-map nodes with their top-left at `at`; returns the new ids (roots first in each tree).
    pub fn import_outline(&mut self, text: &str, at: Pos2) -> Vec<u32> {
        let mut stack: Vec<(usize, u32)> = vec![]; let mut ids = vec![]; let mut roots = 0usize;
        for line in text.lines() { let t = line.trim(); if t.is_empty() { continue; } let depth = (line.len() - line.trim_start().len()) / 2; let t = t.trim_start_matches(['-', '*', '+', '#']).trim(); if t.is_empty() { continue; }
            while stack.last().is_some_and(|s| s.0 >= depth) { stack.pop(); }
            let root = stack.is_empty(); let col = if root { PALETTE[13].1 } else if stack.len() == 1 { BRANCH[self.children(stack[0].1).len() % BRANCH.len()] } else { self.get(stack.last().unwrap().1).map(|o| o.stroke).unwrap_or(BRANCH[0]) };
            let y = at.y + roots as f32 * 400.0; let id = self.push(node(pos2(at.x, y), t, root, col)); if root { roots += 1; }
            if let Some(p) = stack.last() { self.link(End::on(p.1, Side::Right), End::on(id, Side::Left), true); if let Some(c) = self.conns.last_mut() { c.head_b = Head::None; c.color = col; } }
            stack.push((depth, id)); ids.push(id); }
        let mut y = at.y; for r in ids.iter().copied().filter(|i| self.parent(*i).is_none()).collect::<Vec<_>>() { if let Some(o) = self.get_mut(r) { o.y = y; } self.tidy(Some(r)); let b = self.bounds(&self.subtree(r)).unwrap_or(Rect::NOTHING); y = b.max.y + 60.0; }
        ids
    }

    // ---- frames, groups, selection helpers
    /// The smallest frame whose box holds `p` (ignoring `skip`).
    pub fn frame_at(&self, p: Pos2, skip: &[u32]) -> Option<u32> { self.objs.iter().filter(|o| o.kind == Kind::Frame && !skip.contains(&o.id) && o.rect().contains(p)).min_by(|a, b| (a.w * a.h).partial_cmp(&(b.w * b.h)).unwrap_or(std::cmp::Ordering::Equal)).map(|o| o.id) }
    /// After moving `ids`: each non-frame object joins the frame under its centre (or none). Frames moved this way keep their contents.
    pub fn reparent(&mut self, ids: &[u32]) { for id in ids { let Some(i) = self.at(*id) else { continue }; if self.objs[i].kind == Kind::Frame { continue; } let f = self.frame_at(self.objs[i].center(), &[]).unwrap_or(0); self.objs[i].frame = f; } }
    /// After a frame is drawn or resized: it takes in what now sits inside it and lets go of what does not.
    pub fn adopt(&mut self, frame: u32) {
        let Some(r) = self.get(frame).map(|f| f.rect()) else { return }; let ids: Vec<u32> = self.objs.iter().filter(|o| o.kind != Kind::Frame && (o.frame == frame || r.contains(o.center()))).map(|o| o.id).collect();
        self.reparent(&ids);
    }
    pub fn members(&self, frame: u32) -> Vec<u32> { if frame == 0 { return vec![]; } self.objs.iter().filter(|o| o.frame == frame && o.kind != Kind::Frame).map(|o| o.id).collect() }
    /// The ids plus the rest of their groups.
    pub fn with_groups(&self, ids: &[u32]) -> Vec<u32> { let gs: HashSet<u32> = ids.iter().filter_map(|i| self.get(*i)).map(|o| o.group).filter(|g| *g != 0).collect(); let mut out: Vec<u32> = ids.to_vec(); for o in &self.objs { if gs.contains(&o.group) && !out.contains(&o.id) { out.push(o.id); } } out }
    /// What actually moves when `ids` move: frames carry their contents.
    pub fn carried(&self, ids: &[u32]) -> Vec<u32> { let mut out = self.with_groups(ids); let frames: Vec<u32> = out.iter().copied().filter(|i| self.get(*i).is_some_and(|o| o.kind == Kind::Frame)).collect(); for f in frames { for m in self.members(f) { if !out.contains(&m) { out.push(m); } } } out }
    /// Move objects (no frame logic) and the free ends of connectors that hang only on moved things.
    pub fn translate(&mut self, ids: &[u32], d: Vec2) {
        let set: HashSet<u32> = ids.iter().copied().collect();
        for o in self.objs.iter_mut().filter(|o| set.contains(&o.id) && !o.locked) { o.x += d.x; o.y += d.y; }
        for c in &mut self.conns { let ends = [c.a.obj, c.b.obj]; if ends.iter().any(|e| *e != 0) && ends.iter().all(|e| *e == 0 || set.contains(e)) { for e in [&mut c.a, &mut c.b] { if e.obj == 0 { e.x += d.x; e.y += d.y; } } } }
    }
    pub fn bounds(&self, ids: &[u32]) -> Option<Rect> { let r = self.objs.iter().filter(|o| ids.contains(&o.id)).fold(Rect::NOTHING, |r, o| r.union(o.aabb())); (r.min.x <= r.max.x).then_some(r) }
    pub fn all_bounds(&self) -> Option<Rect> { let mut r = self.objs.iter().fold(Rect::NOTHING, |r, o| r.union(o.aabb())); for c in &self.conns { for p in self.path(c) { r.extend_with(p); } } (r.min.x <= r.max.x).then_some(r) }
    /// Remove objects (frames take their contents with them) and every connector touching them.
    pub fn remove(&mut self, ids: &[u32]) { let all: HashSet<u32> = self.carried(ids).into_iter().collect(); self.objs.retain(|o| !all.contains(&o.id)); self.conns.retain(|c| !all.contains(&c.a.obj) && !all.contains(&c.b.obj)); }
    /// A copy of these objects (with frame contents and groups) and the connectors between them, for the clipboard.
    pub fn extract(&self, ids: &[u32]) -> Doc {
        let set: HashSet<u32> = self.carried(ids).into_iter().collect();
        Doc { version: VERSION, objs: self.objs.iter().filter(|o| set.contains(&o.id)).cloned().collect(), conns: self.conns.iter().filter(|c| (c.a.obj == 0 || set.contains(&c.a.obj)) && (c.b.obj == 0 || set.contains(&c.b.obj)) && (c.a.obj != 0 || c.b.obj != 0)).cloned().collect(), next: 0, ..Doc::default() }
    }
    /// Paste a clipboard doc shifted by `d`: fresh ids, groups and frames remapped. Returns the new object ids.
    pub fn paste(&mut self, src: &Doc, d: Vec2) -> Vec<u32> {
        let mut map: HashMap<u32, u32> = HashMap::new(); let mut gmap: HashMap<u32, u32> = HashMap::new();
        for o in &src.objs { let n = self.new_id(); map.insert(o.id, n); }
        let mut out = vec![];
        for o in &src.objs { let mut n = o.clone(); n.id = map[&o.id]; n.x += d.x; n.y += d.y; n.locked = false;
            if n.group != 0 { n.group = *gmap.entry(o.group).or_insert_with(|| { self.next += 1; self.next }); }
            n.frame = map.get(&o.frame).copied().unwrap_or(0); out.push(n.id); self.objs.push(n); }
        let loose: Vec<u32> = out.iter().copied().filter(|i| self.get(*i).is_some_and(|o| o.frame == 0)).collect(); self.reparent(&loose);
        for c in &src.conns { let mut n = c.clone(); n.id = self.new_id(); for e in [&mut n.a, &mut n.b] { if e.obj != 0 { e.obj = map.get(&e.obj).copied().unwrap_or(0); } else { e.x += d.x; e.y += d.y; } } self.conns.push(n); }
        out
    }
    pub fn group(&mut self, ids: &[u32]) { let g = self.new_id(); for o in self.objs.iter_mut().filter(|o| ids.contains(&o.id)) { o.group = g; } }
    pub fn ungroup(&mut self, ids: &[u32]) { for o in self.objs.iter_mut().filter(|o| ids.contains(&o.id)) { o.group = 0; } }
    /// Z-order: 2 front, 1 forward, -1 backward, -2 back.
    pub fn reorder(&mut self, ids: &[u32], how: i8) {
        let set: HashSet<u32> = ids.iter().copied().collect(); let n = self.objs.len();
        match how {
            2 | -2 => { let (mut a, b): (Vec<Obj>, Vec<Obj>) = self.objs.drain(..).partition(|o| !set.contains(&o.id)); if how == 2 { a.extend(b); self.objs = a; } else { let mut b = b; b.extend(a); self.objs = b; } }
            1 => { for i in (0..n.saturating_sub(1)).rev() { if set.contains(&self.objs[i].id) && !set.contains(&self.objs[i + 1].id) { self.objs.swap(i, i + 1); } } }
            _ => { for i in 1..n { if set.contains(&self.objs[i].id) && !set.contains(&self.objs[i - 1].id) { self.objs.swap(i, i - 1); } } }
        }
    }
    /// Line the objects up: 0 left, 1 centre, 2 right, 3 top, 4 middle, 5 bottom (on the selection's bounds).
    pub fn align(&mut self, ids: &[u32], how: u8) {
        let Some(b) = self.bounds(ids) else { return }; let moves: Vec<(u32, Vec2)> = self.objs.iter().filter(|o| ids.contains(&o.id) && !o.locked).map(|o| { let r = o.aabb();
            (o.id, match how { 0 => vec2(b.min.x - r.min.x, 0.0), 1 => vec2(b.center().x - r.center().x, 0.0), 2 => vec2(b.max.x - r.max.x, 0.0), 3 => vec2(0.0, b.min.y - r.min.y), 4 => vec2(0.0, b.center().y - r.center().y), _ => vec2(0.0, b.max.y - r.max.y) }) }).collect();
        for (id, d) in moves { let c = self.carried(&[id]); self.translate(&c, d); }
    }
    /// Even gaps between the objects, left to right (or top to bottom).
    pub fn distribute(&mut self, ids: &[u32], vertical: bool) {
        let mut v: Vec<(u32, Rect)> = self.objs.iter().filter(|o| ids.contains(&o.id) && !o.locked).map(|o| (o.id, o.aabb())).collect(); if v.len() < 3 { return; }
        let k = |r: &Rect| if vertical { r.min.y } else { r.min.x }; let sz = |r: &Rect| if vertical { r.height() } else { r.width() };
        v.sort_by(|a, b| k(&a.1).partial_cmp(&k(&b.1)).unwrap_or(std::cmp::Ordering::Equal));
        let span = if vertical { v.last().unwrap().1.max.y - v[0].1.min.y } else { v.last().unwrap().1.max.x - v[0].1.min.x }; let gap = (span - v.iter().map(|x| sz(&x.1)).sum::<f32>()) / (v.len() - 1) as f32;
        let mut at = k(&v[0].1); for (id, r) in v { let d = at - k(&r); let c = self.carried(&[id]); self.translate(&c, if vertical { vec2(0.0, d) } else { vec2(d, 0.0) }); at += sz(&r) + gap; }
    }
}

/// Route between two anchors: straight, elbow (right angles, short stubs out of each side) or a curve.
pub fn route(p0: Pos2, d0: &mut Vec2, p1: Pos2, d1: &mut Vec2, how: Route) -> Vec<Pos2> {
    let dir = |d: Vec2, from: Pos2, to: Pos2| if d != Vec2::ZERO { d } else { let v = to - from; if v.x.abs() > v.y.abs() { vec2(v.x.signum(), 0.0) } else { vec2(0.0, if v.y == 0.0 { 1.0 } else { v.y.signum() }) } };
    match how {
        Route::Straight => vec![p0, p1],
        Route::Curved => { let k = (p0.distance(p1) * 0.4).clamp(20.0, 220.0); let (c0, c1) = (p0 + *d0 * k, p1 + *d1 * k);
            (0..=24).map(|i| { let t = i as f32 / 24.0; let u = 1.0 - t; (p0.to_vec2() * (u * u * u) + c0.to_vec2() * (3.0 * u * u * t) + c1.to_vec2() * (3.0 * u * t * t) + p1.to_vec2() * (t * t * t)).to_pos2() }).collect() }
        Route::Elbow => {
            *d0 = dir(*d0, p0, p1); *d1 = dir(*d1, p1, p0); let s = 24.0; let (a, b) = (p0 + *d0 * s, p1 + *d1 * s); let h0 = d0.x.abs() > d0.y.abs(); let h1 = d1.x.abs() > d1.y.abs();
            let mid = match (h0, h1) { (true, true) => { let mx = (a.x + b.x) * 0.5; vec![pos2(mx, a.y), pos2(mx, b.y)] } (false, false) => { let my = (a.y + b.y) * 0.5; vec![pos2(a.x, my), pos2(b.x, my)] } (true, false) => vec![pos2(b.x, a.y)], (false, true) => vec![pos2(a.x, b.y)] };
            let mut v = vec![p0, a]; v.extend(mid); v.extend([b, p1]); simplify(v)
        }
    }
}
/// Drop repeated and collinear points.
fn simplify(v: Vec<Pos2>) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = vec![]; for p in v { if out.last().is_some_and(|l| l.distance(p) < 0.01) { continue; } if out.len() >= 2 { let (a, b) = (out[out.len() - 2], out[out.len() - 1]); if ((b - a).x * (p - b).y - (b - a).y * (p - b).x).abs() < 0.01 && (b - a).dot(p - b) >= 0.0 { out.pop(); } } out.push(p); } out
}

// ---- object makers (default looks) ---------------------------------------------------------------------------------------------------
pub fn sticky(at: Pos2, col: Col) -> Obj { Obj { kind: Kind::Sticky, x: at.x - 80.0, y: at.y - 80.0, w: 160.0, h: 160.0, fill: col, ..Obj::default() } }
pub fn text(at: Pos2, t: &str) -> Obj { Obj { kind: Kind::Text, x: at.x - 10.0, y: at.y - 14.0, w: 240.0, h: 32.0, text: t.into(), fill: NONE, ink: BONE, font: 20.0, align: 0, ..Obj::default() } }
pub fn shape(r: Rect, form: Form) -> Obj { Obj { kind: Kind::Shape, x: r.min.x, y: r.min.y, w: r.width(), h: r.height(), form, fill: SOOT, stroke: BONE2, ink: NONE, font: 16.0, ..Obj::default() } }
pub fn node(at: Pos2, t: &str, root: bool, col: Col) -> Obj {
    let w = (t.chars().count() as f32 * if root { 11.0 } else { 8.5 } + 36.0).clamp(90.0, 300.0);
    Obj { kind: Kind::Node, x: at.x, y: at.y, w, h: if root { 52.0 } else { 40.0 }, text: t.into(), fill: if root { col } else { SOOT }, stroke: col, font: if root { 20.0 } else { 15.0 }, bold: root, ..Obj::default() }
}
pub fn frame(r: Rect, name: &str) -> Obj { Obj { kind: Kind::Frame, x: r.min.x, y: r.min.y, w: r.width(), h: r.height(), text: name.into(), fill: FRAME_FILL, ..Obj::default() } }
pub fn stamp(at: Pos2, glyph: &str, col: Col) -> Obj { Obj { kind: Kind::Stamp, x: at.x - 24.0, y: at.y - 24.0, w: 48.0, h: 48.0, text: glyph.into(), fill: col, ..Obj::default() } }
/// A pen stroke from board points.
pub fn pen(points: &[Pos2], col: Col, width: f32, marker: bool) -> Option<Obj> {
    if points.is_empty() { return None; } let r = Rect::from_points(points); let (w, h) = (r.width().max(1.0), r.height().max(1.0));
    Some(Obj { kind: Kind::Pen, x: r.min.x, y: r.min.y, w, h, pts: points.iter().map(|p| [(p.x - r.min.x) / w, (p.y - r.min.y) / h]).collect(), stroke: col, stroke_w: width, marker, fill: NONE, ..Obj::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn connectors_follow_their_anchors() {
        let mut d = Doc::default(); let a = d.push(shape(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 60.0)), Form::Rect)); let b = d.push(shape(Rect::from_min_size(pos2(300.0, 0.0), vec2(100.0, 60.0)), Form::Ellipse));
        let c = d.link(End::on(a, Side::Auto), End::on(b, Side::Auto), false); let c = d.conn(c).unwrap().clone();
        let p = d.path(&c); assert_eq!(p.first().copied().map(|p| (p.x.round(), p.y.round())), Some((100.0, 30.0))); assert_eq!(p.last().copied().map(|p| (p.x.round(), p.y.round())), Some((300.0, 30.0)));
        // move b below a: the auto sides switch to bottom / top, and the path follows
        d.translate(&[b], vec2(-300.0, 200.0)); let p = d.path(&c); assert_eq!(p.first().map(|p| (p.x.round(), p.y.round())), Some((50.0, 60.0))); assert_eq!(p.last().map(|p| (p.x.round(), p.y.round())), Some((50.0, 200.0)));
        // fixed side and a turned object: the anchor turns with it
        let mut c2 = c.clone(); c2.a.side = Side::Right; d.get_mut(a).unwrap().rot = std::f32::consts::FRAC_PI_2; let p = d.path(&c2); let s = p[0]; assert!((s.x - 50.0).abs() < 0.5 && (s.y - 80.0).abs() < 0.5, "{s:?}");
        // a diamond's side anchor sits on its tip; a triangle's right anchor on the slanted edge
        let o = shape(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)), Form::Triangle); let (p, _) = o.anchor(Side::Right); assert!((p.x - 75.0).abs() < 0.5 && (p.y - 50.0).abs() < 0.5, "{p:?}");
        // elbow routes only make right angles
        let mut e = c.clone(); e.route = Route::Elbow; d.translate(&[b], vec2(200.0, 0.0)); let p = d.path(&e); assert!(p.windows(2).all(|w| (w[0].x - w[1].x).abs() < 0.01 || (w[0].y - w[1].y).abs() < 0.01), "{p:?}");
        // a free end follows only when everything it hangs on moves
        let f = d.link(End::on(a, Side::Auto), End::at(pos2(-200.0, 0.0)), false); d.translate(&[a], vec2(10.0, 0.0)); assert_eq!(d.conn(f).unwrap().b.x, -190.0);
        d.remove(&[a]); assert!(d.conn(f).is_none() && d.conns.len() == 0);
    }
    #[test] fn frames_contain_and_carry() {
        let mut d = Doc::default(); let f = d.push(frame(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)), "Frame"));
        let s = d.push(sticky(pos2(100.0, 100.0), PALETTE[3].1)); let out = d.push(sticky(pos2(600.0, 100.0), PALETTE[3].1)); assert_eq!((d.get(s).unwrap().frame, d.get(out).unwrap().frame), (f, 0));
        let moving = d.carried(&[f]); assert!(moving.contains(&s) && !moving.contains(&out)); d.translate(&moving, vec2(50.0, 0.0)); assert_eq!(d.get(s).unwrap().x, 70.0);
        // drag the outside sticky in, the inside one out
        d.translate(&[out], vec2(-450.0, 0.0)); d.translate(&[s], vec2(0.0, 900.0)); d.reparent(&[out, s]); assert_eq!((d.get(s).unwrap().frame, d.get(out).unwrap().frame), (0, f));
        // grow the frame over the lost sticky
        d.get_mut(f).unwrap().h = 1200.0; d.adopt(f); assert_eq!(d.get(s).unwrap().frame, f);
        // copy the frame: the copy holds copies of its contents
        let n = d.objs.len(); let clip = d.extract(&[f]); let new = d.paste(&clip, vec2(1000.0, 0.0)); assert_eq!(d.objs.len(), n * 2); let nf = new.iter().copied().find(|i| d.get(*i).unwrap().kind == Kind::Frame).unwrap(); assert_eq!(d.members(nf).len(), 2);
        d.remove(&[f]); assert_eq!(d.objs.len(), 3);
    }
    #[test] fn old_files_migrate() {
        let old = br#"{"items":[{"id":1,"x":10.0,"y":20.0,"w":170.0,"h":54.0,"text":"Root","kind":1,"color":0},{"id":2,"x":200.0,"y":20.0,"w":170.0,"h":54.0,"text":"Child","kind":0,"color":1},{"id":3,"x":0.0,"y":300.0,"w":160.0,"h":64.0,"text":"Loose","kind":0,"color":1},{"id":4,"x":0.0,"y":400.0,"w":160.0,"h":64.0,"text":"T","kind":4,"color":0}],"links":[{"a":1,"b":2}],"next":4}"#;
        let d = Doc::load(old).unwrap(); assert_eq!(d.version, VERSION); assert!(d.items.is_empty() && d.links.is_empty());
        let k = |id: u32| d.get(id).unwrap().kind; assert_eq!((k(1), k(2), k(3), k(4)), (Kind::Shape, Kind::Node, Kind::Sticky, Kind::Text)); assert_eq!(d.get(2).unwrap().fill, [176, 122, 40, 255]);
        assert_eq!(d.conns.len(), 1); assert!(d.conns[0].tree && d.next > 4); assert_eq!(d.children(1), vec![2]); assert_eq!(d.outline(), "- Root\n  - Child\n");
        // and the new format round-trips without the old fields
        let s = serde_json::to_string(&d).unwrap(); assert!(!s.contains("\"items\"")); assert_eq!(Doc::load(s.as_bytes()).unwrap(), d);
    }
    #[test] fn outline_round_trip_and_tidy() {
        let src = "- Game\n  - Art\n    - Sprites\n  - Code\n- Later\n"; let mut d = Doc::default(); let ids = d.import_outline(src, pos2(0.0, 0.0)); assert_eq!((ids.len(), d.conns.len()), (5, 3)); assert_eq!(d.outline(), src);
        let at = |t: &str| d.objs.iter().find(|o| o.text == t).unwrap().clone(); assert!(at("Art").x > at("Game").x + at("Game").w && at("Sprites").x > at("Art").x); assert!(at("Code").y > at("Art").y && at("Later").y > at("Code").y);
        let mid = (at("Art").center().y + at("Code").center().y) * 0.5; assert!((at("Game").center().y - mid).abs() < 1.0);
    }
    #[test] fn groups_order_align() {
        let mut d = Doc::default(); let ids: Vec<u32> = (0..3).map(|i| d.push(sticky(pos2(i as f32 * 300.0, i as f32 * 40.0), PALETTE[3].1))).collect();
        d.group(&ids[..2]); assert_eq!(d.with_groups(&[ids[0]]).len(), 2); d.ungroup(&ids); assert_eq!(d.with_groups(&[ids[0]]).len(), 1);
        d.reorder(&[ids[0]], 2); assert_eq!(d.objs.last().unwrap().id, ids[0]); d.reorder(&[ids[0]], -1); assert_eq!(d.objs[1].id, ids[0]);
        d.align(&ids, 3); assert!(ids.iter().all(|i| d.get(*i).unwrap().y == d.get(ids[0]).unwrap().y));
        d.get_mut(ids[1]).unwrap().x = 100.0; d.distribute(&ids, false); let xs: Vec<f32> = ids.iter().map(|i| d.get(*i).unwrap().x).collect(); assert!(((xs[1] - xs[0]) - (xs[2] - xs[1])).abs() < 0.01);
    }
}
