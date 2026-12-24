use eframe::egui::{self, Color32, Pos2, Rect, Shape, pos2, vec2};
use std::sync::Mutex;

pub const PATTERNS: [(&str, &str, bool); 9] = [
    ("contours", "Heat lines", true),
    ("embers", "Rising embers", true),
    ("waves", "Heat haze", true),
    ("bricks", "Kiln bricks", false),
    ("dots", "Dot grid", false),
    ("grid", "Workshop grid", false),
    ("hex", "Honeycomb", false),
    ("weave", "Hatching", false),
    ("none", "No pattern", false),
];

#[derive(Clone, Default)]
struct Choice {
    id: String,
    strength: f32,
}
static CHOICE: Mutex<Option<Choice>> = Mutex::new(None);

pub fn choose(id: &str, strength: f32) {
    if let Ok(mut c) = CHOICE.lock() {
        *c = Some(Choice { id: id.to_string(), strength });
    }
}
pub fn chosen() -> (String, f32) {
    CHOICE.lock().ok().and_then(|c| c.clone()).map_or_else(|| ("contours".to_string(), 1.0), |c| (c.id, c.strength))
}
pub fn animated(id: &str) -> bool {
    PATTERNS.iter().any(|p| p.0 == id && p.2)
}

// Longer than any contour or wave segment, so only the straight patterns are split.
const PIECE: f32 = 34.0;

struct Pen<'a> {
    mesh: &'a mut egui::Mesh,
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
        crate::theme::a(crate::theme::ACCENT, alpha)
    }
    // In short pieces: the cut over solid areas (wallpaper::cut_mesh) keeps or drops whole triangles.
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
            let t = k as f32 / 8.0 * std::f32::consts::TAU;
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

