//! Kiln's look, shared by the wall (home screen) and every module: the palette, a ceramic glaze per module, the module marks, and
//! the baked textures. The wall is a red-brick chimney lit from below by a bed of embers; the header everywhere is a cedar beam.
//! Light always comes from below, so lower faces catch warm light and upper faces fall into shadow. Shading is done in discrete
//! bevel faces and per course, never as a smooth screen-wide gradient or a gloss, and nothing animates on its own.
use crate::{suite, theme};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Stroke};

/// Fired clay, a few shades so no two neighbours match.
const CLAY: [[f32; 3]; 5] = [[150.0, 60.0, 45.0], [137.0, 53.0, 41.0], [161.0, 72.0, 53.0], [126.0, 49.0, 39.0], [145.0, 65.0, 49.0]];
/// Colour of the ember light.
const FIRE: [f32; 3] = [255.0, 128.0, 48.0];
/// The red of a plain brick, for small bricks drawn in the UI (the Wall button).
pub const BRICK: Color32 = Color32::from_rgb(146, 60, 45);
/// Lettering pressed into a brick.
pub const INK: Color32 = Color32::from_rgb(28, 18, 16);
pub const BEAM_H: f32 = 52.0;

/// The glaze a module's brick is fired with. Ceramic colours: celadon, cobalt, amber, copper green, ash...
pub fn glaze(id: &str) -> Color32 {
    let c = match id {
        "rig" => [220, 140, 122], "model" => [70, 112, 186], "level" => [104, 150, 132], "animate" => [140, 126, 204], "paint" => [228, 158, 66], "texture" => [196, 158, 82],
        "story" => [160, 98, 162], "fonts" => [222, 206, 166], "audio" => [70, 168, 156], "cut" => [222, 106, 70], "pixel" => [142, 184, 138],
        "board" => [96, 150, 188], "notes" => [216, 180, 94], "mind" => [172, 140, 204], "scribe" => [128, 158, 196], "present" => [230, 162, 108],
        "database" => [98, 162, 128], "assets" => [156, 166, 176], "particles" => [214, 96, 150], "brushes" => [196, 120, 200], "tiles" => [72, 150, 170], "ref" => [176, 160, 140], "rooms" => [150, 118, 180], "pose" => [222, 170, 110], "foley" => [200, 122, 80], "jams" => [236, 120, 96], "playtest" => [200, 90, 90], _ => [180, 170, 160],
    };
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The module's mark around `c`; at `s` 1.0 it fills a 36 px box.
pub fn mark(p: &Painter, id: &str, c: Pos2, s: f32, col: Color32) {
    let st = Stroke::new((2.0 * s).max(1.2), col); let at = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let l = |a: (f32, f32), b: (f32, f32)| { p.line_segment([at(a.0, a.1), at(b.0, b.1)], st); };
    let boxed = |x: f32, y: f32, w: f32, h: f32| { p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h) * s), 3.0 * s, st, egui::StrokeKind::Middle); };
    let fill = |x: f32, y: f32, w: f32, h: f32| { p.rect_filled(Rect::from_min_size(at(x, y), vec2(w, h) * s), 1.5 * s, col); };
    let dot = |x: f32, y: f32, r: f32| { p.circle_filled(at(x, y), r * s, col); };
    let ring = |x: f32, y: f32, r: f32| { p.circle_stroke(at(x, y), r * s, st); };
    match id {
        "rig" => { ring(0.0, -12.0, 4.5); l((0.0, -7.0), (0.0, 4.0)); l((0.0, -3.0), (-10.0, 2.0)); l((0.0, -3.0), (10.0, -6.0)); l((0.0, 4.0), (-7.0, 15.0)); l((0.0, 4.0), (8.0, 14.0)); for q in [(-10.0, 2.0), (10.0, -6.0), (-7.0, 15.0), (8.0, 14.0)] { dot(q.0, q.1, 2.6); } }
        // a burst: a hot centre, rays and loose sparks
        "particles" => { dot(0.0, 0.0, 4.0); for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; let (c, s) = (a.cos(), a.sin()); if k % 2 == 0 { l((c * 7.0, s * 7.0), (c * 14.0, s * 14.0)); } else { dot(c * 12.0, s * 12.0, 2.0); } } }
        // a brush: handle, ferrule and a tapered stroke
        "brushes" => { l((8.0, -16.0), (0.0, -2.0)); boxed(-3.5, -3.0, 6.0, 6.0); let pts: Vec<Pos2> = (0..=10).map(|i| { let t = i as f32 / 10.0; at(-1.0 - t * 14.0, 4.0 + t * 8.0 + (t * 3.0).sin() * 2.0) }).collect(); for (k, w) in pts.windows(2).enumerate() { p.line_segment([w[0], w[1]], Stroke::new((3.2 - k as f32 * 0.28).max(0.6) * s, col)); } }
        // a patch of tiles, some filled
        "tiles" => { for y in 0..3 { for x in 0..3 { let (px, py) = (-15.0 + x as f32 * 10.5, -15.0 + y as f32 * 10.5); if (x + y * 2) % 3 == 0 { fill(px, py, 9.0, 9.0); } else { boxed(px, py, 9.0, 9.0); } } } }
        // two pinned pictures, one over the other
        "ref" => { boxed(-16.0, -14.0, 20.0, 16.0); boxed(-4.0, -4.0, 20.0, 17.0); l((-1.0, 10.0), (5.0, 3.0)); l((5.0, 3.0), (9.0, 7.0)); l((9.0, 7.0), (13.0, 2.0)); dot(0.0, 0.0, 1.6); }
        // a room seen from the corner: back wall, floor line and a window
        "rooms" => { l((-16.0, -14.0), (-6.0, -8.0)); l((-6.0, -8.0), (16.0, -8.0)); l((-6.0, -8.0), (-6.0, 10.0)); l((-6.0, 10.0), (16.0, 10.0)); l((-6.0, 10.0), (-16.0, 16.0)); boxed(2.0, -4.0, 9.0, 8.0); fill(-14.0, 6.0, 6.0, 5.0); }
        // a jointed figure mid-stride: head ring, ball joints on the limbs
        "pose" => { ring(0.0, -14.0, 4.0); l((0.0, -10.0), (1.0, 2.0)); l((0.0, -7.0), (-9.0, -1.0)); l((-9.0, -1.0), (-12.0, -9.0)); l((0.0, -7.0), (8.0, -2.0)); l((8.0, -2.0), (13.0, 3.0)); l((1.0, 2.0), (-6.0, 9.0)); l((-6.0, 9.0), (-8.0, 17.0)); l((1.0, 2.0), (7.0, 9.0)); l((7.0, 9.0), (12.0, 15.0)); for q in [(-9.0, -1.0), (8.0, -2.0), (-6.0, 9.0), (7.0, 9.0), (1.0, 2.0)] { dot(q.0, q.1, 2.4); } }
        // a footprint: the sole and five toes
        "foley" => { p.add(egui::Shape::ellipse_filled(at(0.0, 5.0), vec2(6.5, 10.0) * s, col)); for (k, (x, y)) in [(-7.0f32, -11.0f32), (-2.5, -14.0), (2.0, -14.5), (6.0, -12.5), (8.5, -8.5)].iter().enumerate() { dot(*x, *y, if k == 0 { 2.8 } else { 2.0 }); } }
        // a stopwatch: the race to the deadline
        "jams" => { ring(0.0, 3.0, 12.0); l((0.0, -9.0), (0.0, -13.0)); l((-4.0, -14.0), (4.0, -14.0)); l((9.0, -7.0), (11.0, -9.0)); l((0.0, 3.0), (5.0, -4.0)); l((0.0, 3.0), (0.0, 3.5)); }
        // a bug
        "playtest" => { p.add(egui::Shape::ellipse_stroke(at(0.0, 3.0), vec2(7.0, 10.0) * s, st)); ring(0.0, -10.0, 3.5); l((0.0, -6.0), (0.0, 13.0)); for y in [-2.0f32, 3.0, 8.0] { l((-7.0, y), (-14.0, y - 3.0)); l((7.0, y), (14.0, y - 3.0)); } l((-2.0, -13.0), (-6.0, -17.0)); l((2.0, -13.0), (6.0, -17.0)); }
        // a floor plan: outer walls, an inner wall and a doorway
        "level" => { boxed(-16.0, -14.0, 32.0, 28.0); l((-2.0, -14.0), (-2.0, 2.0)); l((-2.0, 8.0), (-2.0, 14.0)); l((-16.0, 2.0), (-8.0, 2.0)); fill(6.0, 4.0, 6.0, 6.0); }
        "model" => { let (t, m, b) = ((0.0, -15.0), (0.0, 1.0), (0.0, 16.0)); l(t, (14.0, -7.0)); l(t, (-14.0, -7.0)); l((14.0, -7.0), m); l((-14.0, -7.0), m); l((14.0, -7.0), (14.0, 8.0)); l((-14.0, -7.0), (-14.0, 8.0)); l((14.0, 8.0), b); l((-14.0, 8.0), b); l(m, b); }
        "animate" => { l((-16.0, 8.0), (16.0, 8.0)); for x in [-11.0f32, 0.0, 11.0] { p.add(egui::Shape::convex_polygon(vec![at(x, 3.0), at(x + 5.0, 8.0), at(x, 13.0), at(x - 5.0, 8.0)], col, Stroke::NONE)); } p.add(egui::Shape::convex_polygon(vec![at(-6.0, -15.0), at(8.0, -8.0), at(-6.0, -1.0)], col, Stroke::NONE)); }
        "paint" => { l((14.0, -15.0), (-2.0, 3.0)); p.add(egui::Shape::convex_polygon(vec![at(-2.0, 0.0), at(2.0, 5.0), at(-7.0, 14.0), at(-14.0, 14.0), at(-10.0, 6.0)], col, Stroke::NONE)); }
        "pixel" => { for (x, y) in [(-15.0, 6.0), (-5.0, 6.0), (-5.0, -4.0), (5.0, -4.0), (5.0, -14.0), (5.0, 6.0)] { fill(x, y, 9.0, 9.0); } }
        "texture" => { boxed(-15.0, -15.0, 30.0, 30.0); fill(-15.0, -15.0, 15.0, 15.0); fill(0.0, 0.0, 15.0, 15.0); }
        "fonts" => { l((-15.0, 13.0), (-7.0, -13.0)); l((-7.0, -13.0), (1.0, 13.0)); l((-12.0, 4.0), (-2.0, 4.0)); ring(10.0, 7.0, 5.5); l((15.5, 1.0), (15.5, 13.0)); }
        "audio" => { for (i, h) in [8.0f32, 20.0, 30.0, 14.0, 24.0, 10.0].iter().enumerate() { fill(-16.0 + i as f32 * 5.6, -h * 0.5, 3.6, *h); } }
        "cut" => { boxed(-16.0, -11.0, 32.0, 22.0); for x in [-11.0f32, -3.0, 5.0] { fill(x, -8.0, 4.0, 3.0); fill(x, 5.0, 4.0, 3.0); } p.add(egui::Shape::convex_polygon(vec![at(-3.0, -3.0), at(4.0, 0.0), at(-3.0, 3.0)], col, Stroke::NONE)); }
        "story" => { boxed(-16.0, -13.0, 32.0, 21.0); l((-8.0, 8.0), (-11.0, 15.0)); l((-11.0, 15.0), (-1.0, 8.0)); l((-9.0, -6.0), (9.0, -6.0)); l((-9.0, 0.0), (3.0, 0.0)); }
        "scribe" => { boxed(-12.0, -16.0, 24.0, 32.0); for (y, w) in [(-8.0f32, 14.0), (-2.0, 14.0), (4.0, 14.0), (10.0, 8.0)] { l((-7.0, y), (-7.0 + w, y)); } }
        "present" => { boxed(-16.0, -14.0, 32.0, 21.0); l((0.0, 7.0), (0.0, 13.0)); l((-8.0, 15.0), (8.0, 15.0)); fill(-9.0, -3.0, 4.0, 6.0); fill(-2.0, -7.0, 4.0, 10.0); fill(5.0, -9.0, 4.0, 12.0); }
        "database" => { boxed(-16.0, -13.0, 32.0, 26.0); l((-16.0, -4.0), (16.0, -4.0)); l((-16.0, 4.0), (16.0, 4.0)); l((-5.0, -13.0), (-5.0, 13.0)); l((6.0, -13.0), (6.0, 13.0)); }
        "board" => { for (x, h) in [(-16.0f32, 28.0), (-4.5, 18.0), (7.0, 23.0)] { boxed(x, -14.0, 9.0, h); } }
        "notes" => { boxed(-16.0, -14.0, 17.0, 21.0); boxed(0.0, -6.0, 16.0, 20.0); l((-11.0, -8.0), (-4.0, -8.0)); l((5.0, 1.0), (11.0, 1.0)); l((5.0, 7.0), (11.0, 7.0)); }
        "mind" => { dot(0.0, 0.0, 5.5); for q in [(-14.0, -11.0), (14.0, -9.0), (-11.0, 13.0), (13.0, 12.0)] { l((0.0, 0.0), q); ring(q.0, q.1, 3.4); } }
        _ => { boxed(-15.0, -9.0, 30.0, 23.0); l((-15.0, -9.0), (-10.0, -15.0)); l((-10.0, -15.0), (0.0, -15.0)); l((0.0, -15.0), (4.0, -9.0)); }
    }
}

