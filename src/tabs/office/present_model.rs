//! Present's deck model: a slide is a 1920 x 1080 canvas of objects (text boxes, shapes, pictures). Pure data and geometry, no egui, so
//! the editor, the exporters and the tests share it. Rotation is in degrees, clockwise on screen (y grows down).
use serde::{Deserialize, Serialize};

pub const SW: f32 = 1920.0;
pub const SH: f32 = 1080.0;
pub type P = [f32; 2];
/// x0, y0, x1, y1
pub type B = [f32; 4];

/// A colour: a slot of the deck theme (it follows theme changes) or a fixed RGBA.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Col { T(u8), C([u8; 4]) }
pub const NONE: Col = Col::C([0, 0, 0, 0]);
impl Col {
    pub fn rgba(self, th: &Theme) -> [u8; 4] { match self { Col::T(i) => { let c = th.c[(i as usize).min(4)]; [c[0], c[1], c[2], 255] } Col::C(c) => c } }
    pub fn visible(self, th: &Theme) -> bool { self.rgba(th)[3] > 0 }
}

pub struct Theme { pub name: &'static str, /** background, text, quiet text, accent, second accent */ pub c: [[u8; 3]; 5], /** title font (index into FONTS) */ pub font: u8 }
pub const THEMES: [Theme; 6] = [
    Theme { name: "Graphite", c: [[24, 25, 28], [236, 237, 240], [120, 124, 132], [240, 108, 38], [62, 66, 74]], font: 0 },
    Theme { name: "Paper", c: [[247, 246, 242], [28, 28, 30], [150, 150, 156], [196, 84, 24], [222, 216, 206]], font: 0 },
    Theme { name: "Ocean", c: [[14, 34, 52], [230, 240, 248], [110, 140, 165], [92, 200, 230], [36, 70, 98]], font: 0 },
    Theme { name: "Forest", c: [[20, 38, 30], [232, 240, 232], [110, 140, 120], [150, 214, 120], [44, 72, 56]], font: 0 },
    Theme { name: "Forge", c: [[28, 21, 19], [246, 236, 224], [150, 130, 119], [255, 122, 46], [72, 52, 44]], font: 1 },
    Theme { name: "Studio", c: [[255, 255, 255], [20, 22, 26], [120, 124, 132], [42, 150, 140], [228, 236, 236]], font: 0 },
];
pub const SLOTS: [&str; 5] = ["Background", "Text", "Quiet text", "Accent", "Second accent"];
pub fn theme(i: u8) -> &'static Theme { &THEMES[(i as usize).min(THEMES.len() - 1)] }
/// Text faces; "Theme" means the deck theme's title face.
pub const FONTS: [&str; 4] = ["Sans", "Display", "Mono", "Theme"];
pub fn face(font: u8, th: &Theme) -> u8 { if font >= 3 { th.font } else { font } }

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind { #[default] Text, Rect, Round, Ellipse, Triangle, Star, Line, Arrow, Image }
pub const SHAPES: [(Kind, &str); 7] = [(Kind::Rect, "Rectangle"), (Kind::Round, "Rounded rectangle"), (Kind::Ellipse, "Ellipse"), (Kind::Triangle, "Triangle"), (Kind::Star, "Star"), (Kind::Line, "Line"), (Kind::Arrow, "Arrow")];
impl Kind {
    pub fn is_line(self) -> bool { matches!(self, Kind::Line | Kind::Arrow) }
    pub fn holds_text(self) -> bool { !matches!(self, Kind::Line | Kind::Arrow | Kind::Image) }
    pub fn name(self) -> &'static str { match self { Kind::Text => "Text box", Kind::Image => "Picture", k => SHAPES.iter().find(|s| s.0 == k).map_or("Shape", |s| s.1) } }
}
pub const BUILDS: [&str; 4] = ["None", "Appear", "Fade in", "Fly in"];
pub const TRANSITIONS: [&str; 3] = ["None", "Fade", "Push"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
pub struct Obj {
    pub id: u64, pub kind: Kind, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub rot: f32,
    /** lines: the line runs bottom-left to top-right */ pub flip: bool, /** lines: start and end swapped (the arrow head points left) */ pub rev: bool,
    pub fill: Col, pub stroke: Col, pub stroke_w: f32,
    pub text: String, pub font: u8, pub size: f32, pub bold: bool, pub italic: bool, pub color: Col,
    /** 0 left, 1 centre, 2 right */ pub align: u8, /** 0 top, 1 middle, 2 bottom */ pub valign: u8, /** 0 none, 1 bullets, 2 numbers */ pub list: u8,
    /** picture: key into the deck's media */ pub media: String, /** objects with the same non-zero group move and select together */ pub group: u64,
    /** build-in: index into BUILDS */ pub build: u8, /** click number the build waits for (1 = first click) */ pub step: u32,
    /** layout placeholder: 0 none, 1 title, 2 subtitle, 3 body (shows a hint while empty) */ pub ph: u8,
}
impl Default for Obj {
    fn default() -> Self { Obj { id: 0, kind: Kind::Text, x: 0.0, y: 0.0, w: 600.0, h: 120.0, rot: 0.0, flip: false, rev: false, fill: NONE, stroke: NONE, stroke_w: 4.0,
        text: String::new(), font: 0, size: 40.0, bold: false, italic: false, color: Col::T(1), align: 0, valign: 0, list: 0, media: String::new(), group: 0, build: 0, step: 0, ph: 0 } }
}
pub const MIN: f32 = 8.0;
/// Local handle directions: nw, n, ne, e, se, s, sw, w.
pub const HX: [f32; 8] = [-1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0];
pub const HY: [f32; 8] = [-1.0, -1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0];

impl Obj {
    pub fn text_box(id: u64, b: B, text: &str, size: f32) -> Obj { Obj { id, x: b[0], y: b[1], w: b[2], h: b[3], text: text.into(), size, ..Default::default() } }
    pub fn shape(id: u64, kind: Kind, b: B) -> Obj {
        let line = kind.is_line();
        Obj { id, kind, x: b[0], y: b[1], w: b[2], h: b[3], fill: if line { NONE } else { Col::T(3) }, stroke: if line { Col::T(1) } else { NONE }, stroke_w: if line { 6.0 } else { 4.0 }, color: Col::T(0), align: 1, valign: 1, ..Default::default() }
    }
    pub fn center(&self) -> P { [self.x + self.w / 2.0, self.y + self.h / 2.0] }
    fn rot2(&self) -> (f32, f32) { let a = self.rot.to_radians(); (a.cos(), a.sin()) }
    /// A slide point in the object's frame: relative to its centre, unrotated.
    pub fn to_local(&self, p: P) -> P { let c = self.center(); let (co, si) = self.rot2(); let (dx, dy) = (p[0] - c[0], p[1] - c[1]); [dx * co + dy * si, -dx * si + dy * co] }
    pub fn to_world(&self, l: P) -> P { let c = self.center(); let (co, si) = self.rot2(); [c[0] + l[0] * co - l[1] * si, c[1] + l[0] * si + l[1] * co] }
    pub fn corners(&self) -> [P; 4] { let (w, h) = (self.w / 2.0, self.h / 2.0); [self.to_world([-w, -h]), self.to_world([w, -h]), self.to_world([w, h]), self.to_world([-w, h])] }
    pub fn aabb(&self) -> B {
        if self.kind.is_line() { return [self.x, self.y, self.x + self.w, self.y + self.h]; }
        let c = self.corners(); let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in c { b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]; } b
    }
    /// Start and end of a line or arrow.
    pub fn ends(&self) -> (P, P) {
        let (a, b) = if self.flip { ([self.x, self.y + self.h], [self.x + self.w, self.y]) } else { ([self.x, self.y], [self.x + self.w, self.y + self.h]) };
        if self.rev { (b, a) } else { (a, b) }
    }
    pub fn set_ends(&mut self, a: P, b: P) {
        self.rev = a[0] > b[0]; let (a, b) = if self.rev { (b, a) } else { (a, b) }; self.flip = b[1] < a[1];
        self.x = a[0]; self.w = b[0] - a[0]; self.y = a[1].min(b[1]); self.h = (b[1] - a[1]).abs(); self.rot = 0.0;
    }
    /// Is slide point `p` on the object (`tol` slide units of slack)?
    pub fn hit(&self, p: P, tol: f32) -> bool {
        if self.kind.is_line() { let (a, b) = self.ends(); return seg_dist(p, a, b) <= tol + self.stroke_w / 2.0; }
        let l = self.to_local(p); let (hw, hh) = (self.w / 2.0 + tol, self.h / 2.0 + tol);
        if self.kind == Kind::Ellipse { return (l[0] / hw).powi(2) + (l[1] / hh).powi(2) <= 1.0; }
        l[0].abs() <= hw && l[1].abs() <= hh
    }
    /// Points of a triangle or star in the local frame (for drawing and export).
    pub fn polygon(&self) -> Vec<P> {
        let (hw, hh) = (self.w / 2.0, self.h / 2.0);
        match self.kind {
            Kind::Triangle => vec![[0.0, -hh], [hw, hh], [-hw, hh]],
            Kind::Star => (0..10).map(|i| { let a = (i as f32 * 36.0 - 90.0).to_radians(); let r = if i % 2 == 0 { 1.0 } else { 0.42 }; [a.cos() * hw * r, a.sin() * hh * r + hh * 0.1] }).collect(),
            _ => vec![[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]],
        }
    }
}
pub fn seg_dist(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-6 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}
pub fn union(it: impl Iterator<Item = B>) -> Option<B> { it.fold(None, |acc: Option<B>, b| Some(match acc { None => b, Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] })) }
/// The topmost object under `p`.
pub fn hit_top(objs: &[Obj], p: P, tol: f32) -> Option<usize> { objs.iter().rposition(|o| o.hit(p, tol)) }
/// Objects touched by a marquee rectangle (Figma: touching is enough).
pub fn marquee(objs: &[Obj], r: B) -> Vec<u64> {
    let r = [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])];
    objs.iter().filter(|o| { let b = o.aabb(); b[0] <= r[2] && b[2] >= r[0] && b[1] <= r[3] && b[3] >= r[1] }).map(|o| o.id).collect()
}
/// `ids` plus every object grouped with one of them.
pub fn with_groups(objs: &[Obj], ids: &[u64]) -> Vec<u64> {
    let groups: Vec<u64> = objs.iter().filter(|o| ids.contains(&o.id) && o.group != 0).map(|o| o.group).collect();
    objs.iter().filter(|o| ids.contains(&o.id) || (o.group != 0 && groups.contains(&o.group))).map(|o| o.id).collect()
}

