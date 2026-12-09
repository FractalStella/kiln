use crate::{suite, theme};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, pos2, vec2};

const FIRE: [f32; 3] = [255.0, 128.0, 48.0];
// not a role: picture (the Hearth's brick wall)
pub const BRICK: Color32 = Color32::from_rgb(146, 60, 45);
// not a role: picture (the soot-dark marks on the bricks)
pub const INK: Color32 = Color32::from_rgb(28, 18, 16);

pub fn glaze(id: &str) -> Color32 {
    let c = match id {
        "rig" => [220, 140, 122],
        "model" => [70, 112, 186],
        "level" => [104, 150, 132],
        "paint" => [228, 158, 66],
        "texture" => [196, 158, 82],
        "story" => [160, 98, 162],
        "translate" => [160, 98, 162],
        "fonts" => [222, 206, 166],
        "audio" => [70, 168, 156],
        "cut" => [222, 106, 70],
        "pixel" => [142, 184, 138],
        "board" => [96, 150, 188],
        "notes" => [216, 180, 94],
        "mind" => [172, 140, 204],
        "scribe" => [128, 158, 196],
        "present" => [230, 162, 108],
        "customize" => [236, 152, 112],
        "database" => [98, 162, 128],
        "assets" => [156, 166, 176],
        "particles" => [214, 96, 150],
        "brushes" => [196, 120, 200],
        "tiles" => [72, 150, 170],
        "ref" => [176, 160, 140],
        "rooms" => [150, 118, 180],
        "pose" => [222, 170, 110],
        "foley" => [200, 122, 80],
        "sfx" => [86, 190, 190],
        "team" => [120, 170, 210],
        "photo" => [222, 150, 90],
        "vector" => [150, 190, 90],
        "jams" => [236, 120, 96],
        "playtest" => [200, 90, 90],
        "ui" => [120, 180, 220],
        "scenes" => [210, 130, 170],
        "code" => [120, 200, 160],
        _ => [180, 170, 160],
    };
    Color32::from_rgb(c[0], c[1], c[2])
}

