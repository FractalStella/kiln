//! The icons of the tools for the selected node (Forge's row above the scene): colliders, wrappers, points, bakes.
//! Each says what it does by its own drawing; a test checks that no two are the same.
use super::*;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use std::f32::consts::{PI, TAU};

type Points<'a> = &'a [(f32, f32)];

struct Pen<'a> {
    p: &'a Painter,
    c: Pos2,
    col: Color32,
    st: Stroke,
    thin: Stroke,
    soft: Color32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.c.x + x, self.c.y + y)
    }
    fn line(&self, points: Points, s: Stroke) {
        self.p.add(Shape::line(points.iter().map(|q| self.at(q.0, q.1)).collect(), s));
    }
    fn ring(&self, points: Points, s: Stroke) {
        self.p.add(Shape::closed_line(points.iter().map(|q| self.at(q.0, q.1)).collect(), s));
    }
    fn dashes(&self, points: Points) {
        let all: Vec<Pos2> = points.iter().chain(points.first()).map(|q| self.at(q.0, q.1)).collect();
        self.p.extend(Shape::dashed_line(&all, self.thin, 2.2, 1.8));
    }
    fn frame(&self, x: f32, y: f32, w: f32, h: f32, s: Stroke) {
        self.p.rect_stroke(Rect::from_min_size(self.at(x, y), vec2(w, h)), 1.0, s, StrokeKind::Inside);
    }
    fn block(&self, x: f32, y: f32, w: f32, h: f32, fill: Color32) {
        self.p.rect_filled(Rect::from_min_size(self.at(x, y), vec2(w, h)), 0.5, fill);
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.at(x, y), r, self.col);
    }
    fn circle(&self, x: f32, y: f32, r: f32, s: Stroke) {
        self.p.circle_stroke(self.at(x, y), r, s);
    }
    fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, s: Stroke) {
        self.p.add(Shape::ellipse_stroke(self.at(x, y), vec2(rx, ry), s));
    }
    /// From `from` to `to`, in radians clockwise from the right.
    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, s: Stroke) {
        let on = |i: usize| from + (to - from) * i as f32 / 16.0;
        self.p.add(Shape::line((0..=16).map(|i| self.at(x + r * on(i).cos(), y + r * on(i).sin())).collect(), s));
    }
    fn plus(&self, x: f32, y: f32) {
        self.line(&[(x - 2.8, y), (x + 2.8, y)], self.st);
        self.line(&[(x, y - 2.8), (x, y + 2.8)], self.st);
    }
    /// The U-shaped thing the mesh colliders go around.
    fn hollow(&self) {
        self.block(-5.0, -5.0, 3.2, 10.0, self.soft);
        self.block(1.8, -5.0, 3.2, 10.0, self.soft);
        self.block(-1.8, 1.8, 3.6, 3.2, self.soft);
    }
    /// The box a wrapper puts around what is inside.
    fn holder(&self) {
        self.frame(-7.5, -7.0, 15.0, 14.0, self.thin);
    }
    /// A curve with its points, for the point tools.
    fn track(&self) {
        self.line(&[(-7.0, 5.0), (-3.5, -1.0), (0.5, 1.0)], self.thin);
        self.block(-8.3, 3.6, 2.8, 2.8, self.col);
    }
}