// ---- snapping -------------------------------------------------------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guide { pub vertical: bool, pub at: f32 }
/// Lines worth snapping to: the slide's edges and centre, and the edges and centres of every object not in `skip`.
pub fn snap_targets(objs: &[Obj], skip: &[u64]) -> (Vec<f32>, Vec<f32>) {
    let (mut xs, mut ys) = (vec![0.0, SW / 2.0, SW], vec![0.0, SH / 2.0, SH]);
    for o in objs.iter().filter(|o| !skip.contains(&o.id)) { let b = o.aabb(); xs.extend([b[0], (b[0] + b[2]) / 2.0, b[2]]); ys.extend([b[1], (b[1] + b[3]) / 2.0, b[3]]); }
    (xs, ys)
}
/// Closest target to `v` within `th`.
pub fn snap1(v: f32, ts: &[f32], th: f32) -> Option<f32> { ts.iter().copied().filter(|t| (t - v).abs() <= th).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())) }
/// How far to shift box `b` so one of its edges or its centre lands on a target, per axis, and the guides to show.
pub fn snap_box(b: B, xs: &[f32], ys: &[f32], th: f32) -> (f32, f32, Vec<Guide>) {
    let best = |vals: [f32; 3], ts: &[f32]| -> Option<(f32, f32)> { vals.iter().filter_map(|v| snap1(*v, ts, th).map(|t| (t - v, t))).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())) };
    let mut g = vec![]; let (mut dx, mut dy) = (0.0, 0.0);
    if let Some((d, t)) = best([b[0], (b[0] + b[2]) / 2.0, b[2]], xs) { dx = d; g.push(Guide { vertical: true, at: t }); }
    if let Some((d, t)) = best([b[1], (b[1] + b[3]) / 2.0, b[3]], ys) { dy = d; g.push(Guide { vertical: false, at: t }); }
    (dx, dy, g)
}

