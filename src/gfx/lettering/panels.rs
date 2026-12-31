//! Comic panels: a sheet of paper with holes that show the art below, each with its frame. A drawn line cuts a panel in
//! two with a gutter between, and an edge that is moved takes the edges across its gutter along.
use super::path::{Area, Cover, Path, PathBuilder, closed, stroked, wobbled};
use super::{Ink, Pt};
use crate::util::geom::inside_polygon;
use serde::{Deserialize, Serialize};

/// One panel, its corners in order.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub pts: Vec<Pt>,
    /// Without its frame's line.
    pub bare: bool,
    /// What its layer folder knows it by; 0 until `Sheet::number` gives it one.
    pub id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Frame {
    #[default]
    Solid,
    Double,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub panels: Vec<Panel>,
    /// The width of the frames in pixels.
    pub line: f32,
    pub ink: Ink,
    pub frame: Frame,
    /// What is between the panels; see-through shows the art there too.
    pub paper: Ink,
    /// The gutter between panels side by side and between panels above each other.
    pub gutter: Pt,
    /// The room a layout leaves round the page.
    pub margin: f32,
    /// The radius of the corners.
    pub round: f32,
    /// How unsteady the frames are, 0 to 100.
    pub wobble: f32,
}

impl Default for Sheet {
    fn default() -> Sheet {
        Sheet {
            panels: vec![],
            line: 4.0,
            ink: [0, 0, 0, 255],
            frame: Frame::Solid,
            paper: [255; 4],
            gutter: [12.0, 24.0],
            margin: 48.0,
            round: 0.0,
            wobble: 0.0,
        }
    }
}

/// What of a panel is at a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Corner(usize),
    /// The edge from this corner to the next.
    Edge(usize),
    Inside,
}

/// A ready division of a page: its rows with their height, and in each the widths of its panels, all as parts of the whole.
/// `tilt` is how far the lines between them lean, as a part of the page's width.
pub struct Layout {
    pub name: &'static str,
    pub rows: &'static [(f32, &'static [f32])],
    pub tilt: f32,
}

const ONE: &[f32] = &[1.0];
const TWO: &[f32] = &[1.0, 1.0];
const THREE: &[f32] = &[1.0, 1.0, 1.0];

const fn page(name: &'static str, rows: &'static [(f32, &'static [f32])], tilt: f32) -> Layout {
    Layout { name, rows, tilt }
}

pub const LAYOUTS: [Layout; 14] = [
    page("One panel", &[(1.0, ONE)], 0.0),
    page("Two rows", &[(1.0, ONE), (1.0, ONE)], 0.0),
    page("Three rows", &[(1.0, ONE), (1.0, ONE), (1.0, ONE)], 0.0),
    page("Four rows", &[(1.0, ONE), (1.0, ONE), (1.0, ONE), (1.0, ONE)], 0.0),
    page("Two by two", &[(1.0, TWO), (1.0, TWO)], 0.0),
    page("Two by three", &[(1.0, TWO), (1.0, TWO), (1.0, TWO)], 0.0),
    page("Three by three", &[(1.0, THREE), (1.0, THREE), (1.0, THREE)], 0.0),
    page("Strip of three", &[(1.0, THREE)], 0.0),
    page("Strip of four", &[(1.0, &[1.0, 1.0, 1.0, 1.0])], 0.0),
    page("Big top", &[(1.7, ONE), (1.0, THREE)], 0.0),
    page("Big middle", &[(1.0, TWO), (1.8, ONE), (1.0, TWO)], 0.0),
    page("Big bottom", &[(1.0, TWO), (1.7, ONE)], 0.0),
    page("Manga", &[(1.1, &[1.0, 1.5]), (0.9, ONE), (1.2, &[1.6, 1.0])], 0.05),
    page("Action", &[(1.0, &[1.4, 1.0]), (1.3, ONE), (1.0, &[1.0, 1.2, 1.0])], 0.14),
];

/// The smallest area a panel keeps when it is cut or its edge is moved, in pixels.
const LEAST: f32 = 64.0;
/// Two edges count as parallel up to this sine of the angle between them.
const PARALLEL: f32 = 0.03;

fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Pt, b: Pt) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Pt, b: Pt) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn unit(a: Pt) -> Pt {
    let l = a[0].hypot(a[1]).max(f32::EPSILON);
    [a[0] / l, a[1] / l]
}

/// Twice the area inside, above 0 when the corners go clockwise on the screen.
fn turning(pts: &[Pt]) -> f32 {
    (0..pts.len()).map(|n| cross(pts[n], pts[(n + 1) % pts.len()])).sum()
}