/// Draws the icon `id` for a box of `size::ICON` around `c`, or says that it is not one of these.
pub(super) fn draw(p: &Painter, id: &str, c: Pos2, col: Color32) -> bool {
    let pen = Pen { p, c, col, st: Stroke::new(1.5, col), thin: Stroke::new(1.1, col), soft: a(col, 80) };
    let (st, thin) = (pen.st, pen.thin);
    match id {
        // Colliders made from a mesh: the same thing, with the collider around it.
        "col_exact" => {
            pen.hollow();
            pen.ring(&[(-6.5, -6.5), (-0.6, -6.5), (-0.6, 0.6), (0.6, 0.6), (0.6, -6.5), (6.5, -6.5), (6.5, 6.5), (-6.5, 6.5)], thin);
        }
        "col_convex" => {
            pen.hollow();
            pen.ring(&[(-5.0, -7.2), (5.0, -7.2), (7.2, -5.0), (7.2, 5.0), (5.0, 7.2), (-5.0, 7.2), (-7.2, 5.0), (-7.2, -5.0)], thin);
        }
        "col_simple" => {
            pen.hollow();
            pen.ring(&[(-8.0, -7.0), (8.0, -7.0), (6.0, 7.0), (-6.0, 7.0)], thin);
        }
        "col_several" => {
            pen.frame(-7.0, -7.0, 5.0, 8.5, thin);
            pen.frame(2.0, -7.0, 5.0, 8.5, thin);
            pen.frame(-7.0, 3.0, 14.0, 4.5, thin);
        }
        "col_box" => {
            pen.ring(&[(0.0, -7.5), (6.5, -4.0), (6.5, 4.0), (0.0, 7.5), (-6.5, 4.0), (-6.5, -4.0)], thin);
            pen.line(&[(-6.5, -4.0), (0.0, -0.5), (6.5, -4.0)], thin);
            pen.line(&[(0.0, -0.5), (0.0, 7.5)], thin);
        }
        "col_sphere" => {
            pen.circle(0.0, 0.0, 7.0, thin);
            pen.oval(0.0, 0.0, 7.0, 2.4, thin);
        }
        "col_capsule" => {
            pen.arc(0.0, -3.5, 4.0, PI, TAU, thin);
            pen.arc(0.0, 3.5, 4.0, 0.0, PI, thin);
            pen.line(&[(-4.0, -3.5), (-4.0, 3.5)], thin);
            pen.line(&[(4.0, -3.5), (4.0, 3.5)], thin);
            pen.oval(0.0, -3.5, 4.0, 1.4, thin);
            pen.oval(0.0, 3.5, 4.0, 1.4, thin);
        }
        "col_cylinder" => {
            pen.oval(0.0, -5.0, 5.5, 2.2, thin);
            pen.line(&[(-5.5, -5.0), (-5.5, 5.0), (-3.0, 6.8), (0.0, 7.2), (3.0, 6.8), (5.5, 5.0), (5.5, -5.0)], thin);
        }
        "col_rect" => {
            pen.block(-6.5, -5.0, 13.0, 10.0, pen.soft);
            pen.frame(-6.5, -5.0, 13.0, 10.0, st);
        }
        "col_circle" => {
            p.circle_filled(c, 6.5, pen.soft);
            pen.circle(0.0, 0.0, 6.5, st);
        }
        "col_pill" => {
            let pill = Rect::from_center_size(c, vec2(8.0, 15.0));
            p.rect_filled(pill, 4.0, pen.soft);
            p.rect_stroke(pill, 4.0, st, StrokeKind::Inside);
        }
        "col_poly" => {
            let corners = [(-6.5, -2.0), (1.0, -7.0), (6.8, -1.0), (3.5, 6.5), (-4.5, 6.0)];
            p.add(Shape::convex_polygon(corners.iter().map(|q| pen.at(q.0, q.1)).collect(), pen.soft, st));
        }
        "shape_kind" => {
            pen.frame(-7.5, -7.0, 8.0, 8.0, st);
            pen.circle(3.2, 3.0, 4.2, st);
        }
        "fit_shape" => {
            pen.block(-3.2, -3.2, 6.4, 6.4, pen.soft);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pen.line(&[(x * 7.5, y * 7.5), (x * 4.4, y * 4.4)], thin);
                pen.line(&[(x * 7.0, y * 4.4), (x * 4.4, y * 4.4), (x * 4.4, y * 7.0)], thin);
            }
        }
        "hit_layers" => {
            for y in [-4.0, 0.0, 4.0] {
                pen.ring(&[(0.0, y - 3.2), (7.0, y), (0.0, y + 3.2), (-7.0, y)], thin);
            }
        }
        // Meshes and walking.
        "walk_area" => {
            pen.ring(&[(-7.5, 3.0), (-2.0, -5.0), (7.0, -3.0), (5.0, 6.0), (-3.0, 7.0)], st);
            pen.line(&[(-2.0, -5.0), (-3.0, 7.0), (7.0, -3.0)], thin);
        }
        "unwrap" => {
            pen.frame(-2.2, -7.5, 4.6, 4.6, thin);
            pen.frame(-2.2, 2.7, 4.6, 4.6, thin);
            pen.frame(-7.3, -2.4, 4.6, 4.6, thin);
            pen.frame(2.9, -2.4, 4.6, 4.6, thin);
            pen.block(-2.2, -2.4, 4.6, 4.6, col);
        }
        "bake" => {
            pen.line(&[(-7.0, 6.5), (7.0, 6.5)], st);
            pen.block(-4.5, 1.0, 9.0, 4.0, pen.soft);
            for x in [-3.6, 0.0, 3.6] {
                pen.line(&[(x, -7.0), (x + 1.2, -5.2), (x, -3.4), (x + 1.2, -1.4)], thin);
            }
        }
        // Screen nodes.
        "size_in" => {
            pen.holder();
            pen.line(&[(-5.0, 0.0), (5.0, 0.0)], st);
            pen.line(&[(-3.0, -2.2), (-5.2, 0.0), (-3.0, 2.2)], st);
            pen.line(&[(3.0, -2.2), (5.2, 0.0), (3.0, 2.2)], st);
        }
        "wrap_in" => {
            pen.dashes(&[(-7.5, -7.0), (7.5, -7.0), (7.5, 7.0), (-7.5, 7.0)]);
            pen.block(-3.6, -3.2, 7.2, 6.4, col);
        }
        "wrap_margin" => {
            pen.holder();
            pen.frame(-3.8, -3.4, 7.6, 6.8, st);
        }
        "wrap_center" => {
            pen.holder();
            pen.line(&[(0.0, -5.5), (0.0, 5.5)], thin);
            pen.line(&[(-6.0, 0.0), (6.0, 0.0)], thin);
            pen.block(-2.2, -2.0, 4.4, 4.0, col);
        }
        "wrap_ratio" => {
            pen.holder();
            pen.block(-7.0, -3.4, 14.0, 6.8, pen.soft);
            pen.line(&[(-4.5, 1.8), (4.5, -1.8)], thin);
        }
        "wrap_scroll" => {
            pen.holder();
            pen.line(&[(4.4, -5.0), (4.4, 5.0)], thin);
            pen.block(3.2, -4.6, 2.4, 4.4, col);
            pen.block(-5.4, -4.6, 6.6, 9.2, pen.soft);
        }
        "wrap_column" => {
            pen.holder();
            pen.block(-5.0, -4.6, 10.0, 3.8, col);
            pen.block(-5.0, 0.8, 10.0, 3.8, col);
        }
        "wrap_row" => {
            pen.holder();
            pen.block(-5.0, -4.6, 4.2, 9.2, col);
            pen.block(0.8, -4.6, 4.2, 9.2, col);
        }
        "wrap_grid" => {
            pen.holder();
            for (x, y) in [(-5.0, -4.6), (0.8, -4.6), (-5.0, 0.8), (0.8, 0.8)] {
                pen.block(x, y, 4.2, 3.8, col);
            }
        }
        "wrap_panel" => {
            pen.block(-7.5, -7.0, 15.0, 14.0, pen.soft);
            pen.holder();
        }
        "ratio" => {
            pen.frame(-7.5, -4.5, 15.0, 9.0, st);
            pen.line(&[(-5.0, 0.5), (-5.0, 2.4), (-3.0, 2.4)], thin);
            pen.line(&[(5.0, -0.5), (5.0, -2.4), (3.0, -2.4)], thin);
        }
        "fit_ratio" => {
            pen.frame(-7.5, -4.5, 15.0, 9.0, thin);
            pen.frame(-3.4, -7.5, 6.8, 15.0, thin);
            pen.block(-3.4, -4.5, 6.8, 9.0, pen.soft);
        }
        // Pictures.
        "shadow_shape" => {
            pen.circle(-2.5, -2.5, 4.5, st);
            pen.oval(2.0, 5.2, 5.6, 1.9, thin);
            pen.block(-2.0, 4.6, 8.0, 1.4, col);
        }
        "turn_into" => {
            pen.frame(-8.0, -7.0, 6.5, 6.5, st);
            pen.ring(&[(4.5, 0.5), (8.0, 7.0), (1.0, 7.0)], st);
            pen.arc(-0.5, 0.0, 5.0, -PI * 0.42, 0.0, thin);
            pen.arc(-0.5, 0.0, 5.0, PI * 0.58, PI, thin);
        }
        "frames" => {
            for x in [-8.0, -2.5, 3.0] {
                pen.frame(x, -3.5, 5.0, 7.0, thin);
            }
            pen.block(-2.5, -3.5, 5.0, 7.0, pen.soft);
            pen.line(&[(-8.0, -6.0), (8.0, -6.0)], thin);
            pen.line(&[(-8.0, 6.0), (8.0, 6.0)], thin);
        }
        // Points and bones.
        "point_move" => {
            pen.track();
            pen.block(-0.9, -0.4, 2.8, 2.8, col);
            pen.ring(&[(2.6, 0.6), (8.0, 3.4), (5.4, 4.4), (4.4, 7.2)], thin);
        }
        "point_add" => {
            pen.track();
            pen.block(-0.9, -0.4, 2.8, 2.8, col);
            pen.plus(4.8, -4.4);
        }
        "point_remove" => {
            pen.track();
            pen.block(-0.9, -0.4, 2.8, 2.8, col);
            pen.line(&[(2.0, -4.4), (7.6, -4.4)], st);
        }
        "path_close" => {
            pen.ring(&[(-6.0, 5.0), (-5.0, -4.5), (5.5, -5.5), (6.0, 4.0)], st);
            for (x, y) in [(-6.0, 5.0), (6.0, 4.0)] {
                pen.dot(x, y, 2.2);
            }
        }
        "bone_add" => {
            pen.circle(-5.5, 5.5, 2.0, st);
            pen.circle(2.5, -2.5, 2.0, st);
            pen.line(&[(-4.0, 4.0), (1.0, -1.0)], st);
            pen.plus(5.0, 4.6);
        }
        // Grid maps, particles, cameras, light and sound.
        "floor_level" => {
            pen.ring(&[(0.0, 0.5), (7.5, 4.0), (0.0, 7.5), (-7.5, 4.0)], st);
            pen.line(&[(0.0, 2.5), (0.0, -7.0)], thin);
            pen.line(&[(-2.6, -4.6), (0.0, -7.2), (2.6, -4.6)], thin);
        }
        "fit_area" => {
            pen.dashes(&[(-7.5, -7.0), (7.5, -7.0), (7.5, 7.0), (-7.5, 7.0)]);
            for (x, y, r) in [(-3.0, 3.2, 1.7), (2.6, 1.4, 1.5), (-1.2, -1.6, 1.3), (3.2, -3.8, 1.1)] {
                pen.dot(x, y, r);
            }
        }
        "emit" => {
            pen.ring(&[(-7.0, 7.0), (0.0, 1.0), (7.0, 7.0)], st);
            for (x, y, r) in [(-4.5, -1.5, 1.3), (0.0, -3.5, 1.5), (4.5, -1.5, 1.3), (-2.4, -6.5, 1.0), (2.8, -6.5, 1.0)] {
                pen.dot(x, y, r);
            }
        }
        "corner_view" => {
            pen.frame(-7.5, -6.5, 15.0, 13.0, thin);
            pen.block(0.6, 0.4, 5.6, 4.8, col);
        }
        "match_view" => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pen.line(&[(x * 7.5, y * 3.6), (x * 7.5, y * 6.5), (x * 4.4, y * 6.5)], st);
            }
            pen.line(&[(-4.0, 0.0), (2.6, 0.0)], st);
            pen.line(&[(0.6, -2.6), (3.4, 0.0), (0.6, 2.6)], st);
        }
        "limits" => {
            pen.frame(-4.2, -3.8, 8.4, 7.6, thin);
            for (x, y) in [(-7.5, 0.0), (7.5, 0.0)] {
                pen.line(&[(x, y - 6.5), (x, y + 6.5)], st);
            }
            pen.line(&[(-5.0, -6.8), (5.0, -6.8)], st);
            pen.line(&[(-5.0, 6.8), (5.0, 6.8)], st);
        }
        "reach" => {
            pen.dot(0.0, 0.0, 1.8);
            pen.line(&[(2.8, 0.0), (6.4, 0.0)], st);
            for part in 0..6 {
                let from = part as f32 * TAU / 6.0 + 0.15;
                pen.arc(0.0, 0.0, 7.2, from, from + 0.7, thin);
            }
        }
        // Block shapes: what two of them make together.
        "csg_add" => {
            pen.block(-7.0, -7.0, 9.0, 9.0, col);
            pen.block(-2.0, -2.0, 9.0, 9.0, col);
        }
        "csg_cut" => {
            pen.block(-7.0, -7.0, 9.0, 5.0, col);
            pen.block(-7.0, -2.0, 5.0, 4.0, col);
            pen.dashes(&[(-1.4, -1.4), (7.0, -1.4), (7.0, 7.0), (-1.4, 7.0)]);
        }
        "csg_overlap" => {
            pen.frame(-7.0, -7.0, 9.0, 9.0, thin);
            pen.frame(-2.0, -2.0, 9.0, 9.0, thin);
            pen.block(-2.0, -2.0, 4.0, 4.0, col);
        }
        "tile_turn" => {
            pen.frame(-7.0, -1.0, 8.0, 8.0, thin);
            pen.line(&[(-2.0, -5.5), (2.5, -5.5), (5.5, -2.5), (5.5, 2.0)], thin);
            pen.line(&[(3.0, -0.2), (5.5, 2.4), (8.0, -0.2)], thin);
        }
        "subnodes" => {
            pen.block(-7.0, -7.0, 4.6, 4.6, col);
            pen.line(&[(-4.7, -2.4), (-4.7, 5.0), (0.5, 5.0)], thin);
            pen.line(&[(-4.7, -0.4), (0.5, -0.4)], thin);
            pen.frame(1.0, -2.6, 6.0, 4.4, thin);
            pen.frame(1.0, 2.8, 6.0, 4.4, thin);
        }
        _ => return false,
    }
    true
}