// ---------------------------------------------------------------------------------------------------------------- shading
fn sh(c: [f32; 3], k: f32, fire: f32) -> [f32; 3] { [c[0] * k + FIRE[0] * fire, c[1] * k + FIRE[1] * fire, c[2] * k + FIRE[2] * fire] }
fn rgb(c: [f32; 3]) -> Color32 { Color32::from_rgb(c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8) }
fn f3(c: Color32) -> [f32; 3] { [c.r() as f32, c.g() as f32, c.b() as f32] }
/// Which bevel face a point at these distances from the edges lies on: 0 top, 1 bottom, 2 left, 3 right, 4 the flat face.
/// Corners are mitred, so the faces meet on the diagonals like a chiselled brick.
fn face(dt: f32, db: f32, dl: f32, dr: f32, b: f32) -> usize { let m = dt.min(db).min(dl).min(dr); if m >= b { 4 } else if m == db { 1 } else if m == dt { 0 } else if m == dl { 2 } else { 3 } }
/// Brightness and fire for each face, given how much ember light reaches this course (`l`, 0..1).
fn faces(l: f32) -> [(f32, f32); 5] { [(0.50, 0.0), (0.95, 0.30 * l), (0.82, 0.06 * l), (0.70, 0.02 * l), (0.66 + 0.30 * l, 0.07 * l)] }