// ---- direct manipulation --------------------------------------------------------------------------------------------------------------
/// `o` resized by dragging handle `h` (see HX / HY) to slide point `p`; the opposite side stays put, also when rotated. `keep` keeps the
/// width : height ratio on corner handles.
pub fn resize(o: &Obj, h: usize, p: P, keep: bool) -> Obj {
    let l = o.to_local(p); let (hw, hh) = (o.w / 2.0, o.h / 2.0); let (sx, sy) = (HX[h], HY[h]);
    let span = |s: f32, half: f32, v: f32| -> (f32, f32) { if s == 0.0 { (-half, half) } else if s > 0.0 { (-half, v.max(-half + MIN)) } else { (v.min(half - MIN), half) } };
    let (mut x0, mut x1) = span(sx, hw, l[0]); let (mut y0, mut y1) = span(sy, hh, l[1]);
    if keep && sx != 0.0 && sy != 0.0 && o.h > 0.0 {
        let ar = o.w / o.h; let (w, ht) = (x1 - x0, y1 - y0);
        let (w, ht) = if w / ht > ar { (w, w / ar) } else { (ht * ar, ht) };
        if sx > 0.0 { x1 = x0 + w } else { x0 = x1 - w } if sy > 0.0 { y1 = y0 + ht } else { y0 = y1 - ht }
    }
    let c = o.to_world([(x0 + x1) / 2.0, (y0 + y1) / 2.0]); let mut n = o.clone();
    n.w = x1 - x0; n.h = y1 - y0; n.x = c[0] - n.w / 2.0; n.y = c[1] - n.h / 2.0; n
}
/// Objects scaled from box `b0` to box `b1` (resizing a multi-selection).
pub fn scale_all(orig: &[Obj], b0: B, b1: B) -> Vec<Obj> {
    let sx = (b1[2] - b1[0]) / (b0[2] - b0[0]).max(1e-3); let sy = (b1[3] - b1[1]) / (b0[3] - b0[1]).max(1e-3);
    let map = |p: P| [b1[0] + (p[0] - b0[0]) * sx, b1[1] + (p[1] - b0[1]) * sy];
    orig.iter().map(|o| { let mut n = o.clone();
        if o.kind.is_line() { let (a, b) = o.ends(); n.set_ends(map(a), map(b)); } else { let c = map(o.center()); n.w = (o.w * sx).max(MIN); n.h = (o.h * sy).max(MIN); n.x = c[0] - n.w / 2.0; n.y = c[1] - n.h / 2.0; }
        n }).collect()
}
/// Move every selected object (`how`: 0 left, 1 centre, 2 right, 3 top, 4 middle, 5 bottom) to the selection's box, or the slide when only
/// one object is selected.
pub fn align(objs: &mut [Obj], sel: &[u64], how: u8) {
    let to = if sel.len() < 2 { [0.0, 0.0, SW, SH] } else { match union(objs.iter().filter(|o| sel.contains(&o.id)).map(|o| o.aabb())) { Some(b) => b, None => return } };
    for o in objs.iter_mut().filter(|o| sel.contains(&o.id)) {
        let b = o.aabb();
        let d = match how { 0 => [to[0] - b[0], 0.0], 1 => [(to[0] + to[2] - b[0] - b[2]) / 2.0, 0.0], 2 => [to[2] - b[2], 0.0], 3 => [0.0, to[1] - b[1]], 4 => [0.0, (to[1] + to[3] - b[1] - b[3]) / 2.0], _ => [0.0, to[3] - b[3]] };
        o.x += d[0]; o.y += d[1];
    }
}
/// Equal gaps between the selected objects (3 or more), left to right or top to bottom; the outer two stay put.
pub fn distribute(objs: &mut [Obj], sel: &[u64], vertical: bool) {
    let a = if vertical { 1 } else { 0 };
    let mut v: Vec<(usize, B)> = objs.iter().enumerate().filter(|(_, o)| sel.contains(&o.id)).map(|(i, o)| (i, o.aabb())).collect(); if v.len() < 3 { return; }
    v.sort_by(|x, y| (x.1[a] + x.1[a + 2]).total_cmp(&(y.1[a] + y.1[a + 2])));
    let total: f32 = v.iter().map(|(_, b)| b[a + 2] - b[a]).sum(); let span = v[v.len() - 1].1[a + 2] - v[0].1[a];
    let gap = (span - total) / (v.len() - 1) as f32; let mut at = v[0].1[a];
    for (i, b) in v { let d = at - b[a]; if a == 0 { objs[i].x += d } else { objs[i].y += d } at += b[a + 2] - b[a] + gap; }
}
/// Stacking order: 1 forward, -1 backward, 2 to front, -2 to back.
pub fn reorder(objs: &mut Vec<Obj>, sel: &[u64], how: i8) {
    let n = objs.len(); let on = |o: &Obj| sel.contains(&o.id);
    match how {
        2 | -2 => { let (mut s, mut r): (Vec<Obj>, Vec<Obj>) = std::mem::take(objs).into_iter().partition(on); if how > 0 { r.append(&mut s); *objs = r; } else { s.append(&mut r); *objs = s; } }
        1 => { for i in (0..n.saturating_sub(1)).rev() { if on(&objs[i]) && !on(&objs[i + 1]) { objs.swap(i, i + 1); } } }
        _ => { for i in 1..n { if on(&objs[i]) && !on(&objs[i - 1]) { objs.swap(i, i - 1); } } }
    }
}
/// Copies of the selected objects moved by `off`, with fresh ids (and fresh group ids, so the copy is its own group).
pub fn duplicate(objs: &[Obj], sel: &[u64], next: &mut u64, off: f32) -> Vec<Obj> {
    let mut groups: Vec<(u64, u64)> = vec![];
    objs.iter().filter(|o| sel.contains(&o.id)).map(|o| { let mut n = o.clone(); *next += 1; n.id = *next; n.x += off; n.y += off;
        if o.group != 0 { n.group = match groups.iter().find(|g| g.0 == o.group) { Some(g) => g.1, None => { *next += 1; groups.push((o.group, *next)); *next } }; }
        n }).collect()
}
pub fn next_step(objs: &[Obj]) -> u32 { objs.iter().filter(|o| o.build > 0).map(|o| o.step).max().unwrap_or(0) + 1 }