fn theme_ember() -> Color32 {
    crate::theme::ACCENT
}
pub fn mark(p: &Painter, id: &str, c: Pos2, s: f32, col: Color32) {
    let st = Stroke::new((2.0 * s).max(1.2), col);
    let at = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let l = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], st);
    };
    let boxed = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h) * s), 3.0 * s, st, egui::StrokeKind::Middle);
    };
    let fill = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_filled(Rect::from_min_size(at(x, y), vec2(w, h) * s), 1.5 * s, col);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * s, col);
    };
    let ring = |x: f32, y: f32, r: f32| {
        p.circle_stroke(at(x, y), r * s, st);
    };
    match id {
        "rig" => {
            ring(0.0, -12.0, 4.5);
            l((0.0, -7.0), (0.0, 4.0));
            l((0.0, -3.0), (-10.0, 2.0));
            l((0.0, -3.0), (10.0, -6.0));
            l((0.0, 4.0), (-7.0, 15.0));
            l((0.0, 4.0), (8.0, 14.0));
            for q in [(-10.0, 2.0), (10.0, -6.0), (-7.0, 15.0), (8.0, 14.0)] {
                dot(q.0, q.1, 2.6);
            }
        }
        "particles" => {
            dot(0.0, 0.0, 4.0);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s) = (a.cos(), a.sin());
                if k % 2 == 0 {
                    l((c * 7.0, s * 7.0), (c * 14.0, s * 14.0));
                } else {
                    dot(c * 12.0, s * 12.0, 2.0);
                }
            }
        }
        "brushes" => {
            l((8.0, -16.0), (0.0, -2.0));
            boxed(-3.5, -3.0, 6.0, 6.0);
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    at(-1.0 - t * 14.0, 4.0 + t * 8.0 + (t * 3.0).sin() * 2.0)
                })
                .collect();
            for (k, w) in pts.windows(2).enumerate() {
                p.line_segment([w[0], w[1]], Stroke::new((3.2 - k as f32 * 0.28).max(0.6) * s, col));
            }
        }
        "tiles" => {
            for y in 0..3 {
                for x in 0..3 {
                    let (px, py) = (-15.0 + x as f32 * 10.5, -15.0 + y as f32 * 10.5);
                    if (x + y * 2) % 3 == 0 {
                        fill(px, py, 9.0, 9.0);
                    } else {
                        boxed(px, py, 9.0, 9.0);
                    }
                }
            }
        }
        "ref" => {
            boxed(-16.0, -14.0, 20.0, 16.0);
            boxed(-4.0, -4.0, 20.0, 17.0);
            l((-1.0, 10.0), (5.0, 3.0));
            l((5.0, 3.0), (9.0, 7.0));
            l((9.0, 7.0), (13.0, 2.0));
            dot(0.0, 0.0, 1.6);
        }
        "rooms" => {
            l((-16.0, -14.0), (-6.0, -8.0));
            l((-6.0, -8.0), (16.0, -8.0));
            l((-6.0, -8.0), (-6.0, 10.0));
            l((-6.0, 10.0), (16.0, 10.0));
            l((-6.0, 10.0), (-16.0, 16.0));
            boxed(2.0, -4.0, 9.0, 8.0);
            fill(-14.0, 6.0, 6.0, 5.0);
        }
        "pose" => {
            ring(0.0, -14.0, 4.0);
            l((0.0, -10.0), (1.0, 2.0));
            l((0.0, -7.0), (-9.0, -1.0));
            l((-9.0, -1.0), (-12.0, -9.0));
            l((0.0, -7.0), (8.0, -2.0));
            l((8.0, -2.0), (13.0, 3.0));
            l((1.0, 2.0), (-6.0, 9.0));
            l((-6.0, 9.0), (-8.0, 17.0));
            l((1.0, 2.0), (7.0, 9.0));
            l((7.0, 9.0), (12.0, 15.0));
            for q in [(-9.0, -1.0), (8.0, -2.0), (-6.0, 9.0), (7.0, 9.0), (1.0, 2.0)] {
                dot(q.0, q.1, 2.4);
            }
        }
        "sfx" => {
            for (x, h) in [(-12.0f32, 5.0f32), (-7.0, 13.0), (-2.0, 8.0), (3.0, 15.0), (8.0, 6.0), (13.0, 10.0)] {
                l((x, -h), (x, h));
            }
        }
        "photo" => {
            l((-17.0, -11.0), (17.0, -11.0));
            l((17.0, -11.0), (17.0, 13.0));
            l((17.0, 13.0), (-17.0, 13.0));
            l((-17.0, 13.0), (-17.0, -11.0));
            ring(-7.0, -3.0, 3.5);
            l((-17.0, 9.0), (-4.0, 1.0));
            l((-4.0, 1.0), (3.0, 7.0));
            l((3.0, 7.0), (9.0, 0.0));
            l((9.0, 0.0), (17.0, 9.0));
        }
        "vector" => {
            l((-15.0, 11.0), (-9.0, -5.0));
            l((-9.0, -5.0), (0.0, -11.0));
            l((0.0, -11.0), (9.0, -5.0));
            l((9.0, -5.0), (15.0, 11.0));
            l((-12.0, -11.0), (12.0, -11.0));
            ring(-14.0, -11.0, 2.5);
            ring(14.0, -11.0, 2.5);
            ring(-15.0, 13.0, 2.5);
            ring(15.0, 13.0, 2.5);
        }
        "team" => {
            ring(-7.0, -6.0, 5.0);
            ring(8.0, -6.0, 5.0);
            l((-15.0, 12.0), (-10.0, 4.0));
            l((-10.0, 4.0), (-3.0, 4.0));
            l((-3.0, 4.0), (1.0, 12.0));
            l((3.0, 4.0), (12.0, 4.0));
            l((12.0, 4.0), (16.0, 12.0));
        }
        "foley" => {
            p.add(egui::Shape::ellipse_filled(at(0.0, 5.0), vec2(6.5, 10.0) * s, col));
            for (k, (x, y)) in [(-7.0f32, -11.0f32), (-2.5, -14.0), (2.0, -14.5), (6.0, -12.5), (8.5, -8.5)].iter().enumerate() {
                dot(*x, *y, if k == 0 { 2.8 } else { 2.0 });
            }
        }
        "jams" => {
            ring(0.0, 3.0, 12.0);
            l((0.0, -9.0), (0.0, -13.0));
            l((-4.0, -14.0), (4.0, -14.0));
            l((9.0, -7.0), (11.0, -9.0));
            l((0.0, 3.0), (5.0, -4.0));
            l((0.0, 3.0), (0.0, 3.5));
        }
        "playtest" => {
            p.add(egui::Shape::ellipse_stroke(at(0.0, 3.0), vec2(7.0, 10.0) * s, st));
            ring(0.0, -10.0, 3.5);
            l((0.0, -6.0), (0.0, 13.0));
            for y in [-2.0f32, 3.0, 8.0] {
                l((-7.0, y), (-14.0, y - 3.0));
                l((7.0, y), (14.0, y - 3.0));
            }
            l((-2.0, -13.0), (-6.0, -17.0));
            l((2.0, -13.0), (6.0, -17.0));
        }
        "ui" => {
            boxed(-16.0, -15.0, 32.0, 30.0);
            l((-16.0, -9.0), (16.0, -9.0));
            fill(-9.0, -5.0, 18.0, 5.0);
            fill(-9.0, 2.0, 18.0, 5.0);
            boxed(-9.0, 9.0, 18.0, 4.0);
        }
        "scenes" => {
            l((-16.0, -14.0), (16.0, -14.0));
            l((-16.0, 14.0), (16.0, 14.0));
            p.add(egui::Shape::convex_polygon(
                vec![at(-16.0, -14.0), at(-9.0, -14.0), at(-13.0, 14.0), at(-16.0, 14.0)],
                col,
                Stroke::NONE,
            ));
            p.add(egui::Shape::convex_polygon(vec![at(9.0, -14.0), at(16.0, -14.0), at(16.0, 14.0), at(13.0, 14.0)], col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![at(-4.0, -6.0), at(6.0, 0.0), at(-4.0, 6.0)], col, Stroke::NONE));
        }
        "level" => {
            boxed(-16.0, -14.0, 32.0, 28.0);
            l((-2.0, -14.0), (-2.0, 2.0));
            l((-2.0, 8.0), (-2.0, 14.0));
            l((-16.0, 2.0), (-8.0, 2.0));
            fill(6.0, 4.0, 6.0, 6.0);
        }
        "model" => {
            let (t, m, b) = ((0.0, -15.0), (0.0, 1.0), (0.0, 16.0));
            l(t, (14.0, -7.0));
            l(t, (-14.0, -7.0));
            l((14.0, -7.0), m);
            l((-14.0, -7.0), m);
            l((14.0, -7.0), (14.0, 8.0));
            l((-14.0, -7.0), (-14.0, 8.0));
            l((14.0, 8.0), b);
            l((-14.0, 8.0), b);
            l(m, b);
        }
        "paint" => {
            l((14.0, -15.0), (-2.0, 3.0));
            p.add(egui::Shape::convex_polygon(
                vec![at(-2.0, 0.0), at(2.0, 5.0), at(-7.0, 14.0), at(-14.0, 14.0), at(-10.0, 6.0)],
                col,
                Stroke::NONE,
            ));
        }
        "pixel" => {
            for (x, y) in [(-15.0, 6.0), (-5.0, 6.0), (-5.0, -4.0), (5.0, -4.0), (5.0, -14.0), (5.0, 6.0)] {
                fill(x, y, 9.0, 9.0);
            }
        }
        "texture" => {
            boxed(-15.0, -15.0, 30.0, 30.0);
            fill(-15.0, -15.0, 15.0, 15.0);
            fill(0.0, 0.0, 15.0, 15.0);
        }
        "fonts" => {
            l((-15.0, 13.0), (-7.0, -13.0));
            l((-7.0, -13.0), (1.0, 13.0));
            l((-12.0, 4.0), (-2.0, 4.0));
            ring(10.0, 7.0, 5.5);
            l((15.5, 1.0), (15.5, 13.0));
        }
        "audio" => {
            for (i, h) in [8.0f32, 20.0, 30.0, 14.0, 24.0, 10.0].iter().enumerate() {
                fill(-16.0 + i as f32 * 5.6, -h * 0.5, 3.6, *h);
            }
        }
        "cut" => {
            boxed(-16.0, -11.0, 32.0, 22.0);
            for x in [-11.0f32, -3.0, 5.0] {
                fill(x, -8.0, 4.0, 3.0);
                fill(x, 5.0, 4.0, 3.0);
            }
            p.add(egui::Shape::convex_polygon(vec![at(-3.0, -3.0), at(4.0, 0.0), at(-3.0, 3.0)], col, Stroke::NONE));
        }
        "story" => {
            boxed(-16.0, -13.0, 32.0, 21.0);
            l((-8.0, 8.0), (-11.0, 15.0));
            l((-11.0, 15.0), (-1.0, 8.0));
            l((-9.0, -6.0), (9.0, -6.0));
            l((-9.0, 0.0), (3.0, 0.0));
        }
        "scribe" => {
            boxed(-12.0, -16.0, 24.0, 32.0);
            for (y, w) in [(-8.0f32, 14.0), (-2.0, 14.0), (4.0, 14.0), (10.0, 8.0)] {
                l((-7.0, y), (-7.0 + w, y));
            }
        }
        "present" => {
            boxed(-16.0, -14.0, 32.0, 21.0);
            l((0.0, 7.0), (0.0, 13.0));
            l((-8.0, 15.0), (8.0, 15.0));
            fill(-9.0, -3.0, 4.0, 6.0);
            fill(-2.0, -7.0, 4.0, 10.0);
            fill(5.0, -9.0, 4.0, 12.0);
        }
        "database" => {
            boxed(-16.0, -13.0, 32.0, 26.0);
            l((-16.0, -4.0), (16.0, -4.0));
            l((-16.0, 4.0), (16.0, 4.0));
            l((-5.0, -13.0), (-5.0, 13.0));
            l((6.0, -13.0), (6.0, 13.0));
        }
        "board" => {
            for (x, h) in [(-16.0f32, 28.0), (-4.5, 18.0), (7.0, 23.0)] {
                boxed(x, -14.0, 9.0, h);
            }
        }
        "notes" => {
            boxed(-16.0, -14.0, 17.0, 21.0);
            boxed(0.0, -6.0, 16.0, 20.0);
            l((-11.0, -8.0), (-4.0, -8.0));
            l((5.0, 1.0), (11.0, 1.0));
            l((5.0, 7.0), (11.0, 7.0));
        }
        "engine" => {
            fill(-15.0, -9.0, 24.0, 8.0);
            p.add(egui::Shape::convex_polygon(vec![at(9.0, -9.0), at(18.0, -8.0), at(9.0, -1.0)], col, Stroke::NONE));
            fill(-6.0, -1.0, 10.0, 9.0);
            fill(-12.0, 8.0, 22.0, 6.0);
            p.add(egui::Shape::convex_polygon(vec![at(-10.0, -12.0), at(-6.0, -17.0), at(-3.0, -12.0)], theme_ember(), Stroke::NONE));
        }
        "code" => {
            l((-6.0, -11.0), (-15.0, 0.0));
            l((-15.0, 0.0), (-6.0, 11.0));
            l((6.0, -11.0), (15.0, 0.0));
            l((15.0, 0.0), (6.0, 11.0));
            l((3.0, -14.0), (-3.0, 14.0));
        }
        "mind" => {
            dot(0.0, 0.0, 5.5);
            for q in [(-14.0, -11.0), (14.0, -9.0), (-11.0, 13.0), (13.0, 12.0)] {
                l((0.0, 0.0), q);
                ring(q.0, q.1, 3.4);
            }
        }
        _ => {
            boxed(-15.0, -9.0, 30.0, 23.0);
            l((-15.0, -9.0), (-10.0, -15.0));
            l((-10.0, -15.0), (0.0, -15.0));
            l((0.0, -15.0), (4.0, -9.0));
        }
    }
}