/// A glazed brick drawn with shapes, for the UI: the module tile in a top bar, the icons in the module list, the Wall button.
/// `l` is how much ember light falls on it (1 = a brick right above the fire). Same faces as the bricks in the wall.
pub fn glazed_brick(p: &Painter, r: Rect, col: Color32, l: f32) {
    let b = (r.height() * 0.12).clamp(2.0, 7.0); let i = r.shrink(b); let c = f3(col); let f = faces(l);
    let quad = |pts: [Pos2; 4], k: usize| { p.add(egui::Shape::convex_polygon(pts.to_vec(), rgb(sh(c, f[k].0, f[k].1)), Stroke::NONE)); };
    quad([r.left_top(), r.right_top(), i.right_top(), i.left_top()], 0); quad([i.left_bottom(), i.right_bottom(), r.right_bottom(), r.left_bottom()], 1);
    quad([r.left_top(), i.left_top(), i.left_bottom(), r.left_bottom()], 2); quad([i.right_top(), r.right_top(), r.right_bottom(), i.right_bottom()], 3);
    p.rect_filled(i, 0.0, rgb(sh(c, f[4].0, f[4].1)));
}
/// Text pressed into a brick: dark letters with a hairline of light along their upper edge, where the fire below catches the cut.
pub fn stamp(p: &Painter, at: Pos2, align: egui::Align2, text: &str, font: egui::FontId) { p.text(at - vec2(0.0, 1.0), align, text, font.clone(), Color32::from_white_alpha(46)); p.text(at, align, text, font, INK); }

