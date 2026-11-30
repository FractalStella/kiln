use serde::{Deserialize, Serialize};

pub const SW: f32 = 1920.0;
pub const SH: f32 = 1080.0;
pub type P = [f32; 2];
pub type B = [f32; 4];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Col {
    T(u8),
    C([u8; 4]),
}
pub const NONE: Col = Col::C([0, 0, 0, 0]);
impl Col {
    pub fn rgba(self, th: &Theme) -> [u8; 4] {
        match self {
            Col::T(i) => {
                let c = th.c[(i as usize).min(4)];
                [c[0], c[1], c[2], 255]
            }
            Col::C(c) => c,
        }
    }
    pub fn visible(self, th: &Theme) -> bool {
        self.rgba(th)[3] > 0
    }
}

pub struct Theme {
    pub name: &'static str,
    pub c: [[u8; 3]; 5],
    pub font: u8,
}
pub const THEMES: [Theme; 6] = [
    Theme { name: "Graphite", c: [[24, 25, 28], [236, 237, 240], [120, 124, 132], [240, 108, 38], [62, 66, 74]], font: 0 },
    Theme { name: "Paper", c: [[247, 246, 242], [28, 28, 30], [150, 150, 156], [196, 84, 24], [222, 216, 206]], font: 0 },
    Theme { name: "Ocean", c: [[14, 34, 52], [230, 240, 248], [110, 140, 165], [92, 200, 230], [36, 70, 98]], font: 0 },
    Theme { name: "Forest", c: [[20, 38, 30], [232, 240, 232], [110, 140, 120], [150, 214, 120], [44, 72, 56]], font: 0 },
    Theme { name: "Forge", c: [[28, 21, 19], [246, 236, 224], [150, 130, 119], [255, 122, 46], [72, 52, 44]], font: 1 },
    Theme { name: "Studio", c: [[255, 255, 255], [20, 22, 26], [120, 124, 132], [42, 150, 140], [228, 236, 236]], font: 0 },
];
pub const SLOTS: [&str; 5] = ["Background", "Text", "Quiet text", "Accent", "Second accent"];
pub fn theme(i: u8) -> &'static Theme {
    &THEMES[(i as usize).min(THEMES.len() - 1)]
}
pub const FONTS: [&str; 4] = ["Sans", "Display", "Mono", "Theme"];
pub fn face(font: u8, th: &Theme) -> u8 {
    if font >= 3 { th.font } else { font }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Text,
    Rect,
    Round,
    Ellipse,
    Triangle,
    Star,
    Line,
    Arrow,
    Image,
}
pub const SHAPES: [(Kind, &str); 7] = [
    (Kind::Rect, "Rectangle"),
    (Kind::Round, "Rounded rectangle"),
    (Kind::Ellipse, "Ellipse"),
    (Kind::Triangle, "Triangle"),
    (Kind::Star, "Star"),
    (Kind::Line, "Line"),
    (Kind::Arrow, "Arrow"),
];
impl Kind {
    pub fn is_line(self) -> bool {
        matches!(self, Kind::Line | Kind::Arrow)
    }
    pub fn holds_text(self) -> bool {
        !matches!(self, Kind::Line | Kind::Arrow | Kind::Image)
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Text => "Text box",
            Kind::Image => "Picture",
            k => SHAPES.iter().find(|s| s.0 == k).map_or("Shape", |s| s.1),
        }
    }
}
pub const BUILDS: [&str; 4] = ["None", "Appear", "Fade in", "Fly in"];
pub const TRANSITIONS: [&str; 7] = ["None", "Fade", "Push", "Wipe", "Zoom", "Rise", "Through black"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Obj {
    pub id: u64,
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rot: f32,
    pub flip: bool,
    pub rev: bool,
    pub fill: Col,
    pub stroke: Col,
    pub stroke_w: f32,
    pub text: String,
    pub font: u8,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Col,
    pub align: u8,
    pub valign: u8,
    pub list: u8,
    pub media: String,
    pub group: u64,
    pub build: u8,
    pub step: u32,
    pub ph: u8,
}
impl Default for Obj {
    fn default() -> Self {
        Obj {
            id: 0,
            kind: Kind::Text,
            x: 0.0,
            y: 0.0,
            w: 600.0,
            h: 120.0,
            rot: 0.0,
            flip: false,
            rev: false,
            fill: NONE,
            stroke: NONE,
            stroke_w: 4.0,
            text: String::new(),
            font: 0,
            size: 40.0,
            bold: false,
            italic: false,
            color: Col::T(1),
            align: 0,
            valign: 0,
            list: 0,
            media: String::new(),
            group: 0,
            build: 0,
            step: 0,
            ph: 0,
        }
    }
}
pub const MIN: f32 = 8.0;
pub const HX: [f32; 8] = [-1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0];
pub const HY: [f32; 8] = [-1.0, -1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0];

impl Obj {
    pub fn text_box(id: u64, b: B, text: &str, size: f32) -> Obj {
        Obj { id, x: b[0], y: b[1], w: b[2], h: b[3], text: text.into(), size, ..Default::default() }
    }
    pub fn shape(id: u64, kind: Kind, b: B) -> Obj {
        let line = kind.is_line();
        Obj {
            id,
            kind,
            x: b[0],
            y: b[1],
            w: b[2],
            h: b[3],
            fill: if line { NONE } else { Col::T(3) },
            stroke: if line { Col::T(1) } else { NONE },
            stroke_w: if line { 6.0 } else { 4.0 },
            color: Col::T(0),
            align: 1,
            valign: 1,
            ..Default::default()
        }
    }
    pub fn center(&self) -> P {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }
    fn rot2(&self) -> (f32, f32) {
        let a = self.rot.to_radians();
        (a.cos(), a.sin())
    }
    pub fn to_local(&self, p: P) -> P {
        let c = self.center();
        let (co, si) = self.rot2();
        let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
        [dx * co + dy * si, -dx * si + dy * co]
    }
    pub fn to_world(&self, l: P) -> P {
        let c = self.center();
        let (co, si) = self.rot2();
        [c[0] + l[0] * co - l[1] * si, c[1] + l[0] * si + l[1] * co]
    }
    pub fn corners(&self) -> [P; 4] {
        let (w, h) = (self.w / 2.0, self.h / 2.0);
        [self.to_world([-w, -h]), self.to_world([w, -h]), self.to_world([w, h]), self.to_world([-w, h])]
    }
    pub fn aabb(&self) -> B {
        if self.kind.is_line() {
            return [self.x, self.y, self.x + self.w, self.y + self.h];
        }
        let c = self.corners();
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in c {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
        b
    }
    pub fn ends(&self) -> (P, P) {
        let (a, b) = if self.flip {
            ([self.x, self.y + self.h], [self.x + self.w, self.y])
        } else {
            ([self.x, self.y], [self.x + self.w, self.y + self.h])
        };
        if self.rev { (b, a) } else { (a, b) }
    }
    pub fn set_ends(&mut self, a: P, b: P) {
        self.rev = a[0] > b[0];
        let (a, b) = if self.rev { (b, a) } else { (a, b) };
        self.flip = b[1] < a[1];
        self.x = a[0];
        self.w = b[0] - a[0];
        self.y = a[1].min(b[1]);
        self.h = (b[1] - a[1]).abs();
        self.rot = 0.0;
    }
    pub fn hit(&self, p: P, tol: f32) -> bool {
        if self.kind.is_line() {
            let (a, b) = self.ends();
            return seg_dist(p, a, b) <= tol + self.stroke_w / 2.0;
        }
        let l = self.to_local(p);
        let (hw, hh) = (self.w / 2.0 + tol, self.h / 2.0 + tol);
        if self.kind == Kind::Ellipse {
            return (l[0] / hw).powi(2) + (l[1] / hh).powi(2) <= 1.0;
        }
        l[0].abs() <= hw && l[1].abs() <= hh
    }
    pub fn polygon(&self) -> Vec<P> {
        let (hw, hh) = (self.w / 2.0, self.h / 2.0);
        match self.kind {
            Kind::Triangle => vec![[0.0, -hh], [hw, hh], [-hw, hh]],
            Kind::Star => (0..10)
                .map(|i| {
                    let a = (i as f32 * 36.0 - 90.0).to_radians();
                    let r = if i % 2 == 0 { 1.0 } else { 0.42 };
                    [a.cos() * hw * r, a.sin() * hh * r + hh * 0.1]
                })
                .collect(),
            _ => vec![[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]],
        }
    }
}
pub fn seg_dist(p: P, a: P, b: P) -> f32 {
    crate::geom::segment_distance(p, a, b)
}
pub fn union(it: impl Iterator<Item = B>) -> Option<B> {
    it.fold(None, |acc: Option<B>, b| {
        Some(match acc {
            None => b,
            Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
        })
    })
}
pub fn hit_top(objs: &[Obj], p: P, tol: f32) -> Option<usize> {
    objs.iter().rposition(|o| o.hit(p, tol))
}
pub fn marquee(objs: &[Obj], r: B) -> Vec<u64> {
    let r = [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])];
    objs.iter()
        .filter(|o| {
            let b = o.aabb();
            b[0] <= r[2] && b[2] >= r[0] && b[1] <= r[3] && b[3] >= r[1]
        })
        .map(|o| o.id)
        .collect()
}
pub fn with_groups(objs: &[Obj], ids: &[u64]) -> Vec<u64> {
    let groups: Vec<u64> = objs.iter().filter(|o| ids.contains(&o.id) && o.group != 0).map(|o| o.group).collect();
    objs.iter().filter(|o| ids.contains(&o.id) || (o.group != 0 && groups.contains(&o.group))).map(|o| o.id).collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guide {
    pub vertical: bool,
    pub at: f32,
}
pub fn snap_targets(objs: &[Obj], skip: &[u64]) -> (Vec<f32>, Vec<f32>) {
    let (mut xs, mut ys) = (vec![0.0, SW / 2.0, SW], vec![0.0, SH / 2.0, SH]);
    for o in objs.iter().filter(|o| !skip.contains(&o.id)) {
        let b = o.aabb();
        xs.extend([b[0], (b[0] + b[2]) / 2.0, b[2]]);
        ys.extend([b[1], (b[1] + b[3]) / 2.0, b[3]]);
    }
    (xs, ys)
}
pub fn snap1(v: f32, ts: &[f32], th: f32) -> Option<f32> {
    ts.iter().copied().filter(|t| (t - v).abs() <= th).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
}
pub fn snap_box(b: B, xs: &[f32], ys: &[f32], th: f32) -> (f32, f32, Vec<Guide>) {
    let best = |vals: [f32; 3], ts: &[f32]| -> Option<(f32, f32)> {
        vals.iter().filter_map(|v| snap1(*v, ts, th).map(|t| (t - v, t))).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    };
    let mut g = vec![];
    let (mut dx, mut dy) = (0.0, 0.0);
    if let Some((d, t)) = best([b[0], (b[0] + b[2]) / 2.0, b[2]], xs) {
        dx = d;
        g.push(Guide { vertical: true, at: t });
    }
    if let Some((d, t)) = best([b[1], (b[1] + b[3]) / 2.0, b[3]], ys) {
        dy = d;
        g.push(Guide { vertical: false, at: t });
    }
    (dx, dy, g)
}

pub fn resize(o: &Obj, h: usize, p: P, keep: bool) -> Obj {
    let l = o.to_local(p);
    let (hw, hh) = (o.w / 2.0, o.h / 2.0);
    let (sx, sy) = (HX[h], HY[h]);
    let span = |s: f32, half: f32, v: f32| -> (f32, f32) {
        if s == 0.0 {
            (-half, half)
        } else if s > 0.0 {
            (-half, v.max(-half + MIN))
        } else {
            (v.min(half - MIN), half)
        }
    };
    let (mut x0, mut x1) = span(sx, hw, l[0]);
    let (mut y0, mut y1) = span(sy, hh, l[1]);
    if keep && sx != 0.0 && sy != 0.0 && o.h > 0.0 {
        let ar = o.w / o.h;
        let (w, ht) = (x1 - x0, y1 - y0);
        let (w, ht) = if w / ht > ar { (w, w / ar) } else { (ht * ar, ht) };
        if sx > 0.0 {
            x1 = x0 + w
        } else {
            x0 = x1 - w
        }
        if sy > 0.0 { y1 = y0 + ht } else { y0 = y1 - ht }
    }
    let c = o.to_world([(x0 + x1) / 2.0, (y0 + y1) / 2.0]);
    let mut n = o.clone();
    n.w = x1 - x0;
    n.h = y1 - y0;
    n.x = c[0] - n.w / 2.0;
    n.y = c[1] - n.h / 2.0;
    n
}
pub fn align(objs: &mut [Obj], sel: &[u64], how: u8) {
    let to = if sel.len() < 2 {
        [0.0, 0.0, SW, SH]
    } else {
        match union(objs.iter().filter(|o| sel.contains(&o.id)).map(|o| o.aabb())) {
            Some(b) => b,
            None => return,
        }
    };
    for o in objs.iter_mut().filter(|o| sel.contains(&o.id)) {
        let b = o.aabb();
        let d = match how {
            0 => [to[0] - b[0], 0.0],
            1 => [(to[0] + to[2] - b[0] - b[2]) / 2.0, 0.0],
            2 => [to[2] - b[2], 0.0],
            3 => [0.0, to[1] - b[1]],
            4 => [0.0, (to[1] + to[3] - b[1] - b[3]) / 2.0],
            _ => [0.0, to[3] - b[3]],
        };
        o.x += d[0];
        o.y += d[1];
    }
}
pub fn distribute(objs: &mut [Obj], sel: &[u64], vertical: bool) {
    let a = if vertical { 1 } else { 0 };
    let mut v: Vec<(usize, B)> = objs.iter().enumerate().filter(|(_, o)| sel.contains(&o.id)).map(|(i, o)| (i, o.aabb())).collect();
    if v.len() < 3 {
        return;
    }
    v.sort_by(|x, y| (x.1[a] + x.1[a + 2]).total_cmp(&(y.1[a] + y.1[a + 2])));
    let total: f32 = v.iter().map(|(_, b)| b[a + 2] - b[a]).sum();
    let span = v[v.len() - 1].1[a + 2] - v[0].1[a];
    let gap = (span - total) / (v.len() - 1) as f32;
    let mut at = v[0].1[a];
    for (i, b) in v {
        let d = at - b[a];
        if a == 0 {
            objs[i].x += d
        } else {
            objs[i].y += d
        }
        at += b[a + 2] - b[a] + gap;
    }
}
pub fn reorder(objs: &mut Vec<Obj>, sel: &[u64], how: i8) {
    let n = objs.len();
    let on = |o: &Obj| sel.contains(&o.id);
    match how {
        2 | -2 => {
            let (mut s, mut r): (Vec<Obj>, Vec<Obj>) = std::mem::take(objs).into_iter().partition(on);
            if how > 0 {
                r.append(&mut s);
                *objs = r;
            } else {
                s.append(&mut r);
                *objs = s;
            }
        }
        1 => {
            for i in (0..n.saturating_sub(1)).rev() {
                if on(&objs[i]) && !on(&objs[i + 1]) {
                    objs.swap(i, i + 1);
                }
            }
        }
        _ => {
            for i in 1..n {
                if on(&objs[i]) && !on(&objs[i - 1]) {
                    objs.swap(i, i - 1);
                }
            }
        }
    }
}
pub fn duplicate(objs: &[Obj], sel: &[u64], next: &mut u64, off: f32) -> Vec<Obj> {
    let mut groups: Vec<(u64, u64)> = vec![];
    objs.iter()
        .filter(|o| sel.contains(&o.id))
        .map(|o| {
            let mut n = o.clone();
            *next += 1;
            n.id = *next;
            n.x += off;
            n.y += off;
            if o.group != 0 {
                n.group = match groups.iter().find(|g| g.0 == o.group) {
                    Some(g) => g.1,
                    None => {
                        *next += 1;
                        groups.push((o.group, *next));
                        *next
                    }
                };
            }
            n
        })
        .collect()
}
pub fn next_step(objs: &[Obj]) -> u32 {
    objs.iter().filter(|o| o.build > 0).map(|o| o.step).max().unwrap_or(0) + 1
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Slide {
    pub objs: Vec<Obj>,
    pub notes: String,
    pub bg: Option<Col>,
    pub trans: u8,
    #[serde(skip_serializing)]
    pub text: String,
    #[serde(skip_serializing)]
    pub layout: u8,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Deck {
    #[serde(default)]
    pub v: u32,
    pub slides: Vec<Slide>,
    pub theme: u8,
    pub bg: Option<Col>,
    pub bg_media: String,
    pub next_id: u64,
}
impl Default for Deck {
    fn default() -> Self {
        let mut d = Deck { v: 1, slides: vec![], theme: 0, bg: None, bg_media: String::new(), next_id: 0 };
        let s = d.slide_from_layout(0);
        d.slides.push(s);
        d
    }
}
pub const LAYOUTS: [(&str, &str); 6] = [
    ("Title", "Big centred title and a subtitle"),
    ("Title and content", "Heading with a list of points"),
    ("Section", "Starts a new part of the talk"),
    ("Two columns", "Heading and two lists side by side"),
    ("Title only", "Heading, the rest is yours"),
    ("Blank", "Nothing on it"),
];
impl Deck {
    pub fn fresh(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
    pub fn slide_from_layout(&mut self, l: usize) -> Slide {
        Slide { objs: layout_objs(l, &mut self.next_id), ..Default::default() }
    }
    pub fn migrate(&mut self) {
        if self.v < 1 {
            for i in 0..self.slides.len() {
                let (t, l) = (std::mem::take(&mut self.slides[i].text), self.slides[i].layout);
                let objs = from_markdown(&t, l, &mut self.next_id);
                self.slides[i].objs = objs;
                self.slides[i].layout = 0;
            }
            self.v = 1;
        }
        let top = self.slides.iter().flat_map(|s| s.objs.iter().map(|o| o.id.max(o.group))).max().unwrap_or(0);
        self.next_id = self.next_id.max(top);
        if self.slides.is_empty() {
            let s = self.slide_from_layout(0);
            self.slides.push(s);
        }
    }
    pub fn uses_media(&self) -> Vec<String> {
        let mut v: Vec<String> =
            self.slides.iter().flat_map(|s| s.objs.iter().filter(|o| !o.media.is_empty()).map(|o| o.media.clone())).collect();
        if !self.bg_media.is_empty() {
            v.push(self.bg_media.clone());
        }
        v.sort();
        v.dedup();
        v
    }
}
fn ph(id: u64, b: B, kind: u8, size: f32) -> Obj {
    let mut o = Obj::text_box(id, b, "", size);
    o.ph = kind;
    if kind == 1 {
        o.bold = true;
        o.font = 3;
    }
    if kind == 2 {
        o.color = Col::T(2);
    }
    if kind == 3 {
        o.list = 1;
    }
    o
}
pub fn layout_objs(l: usize, next: &mut u64) -> Vec<Obj> {
    let mut id = || {
        *next += 1;
        *next
    };
    let mut v = vec![];
    match l {
        0 => {
            let mut t = ph(id(), [160.0, 300.0, 1600.0, 250.0], 1, 112.0);
            t.align = 1;
            t.valign = 2;
            let mut s = ph(id(), [160.0, 590.0, 1600.0, 140.0], 2, 48.0);
            s.align = 1;
            v.extend([t, s]);
        }
        1 | 3 | 4 => {
            let mut t = ph(id(), [120.0, 70.0, 1680.0, 170.0], 1, 76.0);
            t.valign = 1;
            v.push(t);
            if l == 1 {
                v.push(ph(id(), [120.0, 270.0, 1680.0, 720.0], 3, 44.0));
            }
            if l == 3 {
                v.push(ph(id(), [120.0, 270.0, 820.0, 720.0], 3, 40.0));
                v.push(ph(id(), [980.0, 270.0, 820.0, 720.0], 3, 40.0));
            }
        }
        2 => {
            let mut bar = Obj::shape(id(), Kind::Rect, [120.0, 440.0, 16.0, 200.0]);
            bar.fill = Col::T(3);
            v.push(bar);
            let mut t = ph(id(), [180.0, 400.0, 1560.0, 190.0], 1, 100.0);
            t.valign = 2;
            let s = ph(id(), [180.0, 600.0, 1560.0, 110.0], 2, 42.0);
            v.extend([t, s]);
        }
        _ => {}
    }
    v
}
pub fn apply_layout(s: &mut Slide, l: usize, next: &mut u64) {
    let want = layout_objs(l, next);
    let mut used = vec![];
    for w in &want {
        if w.ph == 0 {
            continue;
        }
        if let Some(o) = s.objs.iter_mut().find(|o| o.ph == w.ph && !used.contains(&o.id)) {
            used.push(o.id);
            (o.x, o.y, o.w, o.h, o.size, o.align, o.valign) = (w.x, w.y, w.w, w.h, w.size, w.align, w.valign);
        } else {
            used.push(w.id);
            s.objs.push(w.clone());
        }
    }
    s.objs.retain(|o| o.ph == 0 || used.contains(&o.id) || !o.text.is_empty());
    for w in want.into_iter().filter(|w| w.ph == 0) {
        s.objs.insert(0, w);
    }
}

fn md_lines(src: &str) -> Vec<(usize, u8, String, String)> {
    let mut out: Vec<(usize, u8, String, String)> = vec![];
    let mut code = false;
    let mut para = false;
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            code = !code;
            para = false;
            continue;
        }
        if code {
            out.push((0, 0, String::new(), line.to_string()));
            continue;
        }
        if t.is_empty() {
            para = false;
            continue;
        }
        let ind = ((line.len() - line.trim_start().len()) / 2).min(4);
        let hashes = t.bytes().take_while(|b| *b == b'#').count();
        let digits = t.bytes().take_while(|b| b.is_ascii_digit()).count();
        let item = if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            Some((0, 3, String::new(), t[hashes..].trim().to_string()))
        } else if t.len() >= 3 && (t.bytes().all(|b| b == b'-') || t.bytes().all(|b| b == b'*')) {
            para = false;
            continue;
        } else if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
            Some((ind, 1, String::new(), r.trim().to_string()))
        } else if let Some(r) = t.strip_prefix("> ") {
            Some((0, 0, String::new(), r.trim().to_string()))
        } else if (1..9).contains(&digits) && t[digits..].starts_with(". ") {
            Some((ind, 2, t[..digits].to_string(), t[digits + 2..].trim().to_string()))
        } else {
            None
        };
        match item {
            Some(i) => {
                para = false;
                out.push(i);
            }
            None => {
                if para {
                    if let Some(l) = out.last_mut() {
                        l.3.push(' ');
                        l.3.push_str(t);
                    }
                } else {
                    out.push((0, 0, String::new(), t.to_string()));
                    para = true;
                }
            }
        }
    }
    out
}
pub fn from_markdown(src: &str, layout: u8, next: &mut u64) -> Vec<Obj> {
    let mut lines = md_lines(src);
    let title = if lines.first().is_some_and(|l| l.1 == 3) { Some(lines.remove(0).3) } else { None };
    let list = if !lines.is_empty() && lines.iter().all(|l| l.1 == 1) {
        1
    } else if !lines.is_empty() && lines.iter().all(|l| l.1 == 2) {
        2
    } else {
        0
    };
    let body: Vec<String> = lines
        .iter()
        .map(|(ind, k, n, t)| {
            let tabs = "\t".repeat(*ind);
            if list > 0 {
                format!("{tabs}{t}")
            } else {
                match k {
                    1 => format!("{tabs}• {t}"),
                    2 => format!("{tabs}{n}. {t}"),
                    3 => format!("**{t}**"),
                    _ => t.clone(),
                }
            }
        })
        .collect();
    let body = body.join("\n");
    let mut v = vec![];
    let mut id = || {
        *next += 1;
        *next
    };
    let centred = layout != 1;
    let (tb, bb): (B, B) = match (layout, title.is_some()) {
        (0, true) => ([160.0, 300.0, 1600.0, 250.0], [160.0, 590.0, 1600.0, 380.0]),
        (1, true) => ([120.0, 70.0, 1680.0, 170.0], [120.0, 270.0, 1680.0, 720.0]),
        (_, true) => ([160.0, 160.0, 1600.0, 220.0], [160.0, 420.0, 1600.0, 560.0]),
        (_, false) => ([0.0; 4], [160.0, 140.0, 1600.0, 800.0]),
    };
    if let Some(t) = title {
        let mut o = ph(id(), tb, 1, if layout == 0 { 112.0 } else { 76.0 });
        o.text = t;
        o.align = if centred { 1 } else { 0 };
        o.valign = if layout == 1 { 1 } else { 2 };
        v.push(o);
    }
    if !body.is_empty() {
        let mut o = ph(id(), bb, if layout == 0 { 2 } else { 3 }, if layout == 0 { 48.0 } else { 44.0 });
        o.text = body;
        o.list = list;
        o.align = if centred && list == 0 { 1 } else { 0 };
        v.push(o);
    }
    v
}

pub fn spans(text: &str) -> Vec<(String, u8)> {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut cur, mut f, mut i) = (vec![], String::new(), 0u8, 0);
    while i < c.len() {
        let step = if c[i] == '*' && c.get(i + 1) == Some(&'*') {
            Some((1, 2))
        } else if c[i] == '*' && c.get(i + 1).is_some_and(|n| !n.is_whitespace()) || (c[i] == '*' && f & 2 != 0) {
            Some((2, 1))
        } else {
            None
        };
        match step {
            Some((bit, n)) => {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), f));
                }
                f ^= bit;
                i += n;
            }
            None => {
                cur.push(c[i]);
                i += 1;
            }
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push((cur, f));
    }
    out
}
pub fn indent(line: &str) -> (usize, &str) {
    let t = line.trim_start_matches('\t');
    ((line.len() - t.len()).min(6), t)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/office/present_model/tests.rs"]
mod tests;