fn sh(c: [f32; 3], k: f32, fire: f32) -> [f32; 3] {
    [c[0] * k + FIRE[0] * fire, c[1] * k + FIRE[1] * fire, c[2] * k + FIRE[2] * fire]
}
fn rgb(c: [f32; 3]) -> Color32 {
    Color32::from_rgb(c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8)
}
fn f3(c: Color32) -> [f32; 3] {
    [c.r() as f32, c.g() as f32, c.b() as f32]
}
#[cfg(test)]
fn face(dt: f32, db: f32, dl: f32, dr: f32, b: f32) -> usize {
    let m = dt.min(db).min(dl).min(dr);
    if m >= b {
        4
    } else if m == db {
        1
    } else if m == dt {
        0
    } else if m == dl {
        2
    } else {
        3
    }
}
fn faces(l: f32) -> [(f32, f32); 5] {
    [(0.50, 0.0), (0.95, 0.30 * l), (0.82, 0.06 * l), (0.70, 0.02 * l), (0.66 + 0.30 * l, 0.07 * l)]
}

pub fn glazed_brick(p: &Painter, r: Rect, col: Color32, l: f32) {
    let b = (r.height() * 0.12).clamp(2.0, 7.0);
    let i = r.shrink(b);
    let c = f3(col);
    let f = faces(l);
    let quad = |pts: [Pos2; 4], k: usize| {
        p.add(egui::Shape::convex_polygon(pts.to_vec(), rgb(sh(c, f[k].0, f[k].1)), Stroke::NONE));
    };
    quad([r.left_top(), r.right_top(), i.right_top(), i.left_top()], 0);
    quad([i.left_bottom(), i.right_bottom(), r.right_bottom(), r.left_bottom()], 1);
    quad([r.left_top(), i.left_top(), i.left_bottom(), r.left_bottom()], 2);
    quad([i.right_top(), r.right_top(), r.right_bottom(), i.right_bottom()], 3);
    p.rect_filled(i, 0.0, rgb(sh(c, f[4].0, f[4].1)));
}
pub fn stamp(p: &Painter, at: Pos2, align: egui::Align2, text: &str, font: egui::FontId) {
    p.text(at - vec2(0.0, 1.0), align, text, font.clone(), theme::a(theme::TEXT, 46));
    p.text(at, align, text, font, INK);
}

pub fn wordmark(p: &Painter, left_mid: Pos2) {
    theme::kiln_mark(p, left_mid + vec2(14.0, 0.0), 0.95, 0.0);
    p.text(
        left_mid + vec2(34.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "KILN",
        egui::FontId::new(crate::theme::text::TITLE, theme::logo_font()),
        theme::TEXT,
    );
}
pub fn tile(p: &Painter, r: Rect, m: &suite::Module, name: bool) {
    glazed_brick(p, r, glaze(m.id), 0.8);
    let s = r.height() / 36.0;
    if name {
        mark(p, m.id, pos2(r.left() + r.height() * 0.62, r.center().y), 0.55 * s, INK);
        stamp(
            p,
            pos2(r.left() + r.height() * 1.12, r.center().y),
            egui::Align2::LEFT_CENTER,
            &m.title.to_uppercase(),
            // The logo, scaled with the hearth picture: not a text role.
            egui::FontId::new(15.0 * s, theme::logo_font()),
        );
    } else {
        mark(p, m.id, r.center(), 0.58 * s, INK);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/hearth/tests.rs"]
mod tests;