// ---------------------------------------------------------------------------------------------------------------- the wall
fn hash(a: i32, b: i32) -> f32 { let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^= h >> 15; (h >> 8) as f32 / 16_777_216.0 }
/// Smooth value noise in 0..1, features about `cx` by `cy` pixels.
fn noise(x: f32, y: f32, cx: f32, cy: f32) -> f32 { let (fx, fy) = (x / cx, y / cy); let (ix, iy) = (fx.floor() as i32, fy.floor() as i32); let (tx, ty) = (fx - ix as f32, fy - iy as f32); let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (a, b, c, d) = (hash(ix, iy), hash(ix + 1, iy), hash(ix, iy + 1), hash(ix + 1, iy + 1)); (a + (b - a) * sx) * (1.0 - sy) + (c + (d - c) * sx) * sy }

/// The brickwork, in physical pixels: one running bond over the whole screen. The module bricks fill a few courses in the middle
/// of it, `courses[i]` bricks in course `i` (one shelf of the wall each), centred in their course; a course holds `per` bricks, or
/// one fewer when it sits half a brick along.
#[derive(Clone, PartialEq, Debug)]
pub struct Bond { ox: f32, oy: f32, pub bw: f32, pub bh: f32, m: f32, per: usize, courses: Vec<usize>, top: f32, pub floor: f32 }
impl Bond {
    /// The module bricks are centred between `x0` and `x1`, and between `top` and `floor` (where the hearth begins);
    /// `s` is the brick scale (1 = 172 by 56 px: room for a name and a line about the module).
    pub fn new(x0: f32, x1: f32, top: f32, floor: f32, per: usize, courses: &[usize], s: f32) -> Bond {
        let w = x1 - x0; let (bw, bh, m) = ((172.0 * s).round(), (56.0 * s).round(), (6.0 * s).round().max(3.0)); let per = per.max(2);
        let courses: Vec<usize> = if courses.is_empty() { vec![1] } else { courses.iter().enumerate().map(|(r, c)| (*c).min(Self::cap(per, r)).max(1)).collect() };
        let block_h = courses.len() as f32 * (bh + m) - m; let block_w = per as f32 * (bw + m) - m;
        let mut b = Bond { ox: (x0 + (w - block_w) * 0.5).round(), oy: (top + ((floor - top - block_h) * 0.5).max(m)).round(), bw, bh, m, per, courses, top, floor };
        // the courses in use may sit off to one side of the full bond: slide the whole bond so they are centred
        let n = b.count(); let (l, r) = (0..n).map(|i| b.rect(i)).fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.left()), a.1.max(q.right()))); b.ox += (x0 + (w - (r - l)) * 0.5 - l).round(); b
    }
    /// How many bricks a course can hold.
    pub fn cap(per: usize, row: usize) -> usize { if row % 2 == 0 { per } else { per - 1 } }
    pub fn count(&self) -> usize { self.courses.iter().sum() }
    /// The cell under a pixel: (course, place in the course, x and y inside the cell, inside the brick rather than the mortar).
    fn at(&self, x: f32, y: f32) -> (i32, i32, f32, f32, bool) {
        let (pw, ph) = (self.bw + self.m, self.bh + self.m); let row = ((y - self.oy) / ph).floor() as i32; let shift = if row.rem_euclid(2) == 1 { pw * 0.5 } else { 0.0 };
        let col = ((x - self.ox - shift) / pw).floor() as i32; let (u, v) = (x - self.ox - shift - col as f32 * pw, y - self.oy - row as f32 * ph); (row, col, u, v, u < self.bw && v < self.bh)
    }
    /// The module slot a cell holds, if any.
    fn slot(&self, row: i32, col: i32) -> Option<usize> {
        if row < 0 || row as usize >= self.courses.len() || col < 0 { return None; } let (row, col) = (row as usize, col as usize);
        let before: usize = self.courses[..row].iter().sum(); let here = self.courses[row]; let first = (Self::cap(self.per, row) - here) / 2;
        (col >= first && col < first + here).then(|| before + col - first)
    }
    /// Where module slot `i` is, in physical pixels.
    pub fn rect(&self, i: usize) -> Rect {
        let (mut row, mut left) = (0usize, i); while row + 1 < self.courses.len() && left >= self.courses[row] { left -= self.courses[row]; row += 1; }
        let col = (Self::cap(self.per, row) - self.courses[row]) / 2 + left;
        let (pw, ph) = (self.bw + self.m, self.bh + self.m); Rect::from_min_size(pos2(self.ox + if row % 2 == 1 { pw * 0.5 } else { 0.0 } + col as f32 * pw, self.oy + row as f32 * ph), vec2(self.bw, self.bh))
    }
    /// How much ember light reaches the course whose bricks end at `bottom`: full right above the fire, falling off upwards.
    fn light(&self, bottom: f32) -> f32 { let d = ((self.floor - bottom) / (self.floor - self.top).max(1.0)).clamp(0.0, 1.0); 0.08 + 0.92 * (-d * 3.4).exp() }
}

