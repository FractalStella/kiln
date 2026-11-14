//! Rooms: furnish an interior and render it as a visual novel background. A room (size, floor, walls) and furniture from a
//! library of pieces built from shaded blocks; camera angles and day / evening / night light with lamps. The preview is the
//! render itself (a small software rasterizer), so what you see is what you export.
use crate::{tabs::{fd, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Color32, Rect};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const PATTERNS: [&str; 5] = ["Plain", "Planks", "Tiles", "Stripes", "Checker"];
const CAMS: [&str; 5] = ["Front", "Corner left", "Corner right", "Low", "High"];
const LIGHTS: [&str; 3] = ["Day", "Evening", "Night"];
const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1440)];
/// The furniture library: name, shelf in the list, hangs on a wall, default colours.
const KINDS: [(&str, &str, bool, [u8; 3], [u8; 3]); 19] = [
    ("Bed", "Bedroom", false, [120, 150, 200], [150, 105, 70]), ("Nightstand", "Bedroom", false, [150, 105, 70], [60, 50, 45]), ("Wardrobe", "Bedroom", false, [160, 118, 80], [60, 50, 45]),
    ("Sofa", "Living", false, [170, 80, 70], [90, 70, 60]), ("Armchair", "Living", false, [90, 120, 100], [90, 70, 60]), ("TV", "Living", false, [40, 40, 44], [110, 80, 60]), ("Rug", "Living", false, [170, 120, 90], [120, 70, 50]),
    ("Plant", "Living", false, [70, 140, 70], [170, 110, 80]), ("Bookcase", "Living", false, [140, 100, 66], [180, 80, 60]),
    ("Table", "Kitchen and study", false, [160, 118, 80], [120, 86, 60]), ("Chair", "Kitchen and study", false, [160, 118, 80], [120, 86, 60]), ("Desk", "Kitchen and study", false, [180, 150, 110], [80, 70, 64]), ("Counter", "Kitchen and study", false, [200, 196, 188], [110, 90, 70]),
    ("Window", "On the walls", true, [235, 235, 230], [150, 190, 230]), ("Door", "On the walls", true, [150, 108, 72], [200, 180, 120]), ("Painting", "On the walls", true, [190, 130, 90], [70, 50, 40]), ("Wall shelf", "On the walls", true, [150, 110, 76], [180, 80, 60]),
    ("Floor lamp", "Lights", false, [245, 220, 170], [50, 46, 44]), ("Ceiling light", "Lights", false, [250, 240, 220], [200, 200, 200])];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Surface { color: [u8; 3], pattern: u8 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Item { kind: u8, x: f32, z: f32, rot: f32, scale: f32, color: [u8; 3], color2: [u8; 3], on: bool }
impl Default for Item { fn default() -> Self { Item { kind: 0, x: 2.0, z: 2.0, rot: 0.0, scale: 1.0, color: [200, 200, 200], color2: [120, 90, 60], on: true } } }
impl Default for Surface { fn default() -> Self { Surface { color: [180, 170, 150], pattern: 0 } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Doc { w: f32, d: f32, h: f32, floor: Surface, walls: Surface, ceiling: bool, items: Vec<Item>, cam: u8, fov: f32, light: u8, size: u8 }
impl Default for Doc { fn default() -> Self { Doc { w: 5.0, d: 4.0, h: 2.7, floor: Surface { color: [150, 108, 74], pattern: 1 }, walls: Surface { color: [214, 200, 178], pattern: 0 }, ceiling: true, items: starter(), cam: 1, fov: 60.0, light: 1, size: 1 } } }
/// A furnished bedroom to start from.
fn starter() -> Vec<Item> {
    let it = |kind: u8, x: f32, z: f32, rot: f32| { let k = KINDS[kind as usize]; Item { kind, x, z, rot, color: k.3, color2: k.4, ..Item::default() } };
    vec![it(0, 1.4, 3.1, 0.0), it(1, 2.65, 3.6, 0.0), it(13, 3.7, 4.0, 0.0), it(6, 1.9, 2.0, 0.0), it(8, 4.6, 2.4, -90.0), it(17, 4.4, 3.6, 0.0), it(15, 1.4, 4.0, 0.0), it(7, 0.35, 0.9, 0.0)]
}

/// One block of a piece of furniture, in its own space (metres, x across, y up, z towards the wall it faces away from).
/// `slot`: 0 main colour, 1 second colour, 2 cloth white, 3 dark, 4 glass / glowing.
struct Part { lo: Vec3, hi: Vec3, slot: u8 }
fn b(lo: [f32; 3], hi: [f32; 3], slot: u8) -> Part { Part { lo: Vec3::from(lo), hi: Vec3::from(hi), slot } }
fn parts(kind: u8) -> Vec<Part> {
    match kind {
        0 => vec![b([-0.75, 0.0, -1.0], [0.75, 0.32, 1.0], 1), b([-0.72, 0.32, -0.95], [0.72, 0.52, 0.95], 2), b([-0.74, 0.5, -0.95], [0.74, 0.58, 0.3], 0), b([-0.6, 0.52, 0.5], [-0.06, 0.66, 0.85], 2), b([0.06, 0.52, 0.5], [0.6, 0.66, 0.85], 2), b([-0.78, 0.0, 0.96], [0.78, 1.05, 1.04], 1)],
        1 => vec![b([-0.25, 0.0, -0.22], [0.25, 0.55, 0.22], 0), b([-0.22, 0.3, -0.23], [0.22, 0.32, -0.22], 3)],
        2 => vec![b([-0.6, 0.0, -0.3], [0.6, 2.05, 0.3], 0), b([-0.01, 0.1, -0.31], [0.01, 1.95, -0.3], 3), b([-0.08, 0.95, -0.33], [-0.04, 1.15, -0.3], 1), b([0.04, 0.95, -0.33], [0.08, 1.15, -0.3], 1)],
        3 => vec![b([-1.0, 0.1, -0.45], [1.0, 0.45, 0.45], 0), b([-1.0, 0.45, 0.2], [1.0, 0.9, 0.45], 0), b([-1.0, 0.1, -0.45], [-0.82, 0.65, 0.45], 0), b([0.82, 0.1, -0.45], [1.0, 0.65, 0.45], 0), b([-0.95, 0.0, -0.4], [0.95, 0.1, 0.4], 1)],
        4 => vec![b([-0.42, 0.1, -0.42], [0.42, 0.45, 0.42], 0), b([-0.42, 0.45, 0.22], [0.42, 0.95, 0.42], 0), b([-0.42, 0.1, -0.42], [-0.3, 0.65, 0.42], 0), b([0.3, 0.1, -0.42], [0.42, 0.65, 0.42], 0), b([-0.38, 0.0, -0.38], [0.38, 0.1, 0.38], 1)],
        5 => vec![b([-0.55, 0.0, -0.18], [0.55, 0.45, 0.18], 1), b([-0.62, 0.5, -0.04], [0.62, 1.2, 0.04], 0), b([-0.58, 0.54, -0.045], [0.58, 1.16, -0.04], 3)],
        6 => vec![b([-0.9, 0.0, -1.2], [0.9, 0.012, 1.2], 0), b([-0.8, 0.012, -1.1], [0.8, 0.016, 1.1], 1)],
        7 => vec![b([-0.18, 0.0, -0.18], [0.18, 0.35, 0.18], 1), b([-0.32, 0.35, -0.32], [0.32, 0.7, 0.32], 0), b([-0.24, 0.7, -0.24], [0.24, 1.05, 0.24], 0), b([-0.14, 1.05, -0.14], [0.14, 1.3, 0.14], 0)],
        8 => { let mut v = vec![b([-0.5, 0.0, -0.17], [0.5, 1.9, 0.17], 0)]; for (k, y) in [0.08f32, 0.52, 0.96, 1.4].iter().enumerate() { for i in 0..9 { let x = -0.44 + i as f32 * 0.098; let tall = 0.3 + ((i * 7 + k * 3) % 5) as f32 * 0.02; v.push(b([x, *y, -0.18], [x + 0.08, y + tall, -0.12], if (i + k) % 3 == 0 { 1 } else if (i + k) % 3 == 1 { 3 } else { 2 })); } } v }
        9 => vec![b([-0.8, 0.72, -0.45], [0.8, 0.78, 0.45], 0), b([-0.75, 0.0, -0.4], [-0.69, 0.72, -0.34], 1), b([0.69, 0.0, -0.4], [0.75, 0.72, -0.34], 1), b([-0.75, 0.0, 0.34], [-0.69, 0.72, 0.4], 1), b([0.69, 0.0, 0.34], [0.75, 0.72, 0.4], 1)],
        10 => vec![b([-0.22, 0.43, -0.22], [0.22, 0.48, 0.22], 0), b([-0.22, 0.48, 0.18], [0.22, 0.95, 0.22], 0), b([-0.2, 0.0, -0.2], [-0.16, 0.43, -0.16], 1), b([0.16, 0.0, -0.2], [0.2, 0.43, -0.16], 1), b([-0.2, 0.0, 0.16], [-0.16, 0.43, 0.2], 1), b([0.16, 0.0, 0.16], [0.2, 0.43, 0.2], 1)],
        11 => vec![b([-0.7, 0.72, -0.35], [0.7, 0.76, 0.35], 0), b([-0.68, 0.0, -0.33], [-0.62, 0.72, 0.33], 1), b([0.2, 0.0, -0.33], [0.68, 0.72, 0.33], 1), b([0.24, 0.42, -0.34], [0.64, 0.6, -0.33], 0)],
        12 => vec![b([-0.9, 0.0, -0.3], [0.9, 0.86, 0.3], 1), b([-0.92, 0.86, -0.32], [0.92, 0.9, 0.32], 0)],
        13 => vec![b([-0.6, 0.9, -0.06], [0.6, 2.1, 0.0], 0), b([-0.55, 0.95, -0.04], [-0.02, 2.05, 0.0], 4), b([0.02, 0.95, -0.04], [0.55, 2.05, 0.0], 4), b([-0.66, 0.86, -0.12], [0.66, 0.92, 0.0], 0)],
        14 => vec![b([-0.48, 0.0, -0.05], [0.48, 2.05, 0.0], 0), b([0.3, 0.95, -0.08], [0.38, 1.0, -0.05], 1)],
        15 => vec![b([-0.45, 1.25, -0.04], [0.45, 1.85, 0.0], 1), b([-0.4, 1.3, -0.045], [0.4, 1.8, -0.04], 0)],
        16 => { let mut v = vec![b([-0.5, 1.4, -0.22], [0.5, 1.44, 0.0], 0)]; for i in 0..7 { let x = -0.45 + i as f32 * 0.12; v.push(b([x, 1.44, -0.2], [x + 0.09, 1.44 + 0.2 + (i % 3) as f32 * 0.03, -0.04], if i % 2 == 0 { 1 } else { 3 })); } v }
        17 => vec![b([-0.18, 0.0, -0.18], [0.18, 0.04, 0.18], 1), b([-0.02, 0.04, -0.02], [0.02, 1.35, 0.02], 1), b([-0.2, 1.3, -0.2], [0.2, 1.6, 0.2], 4)],
        _ => vec![b([-0.25, -0.08, -0.25], [0.25, 0.0, 0.25], 4)],
    }
}

// ---------------------------------------------------------------------------------------------------------------- the renderer
#[derive(Clone, Copy)] enum Mat { Floor, Back, Left, Right, Ceil, Solid { c: [f32; 3], glow: f32, item: u32 } }
struct Tri { v: [Vec3; 3], n: Vec3, mat: Mat }
struct Cam { eye: Vec3, fwd: Vec3, right: Vec3, up: Vec3, f: f32 }
impl Cam {
    fn new(doc: &Doc) -> Cam {
        let (w, d, h) = (doc.w, doc.d, doc.h);
        let (eye, at) = match doc.cam { 1 => (Vec3::new(w * 0.08, 1.65, d * 0.05), Vec3::new(w * 0.65, 1.0, d * 0.8)), 2 => (Vec3::new(w * 0.92, 1.65, d * 0.05), Vec3::new(w * 0.35, 1.0, d * 0.8)), 3 => (Vec3::new(w * 0.5, 0.55, -d * 0.1), Vec3::new(w * 0.5, 1.25, d)),
            4 => (Vec3::new(w * 0.5, h * 0.94, -d * 0.05), Vec3::new(w * 0.5, 0.2, d * 0.7)), _ => (Vec3::new(w * 0.5, 1.5, -d * 0.18), Vec3::new(w * 0.5, 1.15, d)) };
        let fwd = (at - eye).normalize(); let right = fwd.cross(Vec3::Y).normalize(); let up = right.cross(fwd); Cam { eye, fwd, right, up, f: 1.0 / (doc.fov.clamp(25.0, 110.0).to_radians() * 0.5).tan() }
    }
    fn view(&self, p: Vec3) -> Vec3 { let q = p - self.eye; Vec3::new(q.dot(self.right), q.dot(self.up), q.dot(self.fwd)) }
    /// The ray through a point of the picture (0..1 across and down).
    fn ray(&self, u: f32, v: f32, aspect: f32) -> Vec3 { (self.fwd + self.right * ((u * 2.0 - 1.0) * aspect / self.f) - self.up * ((v * 2.0 - 1.0) / self.f)).normalize() }
}
/// An item's blocks placed in the room, with where it sits (wall pieces are pushed against the wall they face away from).
fn placed(doc: &Doc, it: &Item) -> (Vec<(Vec3, Vec3, u8)>, f32) {
    let ang = it.rot.to_radians(); let (s, c) = ang.sin_cos(); let sc = it.scale.clamp(0.3, 3.0);
    let ps = parts(it.kind); let ceiling = it.kind == 18; let y0 = if ceiling { doc.h } else { 0.0 };
    (ps.iter().map(|p| { let corner = |x: f32, z: f32| Vec3::new(x * c - z * s, 0.0, x * s + z * c) * sc; let mut lo = Vec3::splat(f32::MAX); let mut hi = Vec3::splat(f32::MIN);
        for x in [p.lo.x, p.hi.x] { for z in [p.lo.z, p.hi.z] { let q = corner(x, z); lo = lo.min(q); hi = hi.max(q); } }
        (Vec3::new(lo.x + it.x, y0 + p.lo.y * sc, lo.z + it.z), Vec3::new(hi.x + it.x, y0 + p.hi.y * sc, hi.z + it.z), p.slot) }).collect(), sc)
}
fn rgbf(c: [u8; 3]) -> [f32; 3] { [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0] }
fn scene(doc: &Doc) -> (Vec<Tri>, Vec<(Vec3, f32)>) {
    let mut tris = vec![]; let (w, d, h) = (doc.w, doc.d, doc.h);
    let mut quad = |a: Vec3, b: Vec3, c: Vec3, e: Vec3, mat: Mat| { let n = (b - a).cross(e - a).normalize_or_zero(); tris.push(Tri { v: [a, b, c], n, mat }); tris.push(Tri { v: [a, c, e], n, mat }); };
    quad(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, d), Vec3::new(w, 0.0, d), Vec3::new(w, 0.0, 0.0), Mat::Floor);
    quad(Vec3::new(0.0, 0.0, d), Vec3::new(0.0, h, d), Vec3::new(w, h, d), Vec3::new(w, 0.0, d), Mat::Back);
    quad(Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, h, -2.0), Vec3::new(0.0, h, d), Vec3::new(0.0, 0.0, d), Mat::Left);
    quad(Vec3::new(w, 0.0, d), Vec3::new(w, h, d), Vec3::new(w, h, -2.0), Vec3::new(w, 0.0, -2.0), Mat::Right);
    if doc.ceiling { quad(Vec3::new(0.0, h, -2.0), Vec3::new(w, h, -2.0), Vec3::new(w, h, d), Vec3::new(0.0, h, d), Mat::Ceil); }
    let mut lights = vec![];
    for (k, it) in doc.items.iter().enumerate() {
        let (blocks, sc) = placed(doc, it); let (c1, c2) = (rgbf(it.color), rgbf(it.color2)); let lamp = matches!(it.kind, 17 | 18);
        for (lo, hi, slot) in blocks {
            let glass = slot == 4; let c = match slot { 0 => c1, 1 => c2, 2 => [0.92, 0.9, 0.86], 3 => [0.16, 0.15, 0.15], _ => if lamp { c1 } else { c2 } }; let glow = if glass && (it.on || !lamp) { if lamp { 1.0 } else { 0.85 } } else { 0.0 };
            let mat = Mat::Solid { c, glow, item: k as u32 + 1 };
            let p = |x: f32, y: f32, z: f32| Vec3::new(if x > 0.0 { hi.x } else { lo.x }, if y > 0.0 { hi.y } else { lo.y }, if z > 0.0 { hi.z } else { lo.z });
            quad(p(-1., 1., -1.), p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), mat); quad(p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.), mat);
            quad(p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.), p(1., -1., -1.), mat); quad(p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.), p(-1., -1., 1.), mat);
            quad(p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.), p(-1., -1., -1.), mat); quad(p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.), p(1., -1., 1.), mat);
        }
        if lamp && it.on { lights.push((Vec3::new(it.x, if it.kind == 18 { doc.h - 0.15 } else { 1.45 * sc }, it.z), sc)); }
    }
    (tris, lights)
}
fn pattern(s: &Surface, a: f32, b: f32) -> [f32; 3] {
    let c = rgbf(s.color); let h = |i: i32, j: i32| { let mut v = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77); v ^= v >> 15; v = v.wrapping_mul(0x2C1B_3C6D); v ^= v >> 13; (v >> 8) as f32 / 16_777_216.0 };
    let k = match s.pattern {
        1 => { let row = (b / 0.18).floor(); let off = h(row as i32, 3) * 1.4; let col = ((a + off) / 1.4).floor(); let seam = (b / 0.18).fract() < 0.05 || ((a + off) / 1.4).fract() < 0.008; if seam { 0.62 } else { 0.86 + 0.24 * h(row as i32, col as i32) } }
        2 => { let (fa, fb) = ((a / 0.5).fract(), (b / 0.5).fract()); if fa < 0.03 || fb < 0.03 { 0.72 } else { 0.96 + 0.06 * h((a / 0.5) as i32, (b / 0.5) as i32) } }
        3 => if (a / 0.16).floor() as i32 % 2 == 0 { 1.0 } else { 0.88 },
        4 => if ((a / 0.5).floor() as i32 + (b / 0.5).floor() as i32) % 2 == 0 { 1.0 } else { 0.62 },
        _ => 1.0,
    };
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Render the room: `w` x `h` RGBA, and which item each pixel shows (0 = none) for picking.
fn render(doc: &Doc, w: usize, h: usize) -> (Vec<u8>, Vec<u32>) {
    let cam = Cam::new(doc); let (tris, lights) = scene(doc); let aspect = w as f32 / h as f32;
    let mut zbuf = vec![f32::MAX; w * h]; let mut out = vec![[0f32; 3]; w * h]; let mut ids = vec![0u32; w * h];
    let (amb, sun_c, sun_d, sky) = match doc.light { 0 => ([0.55, 0.56, 0.6], [0.55, 0.53, 0.48], Vec3::new(0.45, -0.75, 0.5).normalize(), [0.75, 0.88, 1.0]), 1 => ([0.3, 0.25, 0.26], [0.55, 0.32, 0.16], Vec3::new(0.8, -0.35, 0.45).normalize(), [1.0, 0.62, 0.38]), _ => ([0.06, 0.07, 0.11], [0.05, 0.07, 0.12], Vec3::new(0.3, -0.8, 0.5).normalize(), [0.1, 0.13, 0.25]) };
    let foot: Vec<(Vec2, Vec2)> = doc.items.iter().filter(|it| !KINDS[it.kind as usize % KINDS.len()].2 && it.kind != 18 && it.kind != 6).map(|it| { let (bl, _) = placed(doc, it); let lo = bl.iter().fold(Vec2::splat(f32::MAX), |m, b| m.min(Vec2::new(b.0.x, b.0.z))); let hi = bl.iter().fold(Vec2::splat(f32::MIN), |m, b| m.max(Vec2::new(b.1.x, b.1.z))); (lo, hi) }).collect();
    let shade = |p: Vec3, n: Vec3, mat: Mat| -> [f32; 3] {
        let (base, glow) = match mat { Mat::Floor => (pattern(&doc.floor, p.x, p.z), 0.0), Mat::Back => (pattern(&doc.walls, p.x, p.y), 0.0), Mat::Left | Mat::Right => (pattern(&doc.walls, p.z, p.y), 0.0), Mat::Ceil => (rgbf([236, 232, 224]), 0.0), Mat::Solid { c, glow, .. } => (c, glow) };
        // glass shows the sky, a lit lamp shade glows warm
        if glow > 0.0 { let tint = if base[2] > base[0] { sky } else { [1.0, 0.92, 0.75] }; return [0, 1, 2].map(|i| base[i] * (1.0 - glow) + tint[i] * glow * 1.15); }
        // soft darkening where surfaces meet, and under furniture standing on the floor
        let mut ao = 1.0f32;
        match mat { Mat::Floor => { let edge = p.x.min(doc.w - p.x).min(doc.d - p.z).max(0.0); ao *= 1.0 - 0.32 * (-edge / 0.3).exp(); let mut occ = 0.0f32; for (lo, hi) in &foot { let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0); let dz = (lo.y - p.z).max(p.z - hi.y).max(0.0); occ += (1.0 - (dx * dx + dz * dz).sqrt() / 0.4).max(0.0) * 0.38; } ao *= 1.0 - occ.min(0.55); }
            Mat::Back | Mat::Left | Mat::Right => { let side = match mat { Mat::Back => p.x.min(doc.w - p.x), _ => doc.d - p.z }; ao *= (1.0 - 0.3 * (-p.y / 0.35).exp()) * (1.0 - 0.25 * (-side.max(0.0) / 0.3).exp()) * (1.0 - 0.2 * (-(doc.h - p.y).max(0.0) / 0.3).exp()); }
            _ => {} }
        let mut l = [amb[0] * ao, amb[1] * ao, amb[2] * ao]; let sun = n.dot(-sun_d).max(0.0); for i in 0..3 { l[i] += sun_c[i] * sun * (0.6 + 0.4 * ao); }
        for (lp, s) in &lights { let dv = *lp - p; let dist = dv.length().max(0.05); let lam = (n.dot(dv / dist)).max(0.0) * 0.8 + 0.2; let k = 1.7 * s / (1.0 + (dist / 1.25).powi(2)) * lam * ao; for (i, c) in [1.0, 0.76, 0.48].iter().enumerate() { l[i] += c * k; } }
        [0, 1, 2].map(|i| { let v = base[i] * l[i]; 1.0 - (-v * 1.6).exp() })
    };
    let near = 0.05;
    for t in &tris {
        // clip to the near plane in camera space, then fan into triangles
        let vs: Vec<(Vec3, Vec3)> = t.v.iter().map(|p| (cam.view(*p), *p)).collect(); let mut poly: Vec<(Vec3, Vec3)> = vec![];
        for i in 0..3 { let (a, b) = (vs[i], vs[(i + 1) % 3]); if a.0.z >= near { poly.push(a); } if (a.0.z >= near) != (b.0.z >= near) { let k = (near - a.0.z) / (b.0.z - a.0.z); poly.push((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)); } }
        if poly.len() < 3 { continue; } if (cam.eye - t.v[0]).dot(t.n) < 0.0 && !matches!(t.mat, Mat::Solid { .. }) { continue; }
        let proj = |v: Vec3| Vec2::new((v.x / v.z * cam.f / aspect * 0.5 + 0.5) * w as f32, (0.5 - v.y / v.z * cam.f * 0.5) * h as f32);
        for k in 1..poly.len() - 1 {
            let tri = [poly[0], poly[k], poly[k + 1]]; let s = tri.map(|v| proj(v.0)); let iz = tri.map(|v| 1.0 / v.0.z);
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]); if area.abs() < 1e-6 { continue; }
            let (x0, x1) = (s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil() as usize).min(w));
            let (y0, y1) = (s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil() as usize).min(h));
            for y in y0..y1 { for x in x0..x1 { let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area; let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area; let w2 = 1.0 - w0 - w1; if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
                let inv = w0 * iz[0] + w1 * iz[1] + w2 * iz[2]; let z = 1.0 / inv; let i = y * w + x; if z >= zbuf[i] { continue; } zbuf[i] = z;
                let wp = (tri[0].1 * (w0 * iz[0]) + tri[1].1 * (w1 * iz[1]) + tri[2].1 * (w2 * iz[2])) * z; let n = if t.n.dot(cam.eye - wp) < 0.0 { -t.n } else { t.n };
                out[i] = shade(wp, n, t.mat); ids[i] = if let Mat::Solid { item, .. } = t.mat { item } else { 0 }; } }
        }
    }
    // a thin dark line where depth jumps: crisp edges on the furniture, like an inked background
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h { for x in 0..w { let i = y * w + x; let z = zbuf[i]; let mut edge = 0.0f32;
        for (dx, dy) in [(1i32, 0i32), (0, 1)] { let (nx, ny) = (x as i32 + dx, y as i32 + dy); if nx < w as i32 && ny < h as i32 { let j = ny as usize * w + nx as usize; if ids[i] != ids[j] && (ids[i] != 0 || ids[j] != 0) && (zbuf[j] - z).abs() > 0.02 * z.min(zbuf[j]) { edge = 0.35; } } }
        let c = out[i]; px[i * 4..i * 4 + 4].copy_from_slice(&[((c[0] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8, ((c[1] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8, ((c[2] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8, 255]); } }
    (px, ids)
}

pub struct Rooms { doc: Doc, seen: Doc, rev: u64, sel: Option<usize>, tex: Option<(egui::TextureHandle, u64, usize)>, ids: Vec<u32>, view_w: usize, drag: bool, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Rooms::fresh()) }
impl Rooms {
    fn fresh() -> Rooms { Rooms { doc: Doc::default(), seen: Doc::default(), rev: 0, sel: None, tex: None, ids: vec![], view_w: 0, drag: false, todo: vec![] } }
    /// Keep a wall piece on the wall nearest to where it is put, facing into the room.
    fn snap(doc: &Doc, it: &mut Item) {
        if !KINDS[it.kind as usize % KINDS.len()].2 { it.x = it.x.clamp(0.1, doc.w - 0.1); it.z = it.z.clamp(0.1, doc.d - 0.1); return; }
        let (dl, dr, db) = (it.x, doc.w - it.x, doc.d - it.z);
        if db <= dl && db <= dr { it.z = doc.d; it.rot = 0.0; it.x = it.x.clamp(0.5, doc.w - 0.5); } else if dl < dr { it.x = 0.0; it.rot = 90.0; it.z = it.z.clamp(0.5, doc.d - 0.5); } else { it.x = doc.w; it.rot = -90.0; it.z = it.z.clamp(0.5, doc.d - 0.5); }
    }
    fn add(&mut self, kind: u8) { let k = KINDS[kind as usize]; let mut it = Item { kind, x: self.doc.w * 0.5, z: self.doc.d * 0.55, color: k.3, color2: k.4, ..Item::default() }; Rooms::snap(&self.doc, &mut it); self.doc.items.push(it); self.sel = Some(self.doc.items.len() - 1); }
    fn run(&mut self, what: &str) {
        match what {
            "render" => { let (w, h) = SIZES[self.doc.size as usize % 3]; let doc = self.doc.clone();
                fd::save(|| rfd::FileDialog::new().set_title("Save the background").add_filter("PNG", &["png"]).set_file_name("room.png"), move |path| {
                    // drawn at twice the size and scaled down, for smooth edges
                    let (px, _) = render(&doc, w as usize * 2, h as usize * 2); let big = image::RgbaImage::from_raw(w * 2, h * 2, px).ok_or("render failed")?; let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
                    let b = crate::project::png(w, h, small.as_raw(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?; std::fs::write(path, b).map_err(|e| e.to_string())?; Ok(format!("Rendered {}x{} to {}", w, h, path.display())) }); }
            "dup" => if let Some(k) = self.sel { let mut it = self.doc.items[k].clone(); it.x += 0.4; it.z -= 0.3; Rooms::snap(&self.doc, &mut it); self.doc.items.push(it); self.sel = Some(self.doc.items.len() - 1); },
            "delete" => if let Some(k) = self.sel.take() { if k < self.doc.items.len() { self.doc.items.remove(k); } },
            "turn" => if let Some(k) = self.sel { if !KINDS[self.doc.items[k].kind as usize % KINDS.len()].2 { self.doc.items[k].rot = (self.doc.items[k].rot + 90.0) % 360.0; } },
            "empty" => { self.doc.items.clear(); self.sel = None; }
            _ => {}
        }
    }
}
impl Tab for Rooms {
    fn id(&self) -> &'static str { "rooms" }
    fn title(&self) -> &'static str { "ROOMS" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone(); self.sel = self.sel.filter(|k| *k < self.doc.items.len());
        egui::Panel::top("rooms_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Camera").color(theme::BONE3)); for (i, c) in CAMS.iter().enumerate() { ui.selectable_value(&mut self.doc.cam, i as u8, *c); }
            ui.label(egui::RichText::new("Lens").color(theme::BONE3)); ui.add(theme::slider(&mut self.doc.fov, 30.0..=100.0).show_value(false)).on_hover_text("Wide or narrow view");
            ui.separator(); for (i, l) in LIGHTS.iter().enumerate() { ui.selectable_value(&mut self.doc.light, i as u8, *l); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new("Render…").strong().color(theme::INK0)).fill(theme::EMBER)).on_hover_text("Save the background as a PNG").clicked() { self.todo.push("render"); }
                egui::ComboBox::from_id_salt("rooms_size").width(110.0).selected_text(format!("{} x {}", SIZES[self.doc.size as usize % 3].0, SIZES[self.doc.size as usize % 3].1)).show_ui(ui, |ui| { for (i, s) in SIZES.iter().enumerate() { ui.selectable_value(&mut self.doc.size, i as u8, format!("{} x {}", s.0, s.1)); } });
            });
        }); });
        egui::Panel::left("rooms_lib").default_size(190.0).size_range(160.0..=280.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new("Click to add to the room").small().color(theme::BONE3)); let mut shelf = "";
            for (k, (name, group, wall, c, _)) in KINDS.iter().enumerate() { if *group != shelf { shelf = group; ui.add_space(6.0); ui.label(egui::RichText::new(group.to_uppercase()).font(egui::FontId::new(11.0, theme::logo_font())).color(theme::BONE3)); }
                ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover()); ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2])); if ui.add(egui::Button::new(*name).frame(false)).on_hover_text(if *wall { "Goes on the nearest wall" } else { "Stands on the floor" }).clicked() { self.add(k as u8); } }); }
        }); }));
        egui::Panel::right("rooms_props").default_size(270.0).size_range(230.0..=380.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let head = |ui: &mut egui::Ui, t: &str| { ui.add_space(8.0); ui.label(egui::RichText::new(t).font(egui::FontId::new(11.5, theme::logo_font())).color(theme::BONE3)); };
            fn row(ui: &mut egui::Ui, l: &str, f: impl FnOnce(&mut egui::Ui)) { ui.horizontal(|ui| { ui.add_sized([74.0, 20.0], egui::Label::new(egui::RichText::new(l).color(theme::BONE2))); f(ui); }); }
            match self.sel { Some(k) => { let (w, d) = (self.doc.w, self.doc.d); let it = &mut self.doc.items[k]; let kind = KINDS[it.kind as usize % KINDS.len()];
                    head(ui, &kind.0.to_uppercase()); let wall = kind.2;
                    row(ui, "Across", |ui| { ui.add(theme::slider(&mut it.x, 0.0..=w).show_value(false)); }); if !wall || it.rot != 0.0 { row(ui, "Depth", |ui| { ui.add(theme::slider(&mut it.z, 0.0..=d).show_value(false)); }); }
                    if !wall { row(ui, "Turn", |ui| { ui.add(theme::drag_value(&mut it.rot).range(-360.0..=360.0).speed(1.0).suffix("°")); if ui.button("90°").clicked() { it.rot = (it.rot + 90.0) % 360.0; } }); }
                    row(ui, "Size", |ui| { ui.add(theme::slider(&mut it.scale, 0.5..=2.0).show_value(false)); });
                    row(ui, "Colours", |ui| { ui.color_edit_button_srgb(&mut it.color); ui.color_edit_button_srgb(&mut it.color2); });
                    if matches!(it.kind, 17 | 18) { ui.checkbox(&mut it.on, "Light on"); }
                    ui.horizontal(|ui| { if ui.button("Duplicate").clicked() { self.todo.push("dup"); } if ui.button(egui::RichText::new("Delete").color(theme::DANGER)).on_hover_text("Del").clicked() { self.todo.push("delete"); } }); }
                None => { ui.label(egui::RichText::new("Click furniture in the picture to change it; drag to move it.").color(theme::BONE2)); } }
            head(ui, "ROOM"); let d = &mut self.doc;
            row(ui, "Width", |ui| { ui.add(theme::drag_value(&mut d.w).range(2.0..=12.0).speed(0.02).suffix(" m")); }); row(ui, "Depth", |ui| { ui.add(theme::drag_value(&mut d.d).range(2.0..=12.0).speed(0.02).suffix(" m")); }); row(ui, "Height", |ui| { ui.add(theme::drag_value(&mut d.h).range(2.2..=5.0).speed(0.01).suffix(" m")); });
            for (l, s, id) in [("Floor", &mut d.floor, "rf"), ("Walls", &mut d.walls, "rw")] { row(ui, l, |ui| { ui.color_edit_button_srgb(&mut s.color); egui::ComboBox::from_id_salt(id).width(92.0).selected_text(PATTERNS[s.pattern as usize % 5]).show_ui(ui, |ui| { for (i, p) in PATTERNS.iter().enumerate() { ui.selectable_value(&mut s.pattern, i as u8, *p); } }); }); }
            ui.checkbox(&mut d.ceiling, "Ceiling"); ui.add_space(8.0); if ui.button("Empty the room").clicked() { self.todo.push("empty"); }
        }); }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(14))).show(ui, |ui| {
            let avail = ui.available_size(); let (sw, sh) = SIZES[self.doc.size as usize % 3]; let aspect = sw as f32 / sh as f32; let vw = avail.x.min(avail.y * aspect); let size = vec2(vw, vw / aspect);
            let ppp = ctx.pixels_per_point(); let pw = ((size.x * ppp) as usize).clamp(64, 1400); let ph = (pw as f32 / aspect) as usize;
            if self.tex.as_ref().is_none_or(|t| t.1 != self.rev || t.2 != pw) { let (px, ids) = render(&self.doc, pw, ph); self.ids = ids; self.view_w = pw; let img = egui::ColorImage::from_rgba_unmultiplied([pw, ph], &px);
                match &mut self.tex { Some(t) => { t.0.set(img, egui::TextureOptions::LINEAR); t.1 = self.rev; t.2 = pw; } None => self.tex = Some((ctx.load_texture("rooms_view", img, egui::TextureOptions::LINEAR), self.rev, pw)) } }
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag()); let rect = Rect::from_center_size(ui.max_rect().center(), size).intersect(rect.expand(1000.0));
            if let Some(t) = &self.tex { ui.painter().image(t.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
            let pick = |q: egui::Pos2| -> Option<usize> { let (u, v) = ((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height()); if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) { return None; } let (x, y) = ((u * pw as f32) as usize, (v * ph as f32) as usize); self.ids.get(y * pw + x).filter(|i| **i > 0).map(|i| *i as usize - 1) };
            if let Some(q) = resp.interact_pointer_pos() {
                if resp.drag_started() { self.sel = pick(q); self.drag = self.sel.is_some(); }
                if resp.clicked() { self.sel = pick(q); }
                if self.drag && resp.dragged() { if let Some(k) = self.sel { let cam = Cam::new(&self.doc); let dir = cam.ray((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height(), aspect);
                    if dir.y < -0.01 { let t = -cam.eye.y / dir.y; let hit = cam.eye + dir * t; let doc = self.doc.clone(); let it = &mut self.doc.items[k]; it.x = hit.x; it.z = hit.z; Rooms::snap(&doc, it); } } }
            }
            if resp.drag_stopped() { self.drag = false; }
            if let Some(k) = self.sel { if let Some(it) = self.doc.items.get(k) { ui.painter().text(rect.left_top() + vec2(10.0, 10.0), egui::Align2::LEFT_TOP, KINDS[it.kind as usize % KINDS.len()].0, egui::FontId::new(13.0, theme::semibold()), theme::BONE); } }
            resp.on_hover_text("Click furniture to pick it, drag to move it along the floor (wall pieces slide along the walls)");
        });
        if ctx.memory(|m| m.focused().is_none()) { let (del, r) = ctx.input(|i| (i.key_pressed(egui::Key::Delete), i.key_pressed(egui::Key::R))); if del { self.todo.push("delete"); } if r { self.todo.push("turn"); } }
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Click a piece in the list on the left to add it; windows, doors, paintings and wall shelves go on the nearest wall\nClick furniture in the picture to pick it, drag to move it; R turns it, Del removes it\nThe right panel sets its place, size and colours, and the room's size, floor and walls\nCamera and Lens frame the shot; Day, Evening and Night change the light (lamps can be switched on and off)\nRender saves the background at the chosen size" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { vec![] } else { vec![("room.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { let rev = self.rev + 1; *self = Rooms { rev, ..Rooms::fresh() }; self.doc = e.get("room.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.doc.clone(); }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Rooms { rev, ..Rooms::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Render the background", "render"), ("Empty the room", "empty")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["render", "empty"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_starter_room_renders_and_picks() {
        let doc = Doc::default(); let (px, ids) = render(&doc, 320, 180); assert_eq!(px.len(), 320 * 180 * 4); assert!(ids.iter().any(|i| *i > 0), "no furniture visible");
        let mean: f32 = px.chunks_exact(4).map(|c| c[0] as f32).sum::<f32>() / (320.0 * 180.0); assert!(mean > 20.0 && mean < 240.0, "{mean}");
        for cam in 0..5 { for light in 0..3 { let d = Doc { cam, light, ..Doc::default() }; let (p, _) = render(&d, 80, 45); assert!(p.chunks_exact(4).any(|c| c[0] > 10)); } }
        let mut it = Item { kind: 13, x: 4.9, z: 1.5, ..Item::default() }; Rooms::snap(&doc, &mut it); assert_eq!((it.x, it.rot), (doc.w, -90.0)); let mut f = Item { kind: 0, x: 9.0, z: -1.0, ..Item::default() }; Rooms::snap(&doc, &mut f); assert!(f.x < doc.w && f.z > 0.0);
        for k in 0..KINDS.len() as u8 { assert!(!parts(k).is_empty()); }
    }
}
