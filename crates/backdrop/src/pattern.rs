//! The patterns of thin warm lines behind Home.
use crate::{LATE, TICK};
use egui::epaint::Mesh;
use egui::{Color32, Id, Painter, Pos2, Rect, Ui, pos2, vec2};
use kiln_look::colours::{ACCENT, faded};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    HeatLines,
    Embers,
    HeatHaze,
    Bricks,
    Dots,
    Grid,
    Honeycomb,
    Hatching,
}

/// How clear a pattern is on Home at strength 1.
const ON_HOME: f32 = 0.9;
/// How clear it is in the small picture to choose it by, and the moment that shows.
const ON_TILE: f32 = 1.6;
const STILL: f32 = 3.0;
/// How often in a second a moving one changes.
const PER_SECOND: f64 = 25.0;

/// The pattern that was drawn last, so that a frame in which nothing moved costs nothing.
type Last = (Pattern, Rect, i64, f32, Arc<Mesh>);

impl Pattern {
    pub const ALL: [Pattern; 8] = [
        Pattern::HeatLines,
        Pattern::Embers,
        Pattern::HeatHaze,
        Pattern::Bricks,
        Pattern::Dots,
        Pattern::Grid,
        Pattern::Honeycomb,
        Pattern::Hatching,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Pattern::HeatLines => "Heat lines",
            Pattern::Embers => "Rising embers",
            Pattern::HeatHaze => "Heat haze",
            Pattern::Bricks => "Kiln bricks",
            Pattern::Dots => "Dot grid",
            Pattern::Grid => "Workshop grid",
            Pattern::Honeycomb => "Honeycomb",
            Pattern::Hatching => "Hatching",
        }
    }

    pub fn moves(self) -> bool {
        matches!(self, Pattern::HeatLines | Pattern::Embers | Pattern::HeatHaze)
    }

    /// Draws it in `rect`. It moves only in the window in front, and holds still after a late frame.
    pub fn show(self, ui: &Ui, rect: Rect, strength: f32) {
        let (now, late, is_in_front) = ui.input(|i| (i.time, i.unstable_dt > LATE, i.focused));
        let id = Id::unique("kiln_pattern");
        let last = ui.data(|d| d.get_temp::<Last>(id)).filter(|last| (last.0, last.1, last.3) == (self, rect, strength));
        let tick = if self.moves() { (now * PER_SECOND) as i64 } else { 0 };
        let mesh = match last {
            Some(last) if last.2 == tick || late || !is_in_front => last.4,
            _ => {
                let mesh = Arc::new(self.mesh(rect, (tick as f64 / PER_SECOND) as f32, strength * ON_HOME));
                ui.data_mut(|d| d.insert_temp::<Last>(id, (self, rect, tick, strength, mesh.clone())));
                mesh
            }
        };
        ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).add(mesh);
        if self.moves() && is_in_front {
            ui.ctx().request_repaint_after(TICK);
        }
    }

    /// Draws a small one that stands still, to choose it by.
    pub fn show_small(self, painter: &Painter, rect: Rect) {
        painter.with_clip_rect(rect.intersect(painter.clip_rect())).add(self.mesh(rect, STILL, ON_TILE));
    }

    /// Its lines and dots in `rect`, `t` seconds after it began.
    pub fn mesh(self, rect: Rect, t: f32, strength: f32) -> Mesh {
        let screen = rect;
        let mut out = Mesh::default();
        let mut pen = Pen { mesh: &mut out, screen: rect, strength };
        match self {
            Pattern::HeatLines => contours(&mut pen, rect, t),
            Pattern::Embers => {
                let column = 38.0;
                for x in steps(start(rect.min.x, screen.min.x, column), rect.max.x, column) {
                    let lane = ((x - screen.min.x) / column).round() as i64;
                    for k in 0..4 {
                        let speed = 9.0 + noise(lane, k) * 22.0;
                        let tall = screen.height() + 80.0;
                        let y = screen.max.y + 40.0 - (t * speed + noise(lane, k + 11) * tall).rem_euclid(tall);
                        let sway = (t * (0.4 + noise(lane, k + 5)) + noise(lane, k + 7) * TAU).sin() * 9.0;
                        let at = pos2(x + noise(lane, k + 3) * column + sway, y);
                        if rect.expand(4.0).contains(at) {
                            pen.dot(at, 0.8 + noise(lane, k + 9) * 1.6, 150.0);
                        }
                    }
                }
            }
            Pattern::HeatHaze => {
                let gap = 44.0;
                for base in steps(start(rect.min.y, screen.min.y, gap), rect.max.y + gap, gap) {
                    let row = ((base - screen.min.y) / gap).round();
                    let at =
                        |x: f32| pos2(x, base + (x * 0.017 + t * 0.7 + row * 0.9).sin() * 7.0 + (x * 0.006 - t * 0.35 + row).sin() * 6.0);
                    let mut last = at(rect.min.x);
                    for x in steps(rect.min.x + 14.0, rect.max.x + 14.0, 14.0) {
                        let next = at(x);
                        pen.line(last, next, 0.5, 46.0);
                        last = next;
                    }
                }
            }
            Pattern::Bricks => {
                let (w, h) = (64.0, 28.0);
                for y in steps(start(rect.min.y, screen.min.y, h), rect.max.y, h) {
                    pen.line(pos2(rect.min.x, y), pos2(rect.max.x, y), 0.5, 34.0);
                    let shift = if (((y - screen.min.y) / h).round() as i64).rem_euclid(2) == 0 { 0.0 } else { w * 0.5 };
                    for x in steps(start(rect.min.x, screen.min.x + shift, w), rect.max.x, w) {
                        pen.line(pos2(x, y), pos2(x, y + h), 0.5, 34.0);
                    }
                }
            }
            Pattern::Dots => {
                let gap = 22.0;
                for y in steps(start(rect.min.y, screen.min.y, gap), rect.max.y, gap) {
                    for x in steps(start(rect.min.x, screen.min.x, gap), rect.max.x, gap) {
                        pen.dot(pos2(x, y), 1.0, 70.0);
                    }
                }
            }
            Pattern::Grid => {
                let gap = 24.0;
                for x in steps(start(rect.min.x, screen.min.x, gap), rect.max.x, gap) {
                    let major = (((x - screen.min.x) / gap).round() as i64).rem_euclid(5) == 0;
                    pen.line(pos2(x, rect.min.y), pos2(x, rect.max.y), 0.5, if major { 40.0 } else { 18.0 });
                }
                for y in steps(start(rect.min.y, screen.min.y, gap), rect.max.y, gap) {
                    let major = (((y - screen.min.y) / gap).round() as i64).rem_euclid(5) == 0;
                    pen.line(pos2(rect.min.x, y), pos2(rect.max.x, y), 0.5, if major { 40.0 } else { 18.0 });
                }
            }
            Pattern::Honeycomb => {
                let r = 20.0f32;
                let (w, h) = (r * 3f32.sqrt(), r * 1.5);
                for y in steps(start(rect.min.y - h, screen.min.y, h), rect.max.y + h, h) {
                    let shift = if (((y - screen.min.y) / h).round() as i64).rem_euclid(2) == 0 { 0.0 } else { w * 0.5 };
                    for x in steps(start(rect.min.x - w, screen.min.x + shift, w), rect.max.x + w, w) {
                        let corner = |k: i32| {
                            let a = (60.0 * k as f32 - 30.0).to_radians();
                            pos2(x + r * a.cos(), y + r * a.sin())
                        };
                        for k in 0..3 {
                            pen.line(corner(k), corner(k + 1), 0.5, 32.0);
                        }
                    }
                }
            }
            Pattern::Hatching => {
                let size = 46.0;
                for y in steps(start(rect.min.y, screen.min.y, size), rect.max.y, size) {
                    for x in steps(start(rect.min.x, screen.min.x, size), rect.max.x, size) {
                        let flat = (((x - screen.min.x) / size).round() + ((y - screen.min.y) / size).round()) as i64;
                        for k in 1..5 {
                            let d = k as f32 * size / 5.0;
                            if flat.rem_euclid(2) == 0 {
                                pen.line(pos2(x + 5.0, y + d), pos2(x + size - 5.0, y + d), 0.5, 30.0);
                            } else {
                                pen.line(pos2(x + d, y + 5.0), pos2(x + d, y + size - 5.0), 0.5, 30.0);
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

const PIECE: f32 = 34.0;

struct Pen<'a> {
    mesh: &'a mut Mesh,
    screen: Rect,
    strength: f32,
}
impl Pen<'_> {
    fn alpha(&self, y: f32, base: f32) -> u8 {
        let u = ((y - self.screen.min.y) / self.screen.height().max(1.0)).clamp(0.0, 1.0);
        let k = (u / 0.85).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        (base * (0.4 + 0.6 * k) * self.strength).clamp(0.0, 255.0) as u8
    }
    fn ink(alpha: u8) -> Color32 {
        faded(ACCENT, alpha)
    }
    // In short pieces, so that a long straight line fades with the height as the curved ones do.
    fn line(&mut self, a: Pos2, b: Pos2, width: f32, base: f32) {
        let pieces = ((b - a).length() / PIECE).ceil().max(1.0);
        let at = |k: f32| a + (b - a) * (k / pieces);
        for k in 0..pieces as u32 {
            self.piece(at(k as f32), at(k as f32 + 1.0), width, base);
        }
    }
    fn piece(&mut self, a: Pos2, b: Pos2, width: f32, base: f32) {
        let d = b - a;
        let length = d.length();
        if length < 0.01 {
            return;
        }
        let n = vec2(-d.y, d.x) / length;
        let outer = width + 0.9;
        let (ca, cb) = (self.alpha(a.y, base), self.alpha(b.y, base));
        if ca == 0 && cb == 0 {
            return;
        }
        let clear = Color32::TRANSPARENT;
        let first = self.mesh.vertices.len() as u32;
        for (p, c) in [
            (a + n * outer, clear),
            (a + n * width, Self::ink(ca)),
            (a - n * width, Self::ink(ca)),
            (a - n * outer, clear),
            (b + n * outer, clear),
            (b + n * width, Self::ink(cb)),
            (b - n * width, Self::ink(cb)),
            (b - n * outer, clear),
        ] {
            self.mesh.colored_vertex(p, c);
        }
        for k in 0..3u32 {
            self.mesh.add_triangle(first + k, first + k + 1, first + k + 4);
            self.mesh.add_triangle(first + k + 1, first + k + 5, first + k + 4);
        }
    }
    fn dot(&mut self, at: Pos2, radius: f32, base: f32) {
        let a = self.alpha(at.y, base);
        if a == 0 {
            return;
        }
        let first = self.mesh.vertices.len() as u32;
        self.mesh.colored_vertex(at, Self::ink(a));
        for k in 0..8 {
            let t = k as f32 / 8.0 * TAU;
            self.mesh.colored_vertex(at + vec2(t.cos(), t.sin()) * (radius + 0.7), Color32::TRANSPARENT);
        }
        for k in 0..8u32 {
            self.mesh.add_triangle(first, first + 1 + k, first + 1 + (k + 1) % 8);
        }
    }
}

fn start(from: f32, origin: f32, cell: f32) -> f32 {
    ((from - origin) / cell).floor() * cell + origin
}
fn steps(from: f32, to: f32, step: f32) -> impl Iterator<Item = f32> {
    (0..).map(move |k| from + k as f32 * step).take_while(move |v| *v <= to)
}
fn noise(a: i64, b: i64) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h >> 8) as f32 / 16_777_216.0
}

fn contours(pen: &mut Pen, rect: Rect, t: f32) {
    let screen = pen.screen;
    let cell = 24.0f32;
    let x0 = start(rect.min.x, screen.min.x, cell);
    let y0 = start(rect.min.y, screen.min.y, cell);
    let cols = ((rect.max.x - x0) / cell).ceil() as usize;
    let rows = ((rect.max.y - y0) / cell).ceil() as usize;
    let (tt, rise) = (t * 0.075, t * 7.0);
    let (sw, sh) = (screen.width(), screen.height());
    let field = |x: f32, y: f32| {
        let (x, y) = (x - screen.min.x, y - screen.min.y + rise);
        (x * 0.0105 + tt).sin()
            + (y * 0.0085 - tt * 0.7).sin()
            + ((x + y) * 0.006 + tt * 0.4).sin()
            + ((x - sw * 0.5).hypot(y - sh * 1.1) * 0.011 - tt * 0.5).sin() * 1.4
    };
    let g: Vec<f32> =
        (0..=rows).flat_map(|j| (0..=cols).map(move |i| (i, j))).map(|(i, j)| field(x0 + i as f32 * cell, y0 + j as f32 * cell)).collect();
    let at = |i: usize, j: usize| g[j * (cols + 1) + i];
    let levels = 9;
    for l in 0..levels {
        let iso = -3.2 + 6.4 * l as f32 / (levels - 1) as f32;
        let bright = l % 4 == 1;
        let (w, base) = if bright { (0.75, 88.0) } else { (0.5, 44.0) };
        for j in 0..rows {
            for i in 0..cols {
                let (x, y) = (x0 + i as f32 * cell, y0 + j as f32 * cell);
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                let idx = ((a > iso) as u8) << 3 | ((b > iso) as u8) << 2 | ((c > iso) as u8) << 1 | (d > iso) as u8;
                if idx == 0 || idx == 15 {
                    continue;
                }
                let lerp = |x1: f32, y1: f32, x2: f32, y2: f32, v1: f32, v2: f32| {
                    let k = (iso - v1) / if (v2 - v1).abs() < 1e-9 { 1e-9 } else { v2 - v1 };
                    pos2(x1 + (x2 - x1) * k, y1 + (y2 - y1) * k)
                };
                let tp = lerp(x, y, x + cell, y, a, b);
                let rt = lerp(x + cell, y, x + cell, y + cell, b, c);
                let bt = lerp(x, y + cell, x + cell, y + cell, d, c);
                let lf = lerp(x, y, x, y + cell, a, d);
                let mut seg = |from: Pos2, to: Pos2| pen.line(from, to, w, base);
                match idx {
                    1 | 14 => seg(lf, bt),
                    2 | 13 => seg(bt, rt),
                    3 | 12 => seg(lf, rt),
                    4 | 11 => seg(tp, rt),
                    5 => {
                        seg(tp, lf);
                        seg(bt, rt);
                    }
                    10 => {
                        seg(tp, rt);
                        seg(lf, bt);
                    }
                    6 | 9 => seg(tp, bt),
                    _ => seg(tp, lf),
                }
            }
        }
    }
}
