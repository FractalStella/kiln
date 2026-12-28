//! A colour wheel (QA-0006): a hue ring around a saturation and brightness square or triangle, as in the usual paint
//! programs. Works in HSV so the hue stays put while a grey is picked. The maths is separate from the drawing so it
//! can be tested.

use crate::theme;
use egui::{Color32, Mesh, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// The shape inside the hue ring.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Square,
    Triangle,
}

/// Hue, saturation and value, each 0 to 1.
pub type Hsv = [f32; 3];

pub fn hsv_from_rgb(c: [u8; 3]) -> Hsv {
    let (h, s, v) = egui::ecolor::hsv_from_rgb([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]);
    [h, s, v]
}
pub fn rgb_from_hsv(hsv: Hsv) -> [u8; 3] {
    let c = egui::ecolor::rgb_from_hsv((hsv[0], hsv[1], hsv[2]));
    [0, 1, 2].map(|i| (c[i].clamp(0.0, 1.0) * 255.0).round() as u8)
}
/// Makes `hsv` stand for `rgb` when it no longer does (the colour changed elsewhere), keeping the hue of a grey.
pub fn follow(hsv: &mut Hsv, rgb: [u8; 3]) {
    if rgb_from_hsv(*hsv) != rgb {
        let now = hsv_from_rgb(rgb);
        *hsv = if now[1] == 0.0 || now[2] == 0.0 { [hsv[0], now[1], now[2]] } else { now };
    }
}
fn colour(hsv: Hsv) -> Color32 {
    let c = rgb_from_hsv(hsv);
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Where the parts sit inside a square of side `size` centred on `centre`.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub centre: Pos2,
    /// The ring's outer and inner radius.
    pub outer: f32,
    pub inner: f32,
    /// The radius the square's corners or the triangle's points touch.
    pub shape_radius: f32,
}
// The ring's width and the gap inside it, as parts of the radius.
const RING: f32 = 0.16;
const GAP: f32 = 0.05;
impl Layout {
    pub fn new(centre: Pos2, size: f32) -> Self {
        let outer = size / 2.0;
        let inner = outer * (1.0 - RING);
        Self { centre, outer, inner, shape_radius: inner - outer * GAP }
    }
    /// The hue a point on the ring means: 0 to the right, going round anticlockwise on screen.
    pub fn hue_at(&self, p: Pos2) -> f32 {
        let d = p - self.centre;
        (-d.y).atan2(d.x).rem_euclid(TAU) / TAU
    }
    /// The part a press at `p` takes hold of.
    fn part_at(&self, p: Pos2) -> Part {
        if (p - self.centre).length() >= self.inner { Part::Ring } else { Part::Inside }
    }
    fn ring_point(&self, hue: f32, radius: f32) -> Pos2 {
        let a = hue * TAU;
        self.centre + vec2(a.cos(), -a.sin()) * radius
    }
    fn square(&self) -> Rect {
        Rect::from_center_size(self.centre, Vec2::splat(self.shape_radius * std::f32::consts::SQRT_2))
    }
    /// The triangle's corners: the pure hue to the right, white up-left, black down-left.
    fn triangle(&self) -> [Pos2; 3] {
        [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|t| self.ring_point(t, self.shape_radius))
    }
    /// The saturation and value a point inside the shape means, clamped to the shape.
    pub fn sv_at(&self, shape: Shape, p: Pos2) -> (f32, f32) {
        match shape {
            Shape::Square => {
                let r = self.square();
                (((p.x - r.left()) / r.width()).clamp(0.0, 1.0), (1.0 - (p.y - r.top()) / r.height()).clamp(0.0, 1.0))
            }
            Shape::Triangle => {
                let [hue, white, black] = self.triangle();
                let [a, b, _] = barycentric(p, hue, white, black);
                // Pure hue weighs saturation and value; white weighs value only.
                let v = (a + b).clamp(0.0, 1.0);
                let s = if v > 0.0 { (a / v).clamp(0.0, 1.0) } else { 0.0 };
                (s, v)
            }
        }
    }
    /// Where a saturation and value sit inside the shape.
    pub fn sv_point(&self, shape: Shape, s: f32, v: f32) -> Pos2 {
        match shape {
            Shape::Square => {
                let r = self.square();
                pos2(r.left() + s * r.width(), r.top() + (1.0 - v) * r.height())
            }
            Shape::Triangle => {
                let [hue, white, black] = self.triangle();
                let (a, b, c) = (s * v, v * (1.0 - s), 1.0 - v);
                pos2(a * hue.x + b * white.x + c * black.x, a * hue.y + b * white.y + c * black.y)
            }
        }
    }
}

/// The weights of `p` against the corners, with points outside pulled onto the triangle.
fn barycentric(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> [f32; 3] {
    let (v0, v1, v2) = (b - a, c - a, p - a);
    let d = v0.x * v1.y - v1.x * v0.y;
    if d.abs() < f32::EPSILON {
        return [1.0, 0.0, 0.0];
    }
    let wb = (v2.x * v1.y - v1.x * v2.y) / d;
    let wc = (v0.x * v2.y - v2.x * v0.y) / d;
    let w = [1.0 - wb - wc, wb, wc].map(|x: f32| x.max(0.0));
    let sum: f32 = w.iter().sum();
    w.map(|x| x / sum)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Ring,
    Inside,
}

/// Draws the wheel in a square of side `size` and lets the user drag on it. Returns true when `hsv` changed.
pub fn wheel(ui: &mut egui::Ui, hsv: &mut Hsv, shape: Shape, size: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let lay = Layout::new(rect.center(), size);
    let id = resp.id.with("part");
    let mut changed = false;
    if let Some(p) = resp.interact_pointer_pos() {
        // The part under the press keeps the drag, so a drag across the gap does not jump between hue and shade. Each
        // press chooses anew: kept from the last one, a click on the square turned the hue after a click on the ring.
        let (pressed, origin) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.press_origin()));
        let kept = ui.data(|d| d.get_temp::<Part>(id)).filter(|_| !pressed);
        let part = kept.unwrap_or_else(|| lay.part_at(origin.unwrap_or(p)));
        ui.data_mut(|d| d.insert_temp(id, part));
        let before = *hsv;
        match part {
            Part::Ring => hsv[0] = lay.hue_at(p),
            Part::Inside => (hsv[1], hsv[2]) = lay.sv_at(shape, p),
        }
        changed = *hsv != before;
    } else {
        ui.data_mut(|d| d.remove::<Part>(id));
    }
    let painter = ui.painter_at(rect);
    draw(&painter, &lay, shape, *hsv);
    changed
}