/// Paint the chimney: plain clay bricks, module bricks glazed in `glazes[i]` (`None` = the empty cell where a new module goes),
/// mortar, and the hearth with its embers below `bond.floor`.
pub fn bake_wall(w: usize, h: usize, bond: &Bond, glazes: &[Option<Color32>], s: f32) -> egui::ColorImage {
    use rayon::prelude::*;
    let mut px = vec![Color32::BLACK; w * h]; let bev = (bond.bh * 0.085).max(2.0); let stone = (10.0 * s).round();
    px.par_chunks_mut(w).enumerate().for_each(|(yi, line)| { let y = yi as f32 + 0.5;
        for (xi, out) in line.iter_mut().enumerate() { let x = xi as f32 + 0.5;
            let c = if y >= bond.floor + stone {
                // the ember bed: lumps of black coal and grey ash; only the seams between some lumps still glow
                let lump = noise(x, y, 26.0 * s, 15.0 * s) * 0.7 + noise(x + 31.0, y - 7.0, 9.0 * s, 6.0 * s) * 0.3; let depth = ((y - bond.floor - stone) / (h as f32 - bond.floor - stone).max(1.0)).clamp(0.0, 1.0);
                let live = ((noise(x, y, 120.0 * s, 60.0 * s) - 0.42) * 4.0).clamp(0.0, 1.0); let seam = (1.0 - (lump - 0.5).abs() * 16.0).max(0.0) * live * (0.5 + 0.5 * depth);
                let ash = noise(x, y, 12.0 * s, 8.0 * s); let coal = if lump > 0.6 && ash > 0.62 { [50.0, 45.0, 43.0] } else { [22.0 + 16.0 * lump, 16.0 + 10.0 * lump, 15.0 + 9.0 * lump] };
                let glow = if seam > 0.55 { [255.0, 190.0, 96.0] } else { [236.0, 84.0, 24.0] }; let k = seam.min(1.0);
                [coal[0] * (1.0 - k) + glow[0] * k, coal[1] * (1.0 - k) + glow[1] * k, coal[2] * (1.0 - k) + glow[2] * k]
            } else if y >= bond.floor {
                // the hearth stone the chimney stands on; its lower edge is lit by the fire
                let g = 0.75 + 0.5 * noise(x, y, 6.0 * s, 3.0 * s); let lit: f32 = if y > bond.floor + stone - 3.0 * s { 0.30 } else if y < bond.floor + 2.0 * s { -0.2 } else { 0.0 };
                sh([62.0 * g, 56.0 * g, 54.0 * g], 1.0 + lit.min(0.0), lit.max(0.0))
            } else {
                let (row, col, u, v, mut solid) = bond.at(x, y);
                // each brick has its own chipped corners
                let chip = |k: i32| 1.5 * s + hash(row * 31 + k, col * 17 + 5) * 5.0 * s;
                let (cu, cv) = (u.min(bond.bw - u), v.min(bond.bh - v)); let corner = if u < bond.bw * 0.5 { if v < bond.bh * 0.5 { 0 } else { 1 } } else if v < bond.bh * 0.5 { 2 } else { 3 };
                if solid && cu + cv < chip(corner) { solid = false; }
                let bottom = bond.oy + row as f32 * (bond.bh + bond.m) + bond.bh; let l = bond.light(bottom); let slot = bond.slot(row, col);
                let hole = solid && slot.is_some_and(|i| glazes.get(i).is_some_and(|g| g.is_none()));
                if hole {
                    // an empty cell: deep, its ceiling lit by the fire below
                    let base = [17.0, 12.0, 11.0]; if v < bev * 1.6 { sh(base, 1.0, 0.16 * l) } else if bond.bh - v < bev { sh(base, 0.6, 0.0) } else { base }
                } else if !solid {
                    // mortar sits back from the bricks: the strip right under a brick is lit, the strip right above the next one is in its shadow
                    let grit = 0.86 + 0.12 * ((noise(x, y, 3.0 * s, 3.0 * s) * 3.0).floor() / 3.0) + if hash(xi as i32 / 2 + 7, yi as i32 / 2 + 3) > 0.93 { -0.18 } else { 0.0 }; let base = [60.0 * grit, 52.0 * grit, 49.0 * grit];
                    let joint = if v >= bond.bh { let t = (v - bond.bh) / bond.m; if t < 0.45 { (1.0, 0.10 * l) } else { (0.48, 0.0) } } else { (0.74, 0.02 * l) };
                    sh(base, joint.0 * (0.42 + 0.58 * l), joint.1)
                } else {
                    // flat tones in a few steps (fired clay is mottled, not airbrushed), with hard flecks on top
                    let mottle = ((noise(x + 90.0, y - 30.0, 26.0 * s, 16.0 * s) * 0.65 + noise(x, y, 8.0 * s, 6.0 * s) * 0.35) * 4.0).floor() / 4.0;
                    let fleck = hash(xi as i32 / 2 * 7 + 13, yi as i32 / 2 * 11 + row); let grain = 0.35 + 0.5 * mottle + if fleck > 0.985 { -0.35 } else if fleck > 0.972 { 0.22 } else { 0.0 };
                    let fi = face(v, bond.bh - v, u, bond.bw - u, bev);
                    match slot.and_then(|i| glazes.get(i).copied().flatten()) {
                        // glazed bricks stay readable however dark it is up there: they are lit as if a little nearer the fire
                        Some(g) => { let f = faces(0.55 + 0.45 * l)[fi]; let k = 0.97 + if fleck > 0.992 { -0.12 } else { 0.0 }; let c = f3(g); let rim = if bond.bh - v < 1.4 * s { 0.22 * l } else { 0.0 }; sh([c[0] * k, c[1] * k, c[2] * k], f.0, f.1 + rim) }
                        None => { let tone = (hash(row * 7 + 3, col * 13 + 1) * 5.0) as usize % 5; let k = 0.78 + 0.44 * grain;
                            let f = faces(l)[fi]; let c = CLAY[tone]; let dark = (0.26 + 0.60 * l) * (0.92 - 0.12 * (1.0 - l)); let rim = if bond.bh - v < 1.4 * s { 0.30 * l } else { 0.0 }; sh([c[0] * k * dark, c[1] * k * dark, c[2] * k * dark], f.0, f.1 + rim) }
                    }
                }
            };
            *out = rgb(c);
        } });
    egui::ColorImage::new([w, h], px)
}