pub fn mesh(id: &str, rect: Rect, screen: Rect, t: f32, strength: f32) -> egui::Mesh {
    let mut out = egui::Mesh::default();
    let mut pen = Pen { mesh: &mut out, screen, strength };
    match id {
        "contours" => contours(&mut pen, rect, t),
        "embers" => {
            let column = 38.0;
            for x in steps(start(rect.min.x, screen.min.x, column), rect.max.x, column) {
                let lane = ((x - screen.min.x) / column).round() as i64;
                for k in 0..4 {
                    let speed = 9.0 + noise(lane, k) * 22.0;
                    let tall = screen.height() + 80.0;
                    let y = screen.max.y + 40.0 - (t * speed + noise(lane, k + 11) * tall).rem_euclid(tall);
                    let sway = (t * (0.4 + noise(lane, k + 5)) + noise(lane, k + 7) * 6.28).sin() * 9.0;
                    let at = pos2(x + noise(lane, k + 3) * column + sway, y);
                    if rect.expand(4.0).contains(at) {
                        pen.dot(at, 0.8 + noise(lane, k + 9) * 1.6, 150.0);
                    }
                }
            }
        }
        "waves" => {
            let gap = 44.0;
            for base in steps(start(rect.min.y, screen.min.y, gap), rect.max.y + gap, gap) {
                let row = ((base - screen.min.y) / gap).round();
                let at = |x: f32| pos2(x, base + (x * 0.017 + t * 0.7 + row * 0.9).sin() * 7.0 + (x * 0.006 - t * 0.35 + row).sin() * 6.0);
                let mut last = at(rect.min.x);
                for x in steps(rect.min.x + 14.0, rect.max.x + 14.0, 14.0) {
                    let next = at(x);
                    pen.line(last, next, 0.5, 46.0);
                    last = next;
                }
            }
        }
        "bricks" => {
            let (w, h) = (64.0, 28.0);
            for y in steps(start(rect.min.y, screen.min.y, h), rect.max.y, h) {
                pen.line(pos2(rect.min.x, y), pos2(rect.max.x, y), 0.5, 34.0);
                let shift = if (((y - screen.min.y) / h).round() as i64).rem_euclid(2) == 0 { 0.0 } else { w * 0.5 };
                for x in steps(start(rect.min.x, screen.min.x + shift, w), rect.max.x, w) {
                    pen.line(pos2(x, y), pos2(x, y + h), 0.5, 34.0);
                }
            }
        }
        "dots" => {
            let gap = 22.0;
            for y in steps(start(rect.min.y, screen.min.y, gap), rect.max.y, gap) {
                for x in steps(start(rect.min.x, screen.min.x, gap), rect.max.x, gap) {
                    pen.dot(pos2(x, y), 1.0, 70.0);
                }
            }
        }
        "grid" => {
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
        "hex" => {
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
        "weave" => {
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
        _ => {}
    }
    out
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

/// The moment a still picture of a pattern shows.
const STILL_S: f64 = 3.0;

/// A small picture of a pattern, for choosing one: laid out within `rect` itself (the sparse ones would be blank in a
/// piece of the window's field) and not moving.
pub fn still(rect: Rect, id: &str, strength: f32) -> Option<Shape> {
    let made = cached(id, rect, rect, STILL_S, strength);
    (!made.is_empty()).then_some(Shape::Mesh(made))
}

type Key = ([u32; 7], u64, i64);
static CACHE: Mutex<Vec<(Key, std::sync::Arc<egui::Mesh>)>> = Mutex::new(Vec::new());

// The pattern is one field in window coordinates (`screen`): every rect reveals part of the same lines, so separate
// pieces meet seamlessly. Meshes are kept per rect for each 1/25 s tick, in a ring of the last 12.
pub fn cached(id: &str, rect: Rect, screen: Rect, time: f64, strength: f32) -> std::sync::Arc<egui::Mesh> {
    let tick = if animated(id) { (time * 25.0).floor() as i64 } else { 0 };
    let name = id.bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
    let key: Key =
        ([rect.min.x, rect.min.y, rect.max.x, rect.max.y, strength, screen.width(), screen.height()].map(f32::to_bits), name, tick);
    if let Some(found) = CACHE.lock().ok().and_then(|c| c.iter().find(|e| e.0 == key).map(|e| e.1.clone())) {
        return found;
    }
    let made = std::sync::Arc::new(mesh(id, rect, screen, tick as f32 / 25.0, strength));
    if let Ok(mut c) = CACHE.lock() {
        c.retain(|e| !(e.0.0 == key.0 && e.0.1 == key.1));
        c.push((key, made.clone()));
        if c.len() > 12 {
            c.remove(0);
        }
    }
    made
}

// Animated patterns repaint at ~25 fps, and only while the window is focused, to spare the CPU in the background.
pub fn paint(painter: &egui::Painter, ctx: &egui::Context, rect: Rect, id: &str, strength: f32) {
    if let Some(made) = shape(ctx, rect, id, strength) {
        painter.add(made);
    }
}

// Decoration never slows the work (docs/design.md): after a late frame the lines stay where they were
// (the cached mesh is reused) instead of moving on, so the next frame does no extra work.
pub fn shape(ctx: &egui::Context, rect: Rect, id: &str, strength: f32) -> Option<Shape> {
    let (now, late, focused, screen) = ctx.input(|i| (i.time, i.unstable_dt > LATE_S, i.focused, i.content_rect()));
    let held = egui::Id::unique("backdrop_time");
    let time = if late { ctx.data(|d| d.get_temp::<f64>(held)).unwrap_or(now) } else { now };
    ctx.data_mut(|d| d.insert_temp(held, time));
    if focused && animated(id) {
        ctx.request_repaint_after(std::time::Duration::from_millis(40));
    }
    let made = cached(id, rect, screen, time, strength);
    (!made.is_empty()).then_some(Shape::Mesh(made))
}

// A frame slower than this (20 fps) counts as late.
pub const LATE_S: f32 = 0.05;

#[cfg(test)]
#[path = "../../tests/unit/app/backdrop/tests.rs"]
mod tests;
