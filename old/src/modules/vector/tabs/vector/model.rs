use eframe::egui::{Pos2, Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};

pub type P = [f32; 2];
pub fn v(p: P) -> Vec2 {
    vec2(p[0], p[1])
}
pub fn a(p: Vec2) -> P {
    [p.x, p.y]
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Anchor {
    pub p: P,
    pub i: P,
    pub o: P,
}
impl Anchor {
    pub fn corner(p: Vec2) -> Anchor {
        Anchor { p: a(p), i: a(p), o: a(p) }
    }
    pub fn smooth(p: Vec2, out: Vec2) -> Anchor {
        Anchor { p: a(p), i: a(p - (out - p)), o: a(out) }
    }
    pub fn is_corner(&self) -> bool {
        (v(self.i) - v(self.p)).length() < 0.01 && (v(self.o) - v(self.p)).length() < 0.01
    }
    pub fn map(&self, f: impl Fn(Vec2) -> Vec2) -> Anchor {
        Anchor { p: a(f(v(self.p))), i: a(f(v(self.i))), o: a(f(v(self.o))) }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Shape {
    pub id: u32,
    pub name: String,
    pub subs: Vec<Sub>,
    pub fill: Option<[u8; 4]>,
    pub stroke: Option<[u8; 4]>,
    pub width: f32,
    pub shown: bool,
    pub locked: bool,
    pub group: u32,
    pub text: Option<Words>,
    pub fade: Option<Fade>,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Fade {
    pub to: [u8; 4],
    pub angle: f32,
    pub radial: bool,
}

impl Fade {
    pub fn ends(&self, b: Rect) -> (Vec2, Vec2) {
        let c = b.center().to_vec2();
        let along = Vec2::angled(self.angle.to_radians());
        let reach = (along.x.abs() * b.width() + along.y.abs() * b.height()) * 0.5;
        (c - along * reach, c + along * reach)
    }
    pub fn share(&self, b: Rect, q: Vec2) -> f32 {
        if self.radial {
            let half = vec2(b.width().max(1e-3), b.height().max(1e-3)) * 0.5;
            let d = (q - b.center().to_vec2()) / half;
            return d.length().clamp(0.0, 1.0);
        }
        let (from, to) = self.ends(b);
        let d = to - from;
        ((q - from).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0)
    }
    pub fn colour(&self, first: [u8; 4], share: f32) -> [u8; 4] {
        std::array::from_fn(|i| (first[i] as f32 + (self.to[i] as f32 - first[i] as f32) * share).round() as u8)
    }
}
impl Default for Shape {
    fn default() -> Self {
        Shape {
            id: 0,
            name: "Shape".into(),
            subs: vec![],
            fill: Some([232, 140, 70, 255]),
            stroke: Some([40, 32, 28, 255]),
            width: 2.0,
            shown: true,
            locked: false,
            group: 0,
            text: None,
            fade: None,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Sub {
    pub anchors: Vec<Anchor>,
    pub closed: bool,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Words {
    pub at: P,
    pub words: String,
    pub size: f32,
    pub path: u32,
    pub start: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Art {
    pub w: f32,
    pub h: f32,
    pub background: Option<[u8; 3]>,
    pub shapes: Vec<Shape>,
    pub next: u32,
}
impl Default for Art {
    fn default() -> Self {
        Art { w: 512.0, h: 512.0, background: None, shapes: vec![], next: 0 }
    }
}

pub fn bezier(a0: &Anchor, b0: &Anchor, t: f32) -> Vec2 {
    let (p0, p1, p2, p3) = (v(a0.p), v(a0.o), v(b0.i), v(b0.p));
    let u = 1.0 - t;
    p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
}
pub fn segments(s: &Sub) -> usize {
    let n = s.anchors.len();
    if n < 2 {
        0
    } else if s.closed {
        n
    } else {
        n - 1
    }
}
pub fn flatten(s: &Sub, steps: usize) -> Vec<Vec2> {
    if s.anchors.is_empty() {
        return vec![];
    }
    let mut out = vec![v(s.anchors[0].p)];
    for k in 0..segments(s) {
        let (x, y) = (&s.anchors[k], &s.anchors[(k + 1) % s.anchors.len()]);
        let straight = (v(x.o) - v(x.p)).length() < 0.01 && (v(y.i) - v(y.p)).length() < 0.01;
        if straight {
            out.push(v(y.p));
        } else {
            for j in 1..=steps {
                out.push(bezier(x, y, j as f32 / steps as f32));
            }
        }
    }
    if s.closed && out.len() > 1 && (out[0] - out[out.len() - 1]).length() < 0.001 {
        out.pop();
    }
    out
}
pub fn split(s: &mut Sub, segment: usize, t: f32) -> usize {
    let n = s.anchors.len();
    let (i, j) = (segment, (segment + 1) % n);
    let (x, y) = (s.anchors[i], s.anchors[j]);
    let l = |p: Vec2, q: Vec2| p + (q - p) * t;
    let (p0, p1, p2, p3) = (v(x.p), v(x.o), v(y.i), v(y.p));
    let (q0, q1, q2) = (l(p0, p1), l(p1, p2), l(p2, p3));
    let (r0, r1) = (l(q0, q1), l(q1, q2));
    let m = l(r0, r1);
    let straight = x.o == x.p && y.i == y.p;
    if straight {
        s.anchors.insert(i + 1, Anchor::corner(l(p0, p3)));
        return i + 1;
    }
    s.anchors[i].o = a(q0);
    s.anchors[j].i = a(q2);
    s.anchors.insert(i + 1, Anchor { p: a(m), i: a(r0), o: a(r1) });
    i + 1
}

impl Shape {
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::NOTHING;
        for s in &self.subs {
            for p in flatten(s, 16) {
                r.extend_with(Pos2::new(p.x, p.y));
            }
        }
        if let Some(t) = &self.text {
            let wide = t.words.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32 * t.size * 0.55;
            r.extend_with(Pos2::new(t.at[0], t.at[1] - t.size));
            r.extend_with(Pos2::new(t.at[0] + wide, t.at[1] + (t.words.lines().count().max(1) - 1) as f32 * t.size * 1.2 + t.size * 0.25));
        }
        r
    }
    pub fn map(&mut self, f: impl Fn(Vec2) -> Vec2 + Copy) {
        for s in &mut self.subs {
            for x in &mut s.anchors {
                *x = x.map(f);
            }
        }
        if let Some(t) = &mut self.text {
            t.at = a(f(v(t.at)));
        }
    }
    pub fn contains(&self, q: Vec2, reach: f32) -> bool {
        if self.text.is_some() {
            return self.bounds().expand(reach).contains(Pos2::new(q.x, q.y));
        }
        let mut inside = false;
        for s in &self.subs {
            let pts = flatten(s, 20);
            for i in 0..pts.len().saturating_sub(if s.closed { 0 } else { 1 }) {
                let (x, y) = (pts[i], pts[(i + 1) % pts.len()]);
                let d = y - x;
                let t = ((q - x).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
                if (x + d * t - q).length() <= reach + self.width * 0.5 {
                    return true;
                }
            }
            if self.fill.is_some() {
                for i in 0..pts.len() {
                    let (x, y) = (pts[i], pts[(i + 1) % pts.len()]);
                    if (x.y > q.y) != (y.y > q.y) && q.x < x.x + (q.y - x.y) / (y.y - x.y) * (y.x - x.x) {
                        inside = !inside;
                    }
                }
            }
        }
        inside
    }
}

pub fn rect(r: Rect) -> Sub {
    Sub {
        anchors: [vec2(r.min.x, r.min.y), vec2(r.max.x, r.min.y), vec2(r.max.x, r.max.y), vec2(r.min.x, r.max.y)]
            .into_iter()
            .map(Anchor::corner)
            .collect(),
        closed: true,
    }
}
pub fn ellipse(r: Rect) -> Sub {
    const K: f32 = 0.552_284_8;
    let (c, rx, ry) = (r.center().to_vec2(), r.width() * 0.5, r.height() * 0.5);
    let at = |p: Vec2, h: Vec2| Anchor { p: a(c + p), i: a(c + p - h), o: a(c + p + h) };
    Sub {
        anchors: vec![
            at(vec2(0.0, -ry), vec2(rx * K, 0.0)),
            at(vec2(rx, 0.0), vec2(0.0, ry * K)),
            at(vec2(0.0, ry), vec2(-rx * K, 0.0)),
            at(vec2(-rx, 0.0), vec2(0.0, -ry * K)),
        ],
        closed: true,
    }
}
pub fn polygon(r: Rect, sides: u32, inner: f32) -> Sub {
    let (c, rx, ry) = (r.center().to_vec2(), r.width() * 0.5, r.height() * 0.5);
    let sides = sides.clamp(3, 64);
    let star = inner > 0.0 && inner < 0.999;
    let n = if star { sides * 2 } else { sides };
    Sub {
        anchors: (0..n)
            .map(|k| {
                let t = k as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let s = if star && k % 2 == 1 { inner } else { 1.0 };
                Anchor::corner(c + vec2(t.cos() * rx * s, t.sin() * ry * s))
            })
            .collect(),
        closed: true,
    }
}

impl Art {
    pub fn with_text_as_outlines(&self) -> Art {
        let mut copy = self.clone();
        for shape in &mut copy.shapes {
            let Some(words) = shape.text.clone() else { continue };
            let curved = (words.path != 0).then(|| self.letters_on_path(&words, |c| super::letters::width(c, words.size))).flatten();
            let placed: Vec<(char, Vec2, f32)> = curved.unwrap_or_else(|| {
                let mut out = vec![];
                for (row, line) in words.words.lines().enumerate() {
                    let mut x = words.at[0];
                    for c in line.chars() {
                        out.push((c, vec2(x, words.at[1] + row as f32 * words.size * 1.2), 0.0));
                        x += super::letters::width(c, words.size);
                    }
                }
                out
            });
            shape.subs = placed.into_iter().flat_map(|(c, at, turn)| super::letters::outline(c, words.size, at, turn)).collect();
            shape.fill = shape.fill.or(shape.stroke);
            shape.text = None;
        }
        copy.shapes.retain(|s| !s.subs.is_empty());
        copy
    }
    pub fn letters_on_path(&self, words: &Words, wide: impl Fn(char) -> f32) -> Option<Vec<(char, Vec2, f32)>> {
        let guide = self.shapes.iter().find(|s| s.id == words.path && s.text.is_none())?;
        let sub = guide.subs.first()?;
        let mut line = flatten(sub, 48);
        if sub.closed && !line.is_empty() {
            line.push(line[0]);
        }
        let mut at = words.start;
        let mut out = vec![];
        for letter in words.words.chars().filter(|c| *c != '\n') {
            let half = wide(letter) * 0.5;
            if let Some((point, turn)) = super::geom::along(&line, at + half) {
                out.push((letter, point - Vec2::angled(turn) * half, turn));
            }
            at += half * 2.0;
        }
        Some(out)
    }
    pub fn merge(&mut self, ids: &[u32], op: super::geom::Op) -> anyhow::Result<u32> {
        let picked: Vec<usize> =
            (0..self.shapes.len()).filter(|i| ids.contains(&self.shapes[*i].id) && self.shapes[*i].text.is_none()).collect();
        if picked.len() < 2 {
            return Err(anyhow::anyhow!("Select two or more shapes (not text)"));
        }
        let rings = |s: &Shape| -> Vec<Vec<Vec2>> { s.subs.iter().map(|sub| flatten(sub, 24)).filter(|r| r.len() > 2).collect() };
        let mut result = rings(&self.shapes[picked[0]]);
        for &i in &picked[1..] {
            result = super::geom::boolean(&result, &rings(&self.shapes[i]), op);
        }
        if result.is_empty() {
            return Err(anyhow::anyhow!("Nothing would be left, so nothing was changed"));
        }
        let mut made = self.shapes[picked[0]].clone();
        made.subs = result.into_iter().map(|r| Sub { anchors: r.into_iter().map(Anchor::corner).collect(), closed: true }).collect();
        let place = picked[0];
        for &i in picked.iter().rev() {
            self.shapes.remove(i);
        }
        self.next += 1;
        made.id = self.next;
        self.shapes.insert(place.min(self.shapes.len()), made);
        Ok(self.next)
    }
    pub fn add(&mut self, mut shape: Shape) -> u32 {
        self.next += 1;
        shape.id = self.next;
        self.shapes.push(shape);
        self.next
    }
    pub fn at(&self, q: Vec2, reach: f32) -> Option<u32> {
        self.shapes.iter().rev().find(|s| s.shown && !s.locked && s.contains(q, reach)).map(|s| s.id)
    }
    pub fn with_group(&self, id: u32) -> Vec<u32> {
        let g = self.shapes.iter().find(|s| s.id == id).map_or(0, |s| s.group);
        if g == 0 { vec![id] } else { self.shapes.iter().filter(|s| s.group == g).map(|s| s.id).collect() }
    }
    pub fn bounds_of(&self, ids: &[u32]) -> Rect {
        self.shapes.iter().filter(|s| ids.contains(&s.id)).fold(Rect::NOTHING, |r, s| r.union(s.bounds()))
    }
    pub fn align(&mut self, ids: &[u32], how: u8) {
        let all = if ids.len() > 1 { self.bounds_of(ids) } else { Rect::from_min_size(Pos2::ZERO, vec2(self.w, self.h)) };
        for s in self.shapes.iter_mut().filter(|s| ids.contains(&s.id)) {
            let b = s.bounds();
            let d = match how {
                0 => vec2(all.left() - b.left(), 0.0),
                1 => vec2(all.center().x - b.center().x, 0.0),
                2 => vec2(all.right() - b.right(), 0.0),
                3 => vec2(0.0, all.top() - b.top()),
                4 => vec2(0.0, all.center().y - b.center().y),
                _ => vec2(0.0, all.bottom() - b.bottom()),
            };
            s.map(move |p| p + d);
        }
    }
    pub fn reorder(&mut self, ids: &[u32], to_front: bool) {
        let (mut picked, mut rest): (Vec<Shape>, Vec<Shape>) = self.shapes.drain(..).partition(|s| ids.contains(&s.id));
        if to_front {
            rest.append(&mut picked);
            self.shapes = rest;
        } else {
            picked.append(&mut rest);
            self.shapes = picked;
        }
    }
    pub fn duplicate(&mut self, ids: &[u32], offset: Vec2) -> Vec<u32> {
        let copies: Vec<Shape> = self.shapes.iter().filter(|s| ids.contains(&s.id)).cloned().collect();
        let group = if copies.iter().any(|c| c.group != 0) {
            self.next += 1;
            self.next
        } else {
            0
        };
        copies
            .into_iter()
            .map(|mut c| {
                c.map(move |p| p + offset);
                if c.group != 0 {
                    c.group = group;
                }
                self.add(c)
            })
            .collect()
    }
}