/// A cedar beam, `w` by `h` physical pixels: long grain, its lower edge lit by the fire.
pub fn bake_beam(w: usize, h: usize, ppp: f32) -> egui::ColorImage {
    use rayon::prelude::*;
    let mut px = vec![Color32::BLACK; w * h]; let (s, hf) = (ppp, h as f32);
    px.par_chunks_mut(w).enumerate().for_each(|(yi, line)| { let y = yi as f32 + 0.5;
        for (xi, out) in line.iter_mut().enumerate() { let x = xi as f32 + 0.5;
            let grain = noise(x, y, 90.0 * s, 3.6 * s) * 0.6 + noise(x + 17.0, y, 26.0 * s, 1.4 * s) * 0.25 + noise(x, y + 5.0, 260.0 * s, 10.0 * s) * 0.15;
            let band = (grain * 6.0).floor() / 6.0; let line = if (grain * 6.0).fract() < 0.07 { -0.12 } else { 0.0 };
            let mut c = sh([70.0, 40.0, 30.0], 0.74 + 0.5 * band + line, 0.0);
            if y < 2.0 * s { c = sh(c, 0.55, 0.0); } else if y > hf - 3.0 * s { c = sh(c, 1.05, 0.16); }
            *out = rgb(c);
        } });
    egui::ColorImage::new([w, h], px)
}
pub type BeamCache = Option<(egui::TextureHandle, [usize; 2])>;
/// Paint the beam across `rect` (the texture is kept and only remade when the size changes).
pub fn beam(ui: &egui::Ui, cache: &mut BeamCache, rect: Rect) {
    let ppp = ui.ctx().pixels_per_point(); let size = [(rect.width() * ppp).round().max(1.0) as usize, (rect.height() * ppp).round().max(1.0) as usize];
    if cache.as_ref().is_none_or(|c| c.1 != size) { let img = bake_beam(size[0], size[1], ppp); match cache { Some(c) => { c.0.set(img, egui::TextureOptions::NEAREST); c.1 = size; } None => *cache = Some((ui.ctx().load_texture("kiln_beam", img, egui::TextureOptions::NEAREST), size)) } }
    if let Some(c) = cache { ui.painter().image(c.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
}
/// Controls that sit on the beam: smoked, slightly see-through, cream text.
pub fn beam_style(ui: &mut egui::Ui) {
    let v = ui.visuals_mut(); v.override_text_color = Some(theme::BONE);
    for (w, a) in [(&mut v.widgets.inactive, 76u8), (&mut v.widgets.hovered, 118), (&mut v.widgets.active, 150), (&mut v.widgets.open, 130)] { w.bg_fill = Color32::from_black_alpha(a); w.weak_bg_fill = Color32::from_black_alpha(a); w.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(16)); w.fg_stroke = Stroke::new(1.2, theme::BONE); }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme::BONE2); v.selection.bg_fill = theme::EMBER; v.selection.stroke = Stroke::new(1.0, theme::INK0); v.extreme_bg_color = Color32::from_black_alpha(110);
}
/// The Kiln wordmark: the arch-and-flame mark and KILN.
pub fn wordmark(p: &Painter, left_mid: Pos2) { theme::kiln_mark(p, left_mid + vec2(14.0, 0.0), 0.95, 0.0); p.text(left_mid + vec2(34.0, 0.0), egui::Align2::LEFT_CENTER, "KILN", egui::FontId::new(22.0, theme::logo_font()), theme::BONE); }
/// A module's tile as it appears in headers and lists: its glazed brick with the mark and, if there is room, the name.
pub fn tile(p: &Painter, r: Rect, m: &suite::Module, name: bool) {
    glazed_brick(p, r, glaze(m.id), 0.8); let s = r.height() / 36.0;
    if name { mark(p, m.id, pos2(r.left() + r.height() * 0.62, r.center().y), 0.55 * s, INK); stamp(p, pos2(r.left() + r.height() * 1.12, r.center().y), egui::Align2::LEFT_CENTER, &m.title.to_uppercase(), egui::FontId::new(15.0 * s, theme::logo_font())); }
    else { mark(p, m.id, r.center(), 0.58 * s, INK); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn module_slots_line_up_with_the_brickwork() {
        for courses in [vec![1usize], vec![2], vec![5, 3, 2, 3, 4], vec![4, 4, 4, 4, 1], vec![3, 1]] { let b = Bond::new(0.0, 1600.0, 60.0, 820.0, 5, &courses, 1.0); let n = b.count();
            for i in 0..n { let r = b.rect(i); let (row, col, _, _, solid) = b.at(r.center().x, r.center().y); assert!(solid, "{courses:?} slot {i}"); assert_eq!(b.slot(row, col), Some(i), "{courses:?} slot {i}"); }
            // every brick of a course lies in that course, the block is centred and sits between the header and the hearth
            let mut i = 0; for (row, c) in courses.iter().enumerate() { for _ in 0..*c { assert!((b.rect(i).top() - b.rect(courses[..row].iter().sum()).top()).abs() < 0.5); i += 1; } }
            let (l, r) = ((0..n).map(|i| b.rect(i).left()).fold(f32::MAX, f32::min), (0..n).map(|i| b.rect(i).right()).fold(f32::MIN, f32::max)); assert!((l - (1600.0 - r)).abs() <= 2.0, "{courses:?}: {l} {r}");
            assert!((0..n).all(|i| b.rect(i).top() >= 60.0 && b.rect(i).bottom() <= 820.0)); }
        assert!(Bond::new(0.0, 1600.0, 60.0, 820.0, 4, &[4], 1.0).light(819.0) > 0.95);
        let off = Bond::new(400.0, 1600.0, 60.0, 820.0, 4, &[3], 1.0); let (l, r) = ((0..3).map(|i| off.rect(i).left()).fold(f32::MAX, f32::min), (0..3).map(|i| off.rect(i).right()).fold(f32::MIN, f32::max)); assert!(((l - 400.0) - (1600.0 - r)).abs() <= 2.0);
        let img = bake_wall(320, 240, &Bond::new(0.0, 320.0, 0.0, 200.0, 2, &[2], 0.5), &[Some(glaze("rig")), None], 0.5); assert_eq!(img.size, [320, 240]); assert_eq!(bake_beam(100, 20, 1.0).size, [100, 20]);
        assert_eq!(face(1.0, 10.0, 5.0, 5.0, 3.0), 0); assert_eq!(face(10.0, 1.0, 5.0, 5.0, 3.0), 1); assert_eq!(face(10.0, 10.0, 5.0, 5.0, 3.0), 4);
    }
}