// ---- slides and deck ------------------------------------------------------------------------------------------------------------------
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct Slide {
    pub objs: Vec<Obj>, pub notes: String, /** own background colour (None = the deck's) */ pub bg: Option<Col>, /** index into TRANSITIONS */ pub trans: u8,
    /** Markdown of decks made before 2026-11-17 (read once, then turned into text boxes) */ #[serde(skip_serializing)] pub text: String,
    #[serde(skip_serializing)] pub layout: u8,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
pub struct Deck { /** 0 = Markdown slides (old), 1 = object slides */ #[serde(default)] pub v: u32, pub slides: Vec<Slide>, pub theme: u8, /** master background colour (None = theme) */ pub bg: Option<Col>, /** master background picture (media key) */ pub bg_media: String, pub next_id: u64 }
impl Default for Deck { fn default() -> Self { let mut d = Deck { v: 1, slides: vec![], theme: 0, bg: None, bg_media: String::new(), next_id: 0 }; let s = d.slide_from_layout(0); d.slides.push(s); d } }
pub const LAYOUTS: [(&str, &str); 6] = [("Title", "Big centred title and a subtitle"), ("Title and content", "Heading with a list of points"), ("Section", "Starts a new part of the talk"),
    ("Two columns", "Heading and two lists side by side"), ("Title only", "Heading, the rest is yours"), ("Blank", "Nothing on it")];
impl Deck {
    pub fn fresh(&mut self) -> u64 { self.next_id += 1; self.next_id }
    pub fn slide_from_layout(&mut self, l: usize) -> Slide { Slide { objs: layout_objs(l, &mut self.next_id), ..Default::default() } }
    /// Turn decks from before 2026-11-17 (one Markdown text per slide) into object slides. Idempotent.
    pub fn migrate(&mut self) {
        if self.v < 1 { for i in 0..self.slides.len() { let (t, l) = (std::mem::take(&mut self.slides[i].text), self.slides[i].layout); let objs = from_markdown(&t, l, &mut self.next_id); self.slides[i].objs = objs; self.slides[i].layout = 0; } self.v = 1; }
        let top = self.slides.iter().flat_map(|s| s.objs.iter().map(|o| o.id.max(o.group))).max().unwrap_or(0); self.next_id = self.next_id.max(top);
        if self.slides.is_empty() { let s = self.slide_from_layout(0); self.slides.push(s); }
    }
    pub fn uses_media(&self) -> Vec<String> {
        let mut v: Vec<String> = self.slides.iter().flat_map(|s| s.objs.iter().filter(|o| !o.media.is_empty()).map(|o| o.media.clone())).collect();
        if !self.bg_media.is_empty() { v.push(self.bg_media.clone()); } v.sort(); v.dedup(); v
    }
}
fn ph(id: u64, b: B, kind: u8, size: f32) -> Obj {
    let mut o = Obj::text_box(id, b, "", size); o.ph = kind;
    if kind == 1 { o.bold = true; o.font = 3; } if kind == 2 { o.color = Col::T(2); } if kind == 3 { o.list = 1; } o
}
/// Placeholder objects of layout `l` (see LAYOUTS).
pub fn layout_objs(l: usize, next: &mut u64) -> Vec<Obj> {
    let mut id = || { *next += 1; *next };
    let mut v = vec![];
    match l {
        0 => { let mut t = ph(id(), [160.0, 300.0, 1600.0, 250.0], 1, 112.0); t.align = 1; t.valign = 2; let mut s = ph(id(), [160.0, 590.0, 1600.0, 140.0], 2, 48.0); s.align = 1; v.extend([t, s]); }
        1 | 3 | 4 => { let mut t = ph(id(), [120.0, 70.0, 1680.0, 170.0], 1, 76.0); t.valign = 1; v.push(t);
            if l == 1 { v.push(ph(id(), [120.0, 270.0, 1680.0, 720.0], 3, 44.0)); }
            if l == 3 { v.push(ph(id(), [120.0, 270.0, 820.0, 720.0], 3, 40.0)); v.push(ph(id(), [980.0, 270.0, 820.0, 720.0], 3, 40.0)); } }
        2 => { let mut bar = Obj::shape(id(), Kind::Rect, [120.0, 440.0, 16.0, 200.0]); bar.fill = Col::T(3); v.push(bar);
            let mut t = ph(id(), [180.0, 400.0, 1560.0, 190.0], 1, 100.0); t.valign = 2; let s = ph(id(), [180.0, 600.0, 1560.0, 110.0], 2, 42.0); v.extend([t, s]); }
        _ => {}
    }
    v
}
/// Move the slide's placeholders to layout `l`: empty placeholders the layout has no place for go, missing ones are added.
pub fn apply_layout(s: &mut Slide, l: usize, next: &mut u64) {
    let want = layout_objs(l, next); let mut used = vec![];
    for w in &want {
        if w.ph == 0 { continue; }
        if let Some(o) = s.objs.iter_mut().find(|o| o.ph == w.ph && !used.contains(&o.id)) { used.push(o.id); (o.x, o.y, o.w, o.h, o.size, o.align, o.valign) = (w.x, w.y, w.w, w.h, w.size, w.align, w.valign); }
        else { used.push(w.id); s.objs.push(w.clone()); }
    }
    s.objs.retain(|o| o.ph == 0 || used.contains(&o.id) || !o.text.is_empty());
    for w in want.into_iter().filter(|w| w.ph == 0) { s.objs.insert(0, w); }
}

// ---- reading the old Markdown slides --------------------------------------------------------------------------------------------------
/// (indent, 0 paragraph / 1 bullet / 2 numbered / 3 heading, number, text)
fn md_lines(src: &str) -> Vec<(usize, u8, String, String)> {
    let mut out: Vec<(usize, u8, String, String)> = vec![]; let mut code = false; let mut para = false;
    for line in src.lines() {
        let t = line.trim(); if t.starts_with("```") { code = !code; para = false; continue; }
        if code { out.push((0, 0, String::new(), line.to_string())); continue; }
        if t.is_empty() { para = false; continue; }
        let ind = ((line.len() - line.trim_start().len()) / 2).min(4); let hashes = t.bytes().take_while(|b| *b == b'#').count(); let digits = t.bytes().take_while(|b| b.is_ascii_digit()).count();
        let item = if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') { Some((0, 3, String::new(), t[hashes..].trim().to_string())) }
            else if t.len() >= 3 && (t.bytes().all(|b| b == b'-') || t.bytes().all(|b| b == b'*')) { para = false; continue; }
            else if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) { Some((ind, 1, String::new(), r.trim().to_string())) }
            else if let Some(r) = t.strip_prefix("> ") { Some((0, 0, String::new(), r.trim().to_string())) }
            else if (1..9).contains(&digits) && t[digits..].starts_with(". ") { Some((ind, 2, t[..digits].to_string(), t[digits + 2..].trim().to_string())) } else { None };
        match item { Some(i) => { para = false; out.push(i); } None => { if para { if let Some(l) = out.last_mut() { l.3.push(' '); l.3.push_str(t); } } else { out.push((0, 0, String::new(), t.to_string())); para = true; } } }
    }
    out
}
/// One old Markdown slide as a title box and a body box (old layouts: 0 title, 1 content, 2 centred).
pub fn from_markdown(src: &str, layout: u8, next: &mut u64) -> Vec<Obj> {
    let mut lines = md_lines(src); let title = if lines.first().is_some_and(|l| l.1 == 3) { Some(lines.remove(0).3) } else { None };
    let list = if !lines.is_empty() && lines.iter().all(|l| l.1 == 1) { 1 } else if !lines.is_empty() && lines.iter().all(|l| l.1 == 2) { 2 } else { 0 };
    let body: Vec<String> = lines.iter().map(|(ind, k, n, t)| { let tabs = "\t".repeat(*ind);
        if list > 0 { format!("{tabs}{t}") } else { match k { 1 => format!("{tabs}• {t}"), 2 => format!("{tabs}{n}. {t}"), 3 => format!("**{t}**"), _ => t.clone() } } }).collect();
    let body = body.join("\n"); let mut v = vec![]; let mut id = || { *next += 1; *next };
    let centred = layout != 1;
    let (tb, bb): (B, B) = match (layout, title.is_some()) { (0, true) => ([160.0, 300.0, 1600.0, 250.0], [160.0, 590.0, 1600.0, 380.0]), (1, true) => ([120.0, 70.0, 1680.0, 170.0], [120.0, 270.0, 1680.0, 720.0]),
        (_, true) => ([160.0, 160.0, 1600.0, 220.0], [160.0, 420.0, 1600.0, 560.0]), (_, false) => ([0.0; 4], [160.0, 140.0, 1600.0, 800.0]) };
    if let Some(t) = title { let mut o = ph(id(), tb, 1, if layout == 0 { 112.0 } else { 76.0 }); o.text = t; o.align = if centred { 1 } else { 0 }; o.valign = if layout == 1 { 1 } else { 2 }; v.push(o); }
    if !body.is_empty() { let mut o = ph(id(), bb, if layout == 0 { 2 } else { 3 }, if layout == 0 { 48.0 } else { 44.0 }); o.text = body; o.list = list; o.align = if centred && list == 0 { 1 } else { 0 }; v.push(o); }
    v
}

/// A line cut into runs: (text, 1 bold | 2 italic); `**` toggles bold, `*` italic (copied from the old Markdown reader, without code).
pub fn spans(text: &str) -> Vec<(String, u8)> {
    let c: Vec<char> = text.chars().collect(); let (mut out, mut cur, mut f, mut i) = (vec![], String::new(), 0u8, 0);
    while i < c.len() {
        let step = if c[i] == '*' && c.get(i + 1) == Some(&'*') { Some((1, 2)) } else if c[i] == '*' && c.get(i + 1).is_some_and(|n| !n.is_whitespace()) || (c[i] == '*' && f & 2 != 0) { Some((2, 1)) } else { None };
        match step { Some((bit, n)) => { if !cur.is_empty() { out.push((std::mem::take(&mut cur), f)); } f ^= bit; i += n; } None => { cur.push(c[i]); i += 1; } }
    }
    if !cur.is_empty() || out.is_empty() { out.push((cur, f)); }
    out
}
/// A paragraph's indent level (leading tabs) and its text.
pub fn indent(line: &str) -> (usize, &str) { let t = line.trim_start_matches('\t'); ((line.len() - t.len()).min(6), t) }

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f32, b: f32) -> bool { (a - b).abs() < 0.01 }
    #[test] fn hit_tests_follow_shape_and_rotation() {
        let mut o = Obj::shape(1, Kind::Rect, [100.0, 100.0, 200.0, 50.0]);
        assert!(o.hit([110.0, 110.0], 0.0) && !o.hit([90.0, 110.0], 0.0) && o.hit([95.0, 110.0], 6.0));
        o.rot = 90.0; assert!(o.hit([200.0, 30.0], 0.0) && !o.hit([110.0, 110.0], 0.0));   // now a tall box around (200, 125)
        let e = Obj::shape(2, Kind::Ellipse, [0.0, 0.0, 100.0, 100.0]); assert!(e.hit([50.0, 50.0], 0.0) && !e.hit([3.0, 3.0], 0.0));
        let mut l = Obj::shape(3, Kind::Line, [0.0; 4]); l.set_ends([100.0, 100.0], [0.0, 200.0]); let (a, b) = l.ends();
        assert_eq!((a, b), ([100.0, 100.0], [0.0, 200.0])); assert!(l.hit([50.0, 150.0], 0.0) && !l.hit([50.0, 100.0], 4.0));
        let objs = vec![Obj::shape(1, Kind::Rect, [0.0, 0.0, 100.0, 100.0]), Obj::shape(2, Kind::Rect, [50.0, 50.0, 100.0, 100.0])];
        assert_eq!(hit_top(&objs, [60.0, 60.0], 0.0), Some(1)); assert_eq!(hit_top(&objs, [10.0, 10.0], 0.0), Some(0)); assert_eq!(hit_top(&objs, [500.0, 10.0], 0.0), None);
        assert_eq!(marquee(&objs, [120.0, 120.0, 0.0, 0.0]), vec![1, 2]); assert_eq!(marquee(&objs, [140.0, 140.0, 300.0, 300.0]), vec![2]);
    }
    #[test] fn snapping_finds_centres_and_edges() {
        let objs = vec![Obj::shape(1, Kind::Rect, [100.0, 100.0, 200.0, 100.0]), Obj::shape(2, Kind::Rect, [0.0, 0.0, 10.0, 10.0])];
        let (xs, ys) = snap_targets(&objs, &[2]);
        let (dx, dy, g) = snap_box([SW / 2.0 - 52.0, 197.0, SW / 2.0 + 48.0, 297.0], &xs, &ys, 6.0);
        assert!(near(dx, 2.0) && near(dy, 3.0)); assert!(g.contains(&Guide { vertical: true, at: SW / 2.0 }) && g.contains(&Guide { vertical: false, at: 200.0 }));
        let (dx, _, g) = snap_box([500.0, 500.0, 600.0, 600.0], &xs, &ys, 6.0); assert!(dx == 0.0 && g.is_empty());
        assert_eq!(snap1(303.0, &xs, 6.0), Some(300.0));
    }
    #[test] fn resize_keeps_the_opposite_corner() {
        let o = Obj::shape(1, Kind::Rect, [100.0, 100.0, 200.0, 100.0]);
        let n = resize(&o, 4, [400.0, 300.0], false); assert!(near(n.x, 100.0) && near(n.y, 100.0) && near(n.w, 300.0) && near(n.h, 200.0));
        let n = resize(&o, 0, [150.0, 150.0], true); assert!(near(n.x + n.w, 300.0) && near(n.y + n.h, 200.0) && near(n.w / n.h, 2.0));
        let n = resize(&o, 3, [50.0, 0.0], false); assert!(near(n.w, MIN) && near(n.x, 100.0));
        let mut r = o.clone(); r.rot = 30.0; let fixed = r.to_world([-100.0, -50.0]);   // nw corner while dragging se
        let n = resize(&r, 4, r.to_world([150.0, 90.0]), false); let after = n.to_world([-n.w / 2.0, -n.h / 2.0]);
        assert!(near(fixed[0], after[0]) && near(fixed[1], after[1]) && near(n.w, 250.0) && near(n.h, 140.0));
    }
    #[test] fn arrange_align_distribute_group() {
        let mut objs: Vec<Obj> = (1..=3).map(|i| Obj::shape(i, Kind::Rect, [i as f32 * 100.0, i as f32 * 10.0, 50.0, 50.0])).collect();
        objs[2].x = 1000.0; distribute(&mut objs, &[1, 2, 3], false); assert!(near(objs[1].x, 550.0));
        align(&mut objs, &[1, 2], 3); assert!(near(objs[1].y, 10.0)); align(&mut objs, &[3], 1); assert!(near(objs[2].x, SW / 2.0 - 25.0));
        reorder(&mut objs, &[1], 1); assert_eq!(objs.iter().map(|o| o.id).collect::<Vec<_>>(), vec![2, 1, 3]); reorder(&mut objs, &[3], -2); assert_eq!(objs[0].id, 3); reorder(&mut objs, &[3, 2], 2); assert_eq!(objs[0].id, 1);
        objs[0].group = 9; objs[1].group = 9; assert_eq!(with_groups(&objs, &[objs[0].id]).len(), 2);
        let mut next = 20; let d = duplicate(&objs, &[objs[0].id, objs[1].id], &mut next, 10.0); assert!(d.iter().all(|o| o.id > 20 && o.group == d[0].group && o.group != 9));
    }
    #[test] fn old_markdown_decks_become_text_boxes() {
        let old = r##"{"slides":[{"text":"# Ferry Lights\n\nA visual novel pitch","notes":"hi","layout":0},{"text":"# The hook\n\n- One night\n  - inner\n- Gifts","notes":"","layout":1},{"text":"Just **words**\nmore","notes":"","layout":2}],"theme":2}"##;
        let mut d: Deck = serde_json::from_str(old).unwrap(); assert_eq!(d.v, 0); d.migrate();
        assert_eq!(d.theme, 2); assert_eq!(d.slides[0].notes, "hi"); let s0 = &d.slides[0].objs; assert_eq!((s0[0].text.as_str(), s0[0].ph, s0[1].text.as_str()), ("Ferry Lights", 1, "A visual novel pitch"));
        let b = &d.slides[1].objs[1]; assert_eq!((b.list, b.text.as_str()), (1, "One night\n\tinner\nGifts"));
        assert_eq!(d.slides[2].objs.len(), 1); assert_eq!(d.slides[2].objs[0].text, "Just **words** more");
        let ids: Vec<u64> = d.slides.iter().flat_map(|s| s.objs.iter().map(|o| o.id)).collect(); assert!(ids.iter().all(|i| *i <= d.next_id));
        let again = serde_json::to_string(&d).unwrap(); let mut d2: Deck = serde_json::from_str(&again).unwrap(); d2.migrate(); assert_eq!(d2, d);
        assert_eq!(spans("a **b** *c*"), vec![("a ".into(), 0), ("b".into(), 1), (" ".into(), 0), ("c".into(), 2)]);
    }
    #[test] fn layouts_keep_text_when_switching() {
        let mut d = Deck::default(); let mut s = d.slide_from_layout(1); s.objs[0].text = "Hello".into();
        let mut n = d.next_id; apply_layout(&mut s, 5, &mut n); assert_eq!(s.objs.len(), 1); apply_layout(&mut s, 3, &mut n);
        assert_eq!(s.objs.iter().filter(|o| o.ph == 3).count(), 2); assert_eq!(s.objs.iter().find(|o| o.ph == 1).unwrap().text, "Hello");
    }
}