/// How far `p` is from the line between `a` and `b`.
fn away(p: Pt, a: Pt, b: Pt) -> f32 {
    let (d, q) = (sub(b, a), sub(p, a));
    let t = (dot(q, d) / dot(d, d).max(f32::EPSILON)).clamp(0.0, 1.0);
    (q[0] - d[0] * t).hypot(q[1] - d[1] * t)
}

/// Where the lines `a` + s·`u` and `b` + t·`v` meet.
fn meet(a: Pt, u: Pt, b: Pt, v: Pt) -> Option<Pt> {
    let c = cross(u, v);
    let s = cross(sub(b, a), v) / c;
    (c.abs() > PARALLEL).then(|| [a[0] + u[0] * s, a[1] + u[1] * s])
}

/// What of `pts` is on the side of `p` that `n` points to.
fn half(pts: &[Pt], p: Pt, n: Pt) -> Vec<Pt> {
    let far = |q: Pt| dot(sub(q, p), n);
    let mut out = vec![];
    for k in 0..pts.len() {
        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
        let (da, db) = (far(a), far(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    tidy(&mut out);
    out
}

/// Drops corners that lie on another or on the straight line between their neighbours.
fn tidy(pts: &mut Vec<Pt>) {
    const SAME: f32 = 0.05;
    let mut n = 0;
    while pts.len() > 3 && n < pts.len() {
        let len = pts.len();
        let (a, b, c) = (pts[(n + len - 1) % len], pts[n], pts[(n + 1) % len]);
        if away(b, a, c) < SAME {
            pts.remove(n);
            n = n.saturating_sub(1);
        } else {
            n += 1;
        }
    }
}

/// The smallest shape without dents round `pts`.
fn hull(mut pts: Vec<Pt>) -> Vec<Pt> {
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let chain = |pts: &mut dyn Iterator<Item = Pt>| {
        let mut out: Vec<Pt> = vec![];
        for p in pts {
            while out.len() > 1 && cross(sub(out[out.len() - 1], out[out.len() - 2]), sub(p, out[out.len() - 1])) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut all = chain(&mut pts.iter().copied());
    all.extend(chain(&mut pts.iter().rev().copied()));
    all
}

fn sound(pts: &[Pt]) -> bool {
    pts.len() > 2 && pts.iter().flatten().all(|v| v.is_finite()) && turning(pts).abs() / 2.0 >= LEAST
}

impl Panel {
    pub fn new(pts: Vec<Pt>) -> Panel {
        Panel { pts, bare: false, id: 0 }
    }
    pub fn rect(min: Pt, max: Pt) -> Panel {
        Panel::new(vec![min, [max[0], min[1]], max, [min[0], max[1]]])
    }
    pub fn holds(&self, p: Pt) -> bool {
        inside_polygon(p, self.pts.iter().copied())
    }
    pub fn middle(&self) -> Pt {
        let n = self.pts.len().max(1) as f32;
        self.pts.iter().fold([0.0; 2], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n])
    }
    /// The ends of edge `n`.
    pub fn edge(&self, n: usize) -> (Pt, Pt) {
        (self.pts[n % self.pts.len()], self.pts[(n + 1) % self.pts.len()])
    }
    fn area(&self, more: f32) -> Area {
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &self.pts {
            for i in 0..2 {
                (min[i], max[i]) = (min[i].min(p[i]), max[i].max(p[i]));
            }
        }
        Area::around(min, max, more)
    }
}

/// The straight line from `a` to `b` turned to the nearest of: level, upright and `also`, when it is close; `steps` turns it
/// to the nearest twelfth of half a turn instead.
pub fn snapped(a: Pt, b: Pt, also: &[Pt], steps: bool) -> Pt {
    const STEP: f32 = std::f32::consts::PI / 12.0;
    /// About four degrees.
    const NEAR: f32 = 0.07;
    let d = sub(b, a);
    let len = d[0].hypot(d[1]);
    if steps {
        let turn = (d[1].atan2(d[0]) / STEP).round() * STEP;
        return [a[0] + turn.cos() * len, a[1] + turn.sin() * len];
    }
    let u = unit(d);
    let ways = [[1.0, 0.0], [0.0, 1.0]].into_iter().chain(also.iter().map(|v| unit(*v)));
    let best = ways.min_by(|x, y| cross(u, *x).abs().total_cmp(&cross(u, *y).abs())).filter(|w| cross(u, *w).abs() < NEAR);
    best.map_or(b, |w| {
        let along = dot(d, w);
        [a[0] + w[0] * along, a[1] + w[1] * along]
    })
}

impl Sheet {
    /// A sheet whose sizes suit a picture of `w` by `h`, without panels yet.
    pub fn sized(w: f32, h: f32) -> Sheet {
        let side = w.min(h);
        let part = |k: f32| (side * k).round().max(1.0);
        Sheet { line: part(0.0035), gutter: [part(0.014), part(0.028)], margin: part(0.05), ..Sheet::default() }
    }
    /// Gives every panel without one its own number, past `taken` so a folder never changes panels.
    pub fn number(&mut self, taken: u32) {
        let mut next = self.panels.iter().map(|p| p.id).max().unwrap_or(0).max(taken);
        for p in self.panels.iter_mut().filter(|p| p.id == 0) {
            next += 1;
            p.id = next;
        }
    }
    /// How much of each pixel of a `w` by `h` picture lies in panel `n`, row by row.
    pub fn inside(&self, n: usize, w: i32, h: i32) -> Vec<u8> {
        let all = Area { x: 0, y: 0, w, h };
        self.path(n).map_or_else(|| vec![0; all.len()], |path| Cover::of(&path, all).px)
    }
    /// Puts a saved sheet in order.
    pub fn mend(&mut self) {
        self.panels.retain(|p| sound(&p.pts));
        // Pages saved before panels had numbers get them on opening, so numbering is never an edit of its own.
        self.number(0);
        let [across, down] = &mut self.gutter;
        for v in [&mut self.line, across, down, &mut self.margin, &mut self.round, &mut self.wobble] {
            *v = if v.is_finite() { v.max(0.0) } else { 0.0 };
        }
    }
    pub fn reframe(&mut self, scale: Pt, shift: Pt, mean: f32) {
        for p in self.panels.iter_mut().flat_map(|p| &mut p.pts) {
            *p = [p[0] * scale[0] + shift[0], p[1] * scale[1] + shift[1]];
        }
        self.gutter = [self.gutter[0] * scale[0].abs(), self.gutter[1] * scale[1].abs()];
        for v in [&mut self.line, &mut self.margin, &mut self.round] {
            *v *= mean;
        }
    }
    /// Replaces the panels by those of `layout` on a page of `w` by `h`.
    pub fn arrange(&mut self, layout: &Layout, w: f32, h: f32) {
        // A margin never eats the page.
        let m = self.margin.min(w.min(h) * 0.4);
        let mut left = Panel::rect([m, m], [w - m, h - m]);
        let (iw, ih) = (w - 2.0 * m, h - 2.0 * m);
        let mut out = vec![];
        let tall: f32 = layout.rows.iter().map(|r| r.0).sum();
        let mut down = 0.0;
        for (n, (high, wide)) in layout.rows.iter().enumerate() {
            down += high / tall;
            let mut row = left.clone();
            if n + 1 < layout.rows.len() {
                let lean = layout.tilt * iw * 0.5 * if n % 2 == 0 { 1.0 } else { -1.0 };
                let y = m + ih * down;
                if let Some((a, b)) = self.halves(&left.pts, [m, y + lean / 2.0], [w - m, y - lean / 2.0]) {
                    (row, left) = (Panel::new(a), Panel::new(b));
                }
            }
            let across: f32 = wide.iter().sum();
            let (mut x, mid) = (m, row.middle()[1]);
            for (k, part) in wide.iter().enumerate() {
                x += iw * part / across;
                let mut one = row.clone();
                if k + 1 < wide.len() {
                    let lean = layout.tilt * iw * if (n + k) % 2 == 0 { 1.0 } else { -1.0 };
                    if let Some((a, b)) = self.halves(&row.pts, [x + lean / 2.0, mid - ih / 6.0], [x - lean / 2.0, mid + ih / 6.0]) {
                        // The first is the one above or left of the line.
                        (one, row) = (Panel::new(a), Panel::new(b));
                    }
                }
                out.push(one);
            }
        }
        // A new layout hands the panels' numbers on in order, so their folders follow.
        for (new, old) in out.iter_mut().zip(&self.panels) {
            new.id = old.id;
        }
        self.panels = out;
    }
    /// The gutter across a line with the normal `n`.
    fn gap(&self, n: Pt) -> f32 {
        (self.gutter[0] * n[0]).hypot(self.gutter[1] * n[1])
    }
    /// `pts` cut along the line through `a` and `b`, the gutter taken out: the part above or left of it, then the other.
    fn halves(&self, pts: &[Pt], a: Pt, b: Pt) -> Option<(Vec<Pt>, Vec<Pt>)> {
        let d = unit(sub(b, a));
        let mut n = [-d[1], d[0]];
        if n[0] + n[1] < 0.0 {
            n = [-n[0], -n[1]];
        }
        let g = self.gap(n) / 2.0;
        let far = half(pts, [a[0] + n[0] * g, a[1] + n[1] * g], n);
        let near = half(pts, [a[0] - n[0] * g, a[1] - n[1] * g], [-n[0], -n[1]]);
        (sound(&near) && sound(&far)).then_some((near, far))
    }
    /// Cuts every panel the line from `a` to `b` goes right through; when it does not get through any, the one it starts in
    /// is cut along the whole line. False when nothing was cut.
    pub fn cut(&mut self, a: Pt, b: Pt) -> bool {
        if sub(b, a) == [0.0; 2] {
            return false;
        }
        let through = |p: &Panel| {
            let (d, count) = (sub(b, a), p.pts.len());
            let hits = (0..count).filter(|n| {
                let (c, e) = p.edge(*n);
                let (sa, sb) = (cross(d, sub(c, a)), cross(d, sub(e, a)));
                let (ta, tb) = (cross(sub(e, c), sub(a, c)), cross(sub(e, c), sub(b, c)));
                (sa >= 0.0) != (sb >= 0.0) && (ta >= 0.0) != (tb >= 0.0)
            });
            hits.count() > 1
        };
        let mut which: Vec<usize> = (0..self.panels.len()).filter(|n| through(&self.panels[*n])).collect();
        if which.is_empty() {
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            which.extend([a, mid, b].iter().find_map(|p| self.panel_at(*p)));
        }
        let mut done = false;
        for n in which.into_iter().rev() {
            if let Some((near, far)) = self.halves(&self.panels[n].pts, a, b) {
                let bare = self.panels[n].bare;
                self.panels[n].pts = near;
                self.panels.insert(n + 1, Panel { pts: far, bare, id: 0 });
                done = true;
            }
        }
        done
    }
    pub fn panel_at(&self, p: Pt) -> Option<usize> {
        (0..self.panels.len()).rev().find(|n| self.panels[*n].holds(p))
    }
    /// What is within `near` of `p`: corners of `picked` first, then edges, then the inside.
    pub fn hit(&self, p: Pt, near: f32, picked: Option<usize>) -> Option<(usize, Part)> {
        let corner = picked.and_then(|n| {
            let pts = &self.panels.get(n)?.pts;
            let k = (0..pts.len()).min_by(|a, b| away(p, pts[*a], pts[*a]).total_cmp(&away(p, pts[*b], pts[*b])))?;
            (away(p, pts[k], pts[k]) <= near * 1.4).then_some((n, Part::Corner(k)))
        });
        let edge = || {
            let all = self.panels.iter().enumerate().flat_map(|(n, q)| (0..q.pts.len()).map(move |k| (n, k, q.edge(k))));
            let best = all.map(|(n, k, (a, b))| (away(p, a, b), n, k)).min_by(|a, b| a.0.total_cmp(&b.0))?;
            (best.0 <= near).then_some((best.1, Part::Edge(best.2)))
        };
        corner.or_else(edge).or_else(|| Some((self.panel_at(p)?, Part::Inside)))
    }
    /// Edge `e` of panel `n` and those that go with it: the ones across the gutter from one of them.
    fn together(&self, n: usize, e: usize) -> Vec<(usize, usize)> {
        let mut out = vec![(n, e)];
        let mut next = 0;
        while let Some(&(pn, pe)) = out.get(next) {
            next += 1;
            let (a, b) = self.panels[pn].edge(pe);
            let d = unit(sub(b, a));
            let reach = self.gap([-d[1], d[0]]) * 1.5 + self.line + 2.0;
            let len = dot(sub(b, a), d);
            for (qn, q) in self.panels.iter().enumerate().filter(|(qn, _)| *qn != pn) {
                for qe in 0..q.pts.len() {
                    let (c, f) = q.edge(qe);
                    let v = sub(f, c);
                    // They run the other way round their panel, as it is on the other side.
                    let facing = cross(d, unit(v)).abs() < PARALLEL && dot(d, v) * turning(&q.pts) * turning(&self.panels[pn].pts) < 0.0;
                    let (from, to) = (dot(sub(c, a), d), dot(sub(f, a), d));
                    let shared = from.max(to).min(len) - from.min(to).max(0.0);
                    let apart = cross(d, sub([(c[0] + f[0]) / 2.0, (c[1] + f[1]) / 2.0], a)).abs();
                    if facing && shared > 1.0 && apart <= reach && !out.contains(&(qn, qe)) {
                        out.push((qn, qe));
                    }
                }
            }
        }
        out
    }
    /// Moves edge `e` of panel `n` to go through `to`, with the edges across its gutter unless `alone`; the edges beside them
    /// grow and shrink along their own line. Stops before a panel gets too small.
    pub fn move_edge(&mut self, n: usize, e: usize, to: Pt, alone: bool) {
        let Some(panel) = self.panels.get(n) else { return };
        let (a, b) = panel.edge(e);
        let d = unit(sub(b, a));
        let way = [-d[1], d[0]];
        let by = dot(sub(to, a), way);
        let edges = if alone { vec![(n, e)] } else { self.together(n, e) };
        let moved = |k: f32| -> Option<Vec<(usize, Vec<Pt>)>> {
            let mut out: Vec<(usize, Vec<Pt>)> = vec![];
            for (pn, pe) in &edges {
                let i = out.iter().position(|o| o.0 == *pn).unwrap_or_else(|| {
                    out.push((*pn, self.panels[*pn].pts.clone()));
                    out.len() - 1
                });
                let pts = &mut out[i].1;
                let len = pts.len();
                let [p0, p1, p2, p3] = [(pe + len - 1) % len, *pe, (pe + 1) % len, (pe + 2) % len].map(|n| pts[n]);
                let base = [p1[0] + way[0] * by * k, p1[1] + way[1] * by * k];
                let u = sub(p2, p1);
                let new = (meet(base, u, p0, sub(p1, p0))?, meet(base, u, p3, sub(p2, p3))?);
                // Turned round: the edge went past the other side.
                if dot(sub(new.1, new.0), u) <= 0.0 {
                    return None;
                }
                (pts[*pe], pts[(pe + 1) % len]) = new;
                let was = turning(&self.panels[*pn].pts);
                if !sound(pts) || turning(pts) * was <= 0.0 {
                    return None;
                }
            }
            Some(out)
        };
        const TRIES: usize = 14;
        let mut best = moved(1.0);
        if best.is_none() {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..TRIES {
                let mid = (low + high) / 2.0;
                match moved(mid) {
                    Some(m) => (low, best) = (mid, Some(m)),
                    None => high = mid,
                }
            }
        }
        for (pn, pts) in best.into_iter().flatten() {
            self.panels[pn].pts = pts;
        }
    }
    /// Where an edge through `to` snaps: onto a side of the picture, or in line with another panel's edge, when it is within
    /// `near`.
    pub fn snap_edge(&self, n: usize, e: usize, to: Pt, picture: Pt, near: f32) -> Pt {
        let Some(panel) = self.panels.get(n) else { return to };
        let (a, b) = panel.edge(e);
        let d = unit(sub(b, a));
        let way = [-d[1], d[0]];
        let own = self.together(n, e);
        let sides = [([0.0; 2], [1.0, 0.0]), ([0.0; 2], [0.0, 1.0]), (picture, [1.0, 0.0]), (picture, [0.0, 1.0])];
        let others = self.panels.iter().enumerate().flat_map(|(pn, p)| (0..p.pts.len()).map(move |pe| (pn, pe, p.edge(pe))));
        let others = others.filter(|(pn, pe, _)| !own.contains(&(*pn, *pe))).map(|(_, _, (c, f))| (c, unit(sub(f, c))));
        let offs = sides.into_iter().chain(others).filter(|(_, v)| cross(d, *v).abs() < PARALLEL).map(|(p, _)| dot(sub(p, to), way));
        let best = offs.min_by(|x, y| x.abs().total_cmp(&y.abs())).filter(|o| o.abs() <= near);
        best.map_or(to, |o| [to[0] + way[0] * o, to[1] + way[1] * o])
    }
    /// Moves one corner, unless that turns the panel inside out.
    pub fn move_corner(&mut self, n: usize, k: usize, to: Pt) {
        let Some(p) = self.panels.get_mut(n).filter(|p| k < p.pts.len()) else { return };
        let mut pts = p.pts.clone();
        pts[k] = to;
        if sound(&pts) && turning(&pts) * turning(&p.pts) > 0.0 {
            p.pts = pts;
        }
    }
    /// Joins panel `b` to `a`, which keeps its place; the new panel holds both and their gutter.
    pub fn merge(&mut self, a: usize, b: usize) {
        if a == b || a.max(b) >= self.panels.len() {
            return;
        }
        let mut pts = hull([&self.panels[a].pts[..], &self.panels[b].pts].concat());
        tidy(&mut pts);
        self.panels[a].pts = pts;
        self.panels.remove(b);
    }
    /// The directions of the edges of the panel at `p`: a cut snaps to them.
    pub fn ways(&self, p: Pt) -> Vec<Pt> {
        let Some(n) = self.panel_at(p) else { return vec![] };
        (0..self.panels[n].pts.len()).map(|k| self.panels[n].edge(k)).map(|(a, b)| sub(b, a)).collect()
    }
    /// The edge of panel `n` as it is drawn.
    pub fn path(&self, n: usize) -> Option<Path> {
        let pts = &self.panels.get(n)?.pts;
        let p = if self.round > 0.0 { rounded(pts, self.round) } else { closed(pts) }?;
        let by = self.wobble / 100.0 * self.line.max(2.0) * 1.5;
        if by > 0.05 { wobbled(&p, by, n as u32) } else { Some(p) }
    }
    /// How far a frame reaches past its panel.
    fn past(&self) -> f32 {
        self.line * (0.5 + 1.5 * self.wobble / 100.0) + 3.0
    }
    /// The part of the picture that looks different from `was`.
    pub fn changed(&self, was: &Sheet, all: Area) -> Area {
        let style = |s: &Sheet| (s.line, s.ink, s.frame, s.paper, s.round, s.wobble);
        if style(self) != style(was) {
            return all;
        }
        let one = |s: &Sheet, n: usize| s.panels.get(n).map(|p| (p.clone(), p.area(s.past())));
        let count = self.panels.len().max(was.panels.len());
        let differs = (0..count).map(|n| (one(self, n), one(was, n))).filter(|(a, b)| a.as_ref().map(|a| &a.0) != b.as_ref().map(|b| &b.0));
        differs.flat_map(|(a, b)| [a, b]).flatten().fold(Area::default(), |m, (_, a)| m.union(a)).meet(all)
    }
    /// How much of `area` is paper, and how much is frame.
    pub fn cover(&self, area: Area) -> (Cover, Cover) {
        let (mut open, mut lines) = (Cover::empty(area), Cover::empty(area));
        for (n, p) in self.panels.iter().enumerate() {
            if p.area(self.past()).meet(area).is_empty() {
                continue;
            }
            let Some(path) = self.path(n) else { continue };
            open.add(&path);
            if self.line <= 0.0 || p.bare {
                continue;
            }
            match self.frame {
                Frame::Solid => stroked(&path, self.line).iter().for_each(|s| lines.add(s)),
                Frame::Double => {
                    // A thick line with a thin one inside it.
                    stroked(&path, self.line).iter().for_each(|s| lines.add(s));
                    let (gap, thin) = (self.line * 1.5, self.line * 0.5);
                    if let (Some(wide), Some(near)) = (stroked(&path, (gap + thin) * 2.0), stroked(&path, gap * 2.0)) {
                        let (mut wide, near, own) = (Cover::of(&wide, area), Cover::of(&near, area), Cover::of(&path, area));
                        for (i, v) in wide.px.iter_mut().enumerate() {
                            *v = v.saturating_sub(near.px[i]).min(own.px[i]);
                        }
                        lines.join(&wide);
                    }
                }
            }
        }
        open.px.iter_mut().for_each(|v| *v = 255 - *v);
        (open, lines)
    }
}

/// `pts` with their corners rounded by `r`, less where an edge is short.
fn rounded(pts: &[Pt], r: f32) -> Option<Path> {
    let mut b = PathBuilder::new();
    let len = pts.len();
    for n in 0..len {
        let (a, p, c) = (pts[(n + len - 1) % len], pts[n], pts[(n + 1) % len]);
        let near = |q: Pt| {
            let d = sub(q, p);
            let (u, l) = (unit(d), d[0].hypot(d[1]));
            let k = r.min(l / 2.0);
            [p[0] + u[0] * k, p[1] + u[1] * k]
        };
        let (from, to) = (near(a), near(c));
        if n == 0 {
            b.move_to(from[0], from[1]);
        } else {
            b.line_to(from[0], from[1]);
        }
        b.quad_to(p[0], p[1], to[0], to[1]);
    }
    b.close();
    b.finish()
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/panels/tests.rs"]
mod tests;