const RING_STEPS: usize = 72;
const SHAPE_STEPS: usize = 24;

/// The hue ring as one mesh, each corner coloured by `fill` from its hue.
fn ring_mesh(lay: &Layout, fill: impl Fn(f32) -> Color32) -> Mesh {
    let mut mesh = Mesh::default();
    for k in 0..RING_STEPS {
        let (h0, h1) = (k as f32 / RING_STEPS as f32, (k + 1) as f32 / RING_STEPS as f32);
        let base = mesh.vertices.len() as u32;
        for (h, r) in [(h0, lay.inner), (h0, lay.outer), (h1, lay.inner), (h1, lay.outer)] {
            mesh.colored_vertex(lay.ring_point(h, r), fill(h));
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
    }
    mesh
}

/// While the background picture shows, an opaque backing under the ring and the inner shape only (not the square
/// around the wheel), so the picture never shows through the seams between their pieces (docs/design.md, Background
/// picture and pattern) and the dock around them stays as see-through as the rest of the chrome.
fn backing(p: &egui::Painter, lay: &Layout, shape: Shape) {
    let Some(fill) = crate::wallpaper::solid_fill(crate::wallpaper::Solid::Colour) else { return };
    p.add(ring_mesh(lay, |_| fill));
    match shape {
        Shape::Square => {
            p.rect_filled(lay.square(), 0.0, fill);
        }
        Shape::Triangle => {
            p.add(egui::Shape::convex_polygon(lay.triangle().to_vec(), fill, Stroke::NONE));
        }
    }
}

fn draw(p: &egui::Painter, lay: &Layout, shape: Shape, hsv: Hsv) {
    backing(p, lay, shape);
    let mut mesh = ring_mesh(lay, |h| colour([h, 1.0, 1.0]));
    // A grid of small pieces, each corner coloured from its own saturation and value, so the shading is HSV.
    let n = SHAPE_STEPS;
    let at = |i: usize, j: usize| -> (f32, f32) {
        match shape {
            Shape::Square => (i as f32 / n as f32, 1.0 - j as f32 / n as f32),
            // Rows from black (j = n) up to the hue-to-white edge (j = 0); the triangle's rows hold fewer points.
            Shape::Triangle => {
                let v = 1.0 - j as f32 / n as f32;
                let row = n - j;
                let s = if row == 0 { 0.0 } else { i as f32 / row as f32 };
                (s, v)
            }
        }
    };
    let index = |i: usize, j: usize| -> u32 {
        match shape {
            Shape::Square => (j * (n + 1) + i) as u32,
            Shape::Triangle => ((0..j).map(|r| n - r + 1).sum::<usize>() + i) as u32,
        }
    };
    let base = mesh.vertices.len() as u32;
    for j in 0..=n {
        let cols = if shape == Shape::Square { n } else { n - j };
        for i in 0..=cols {
            let (s, v) = at(i, j);
            mesh.colored_vertex(lay.sv_point(shape, s, v), colour([hsv[0], s, v]));
        }
    }
    for j in 0..n {
        let cols = if shape == Shape::Square { n } else { n - j - 1 };
        for i in 0..=cols {
            let (a, b) = (base + index(i, j), base + index(i, j + 1));
            match shape {
                Shape::Square if i < n => {
                    mesh.add_triangle(a, a + 1, b);
                    mesh.add_triangle(a + 1, b + 1, b);
                }
                Shape::Triangle => {
                    mesh.add_triangle(a, a + 1, b);
                    if i + 1 <= cols {
                        mesh.add_triangle(a + 1, b + 1, b);
                    }
                }
                _ => {}
            }
        }
    }
    p.add(mesh);
    // An outline, so the dark corner does not melt into a dark panel and the shape reads as see-through (QA-0128).
    let edge = Stroke::new(theme::BORDER_WIDTH, theme::SEPARATOR);
    match shape {
        Shape::Square => {
            p.rect_stroke(lay.square(), 0.0, edge, egui::StrokeKind::Outside);
        }
        Shape::Triangle => {
            // Pushed out by half the stroke, like the square's outside stroke, so it never covers the colours.
            let mid = lay.centre;
            let out = lay.triangle().map(|c| c + (c - mid).normalized() * edge.width);
            p.add(egui::Shape::closed_line(out.to_vec(), edge));
        }
    }
    // Markers: a ring on the hue, a ring on the shade; dark and light strokes so they show on any colour.
    let marks = [lay.ring_point(hsv[0], (lay.inner + lay.outer) / 2.0), lay.sv_point(shape, hsv[1], hsv[2])];
    let radius = (lay.outer - lay.inner) * 0.4;
    for m in marks {
        p.circle_stroke(m, radius + 1.0, Stroke::new(1.5, theme::BACKGROUND));
        p.circle_stroke(m, radius, Stroke::new(1.5, theme::TEXT));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/colour/wheel.rs"]
mod tests;
