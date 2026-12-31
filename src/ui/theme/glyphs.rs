use super::*;

/// The icon of a module, drawn 9 px to every side of `c`; false when `id` has none here. Reached through `draw_glyph`.
fn icon(p: &Painter, id: &str, c: Pos2, col: Color32) -> bool {
    let st = Stroke::new(1.6, col);
    let l = |a: (f32, f32), b: (f32, f32)| p.line_segment([pos2(c.x + a.0, c.y + a.1), pos2(c.x + b.0, c.y + b.1)], st);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    match id {
        "rig2d" => {
            p.circle_stroke(pt(-6.0, 6.0), 3.0, st);
            p.circle_stroke(pt(6.0, -6.0), 2.4, st);
            l((-4.0, 4.0), (4.0, -4.0));
            l((1.0, 8.0), (7.0, 4.0));
        }
        "build" => {
            p.add(Shape::closed_line(vec![pt(0.0, -9.0), pt(8.0, -4.5), pt(8.0, 4.5), pt(0.0, 9.0), pt(-8.0, 4.5), pt(-8.0, -4.5)], st));
            l((0.0, 0.0), (0.0, 9.0));
            l((0.0, 0.0), (8.0, -4.5));
            l((0.0, 0.0), (-8.0, -4.5));
        }
        "world" => {
            p.circle_stroke(pt(0.0, 1.0), 4.2, st);
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::FRAC_PI_4;
                l((t.cos() * 6.5, 1.0 + t.sin() * 6.5), (t.cos() * 9.0, 1.0 + t.sin() * 9.0));
            }
        }
        "animate" => {
            l((-9.0, 5.0), (9.0, 5.0));
            for x in [-6.0f32, 0.0, 6.0] {
                p.add(Shape::convex_polygon(
                    vec![pt(x, -4.0), pt(x + 3.0, -1.0), pt(x, 2.0), pt(x - 3.0, -1.0)],
                    if x == 0.0 { col } else { a(col, 120) },
                    st,
                ));
            }
        }
        "generate" => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let x = -9.0 + i as f32 * 1.125;
                    pt(x, (i as f32 * 0.9).sin() * 4.0 * (1.0 - (i as f32 - 8.0).abs() / 12.0))
                })
                .collect();
            p.add(Shape::line(pts, st));
            for (x, y) in [(-6.0, 7.0), (0.0, -8.0), (6.0, 7.0)] {
                p.circle_filled(pt(x, y), 1.4, col);
            }
        }
        "patterns" => {
            for (i, j) in [(0, 0), (1, 1)] {
                p.rect_filled(Rect::from_min_size(pt(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)), 0.0, col);
            }
            for (i, j) in [(1, 0), (0, 1)] {
                p.rect_stroke(
                    Rect::from_min_size(pt(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)),
                    0.0,
                    st,
                    StrokeKind::Inside,
                );
            }
        }
        "shaders" => {
            p.circle_stroke(pt(0.0, 0.0), 8.0, st);
            p.add(Shape::line(
                (0..=6)
                    .map(|i| {
                        let t = 3.6 + i as f32 * 0.35;
                        pt(t.cos() * 5.0, t.sin() * 5.0)
                    })
                    .collect(),
                Stroke::new(1.4, col),
            ));
            p.circle_filled(pt(-2.5, -2.5), 1.4, col);
        }
        "nodes" => {
            p.rect_stroke(Rect::from_min_size(pt(-9.0, -8.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_size(pt(2.0, 3.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside);
            p.add(Shape::line(vec![pt(-2.0, -5.5), pt(1.0, -5.5), pt(0.0, 5.5), pt(2.0, 5.5)], Stroke::new(1.2, col)));
        }
        "dialogue" => {
            p.add(Shape::closed_line(
                vec![pt(-9.0, -7.0), pt(9.0, -7.0), pt(9.0, 3.0), pt(0.0, 3.0), pt(-5.0, 8.0), pt(-4.0, 3.0), pt(-9.0, 3.0)],
                st,
            ));
            for x in [-4.0, 0.0, 4.0] {
                p.circle_filled(pt(x, -2.0), 1.1, col);
            }
        }
        "music" => {
            p.add(Shape::ellipse_filled(pt(-3.0, 6.0), vec2(4.0, 3.0), col));
            l((0.5, 6.0), (0.5, -8.0));
            l((0.5, -8.0), (7.0, -4.0));
        }
        "studio" => {
            p.rect_stroke(Rect::from_min_size(pt(-3.5, -9.0), vec2(7.0, 11.0)), 3.5, st, StrokeKind::Inside);
            l((-6.5, -1.0), (-6.5, 1.0));
            l((6.5, -1.0), (6.5, 1.0));
            p.add(Shape::line(vec![pt(-6.5, 1.0), pt(-4.5, 4.5), pt(0.0, 5.5), pt(4.5, 4.5), pt(6.5, 1.0)], st));
            l((0.0, 5.5), (0.0, 9.0));
            l((-4.0, 9.0), (4.0, 9.0));
        }
        "daw" => {
            for (i, (x, w)) in [(-9.0f32, 7.0f32), (-1.0, 10.0), (-6.0, 6.0)].iter().enumerate() {
                p.rect_filled(Rect::from_min_size(pt(*x, -8.0 + i as f32 * 6.0), vec2(*w, 4.0)), 1.0, col);
            }
            l((3.0, -9.0), (3.0, 9.0));
        }
        "font" => {
            l((-8.0, 7.0), (-2.5, -8.0));
            l((-2.5, -8.0), (3.0, 7.0));
            l((-6.0, 2.0), (1.0, 2.0));
            p.circle_stroke(pt(6.5, 4.0), 2.6, st);
            l((9.2, 1.0), (9.2, 7.0));
        }
        "library" => {
            for (i, (h, w)) in [(15.0, 4.5), (11.0, 4.5), (17.0, 4.5)].iter().enumerate() {
                let x = -8.0 + i as f32 * 6.0;
                p.rect_stroke(Rect::from_min_size(pt(x, 8.0 - h), vec2(*w, *h)), 0.0, st, StrokeKind::Inside);
            }
        }
        _ => return false,
    }
    true
}

pub(super) fn icon_button(ui: &mut egui::Ui, tip: &str, draw: impl FnOnce(&Painter, Pos2, bool)) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(20.0, 18.0), egui::Sense::click(), tip);
    let hot = resp.hovered();
    if hot {
        ui.painter().rect_filled(rect, 4.0, CONTROL);
    }
    draw(ui.painter(), rect.center(), hot);
    resp.on_hover_text(tip)
}

/// An icon in a line of text or a row, with nothing to click.
pub fn icon_mark(ui: &mut egui::Ui, id: &str, col: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), egui::Sense::hover());
    glyph(ui.painter(), id, rect.center(), col);
    resp
}

/// The arrow of a row that folds: down while its content shows, right while it is shut.
pub fn fold_mark(p: &Painter, c: Pos2, open: bool, col: Color32) {
    glyph_sized(p, kit::fold_arrow(open), c, col, size::BADGE);
}

pub fn eye_toggle(ui: &mut egui::Ui, on: bool, tip: &str) -> egui::Response {
    icon_button(ui, tip, |p, c, hot| {
        let col = if on && hot {
            TEXT
        } else if on {
            TEXT_SECONDARY
        } else {
            TEXT_MUTED
        };
        glyph(p, if on { "eye" } else { "eye_off" }, c, col);
    })
}

pub fn lock_toggle(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "Lock / unlock: locked items cannot be picked or moved on the canvas", |p, c, hot| {
        let col = if on {
            ACCENT
        } else if hot {
            TEXT_SECONDARY
        } else {
            TEXT_MUTED
        };
        glyph(p, if on { "lock" } else { "unlock" }, c, col);
    })
}

pub fn collider_toggle(ui: &mut egui::Ui, role: u8, tip: &str) -> egui::Response {
    icon_button(ui, tip, |p, c, hot| {
        let green = GROUP_4;
        let col = match role {
            0 => {
                if hot {
                    TEXT_SECONDARY
                } else {
                    SEPARATOR
                }
            }
            _ => green,
        };
        let st = Stroke::new(1.3, col);
        let r = Rect::from_center_size(c, vec2(10.0, 10.0));
        p.rect_stroke(r, 1.0, st, StrokeKind::Inside);
        if role == 1 {
            p.rect_filled(r.shrink(2.5), 0.5, col);
        }
        if role == 2 {
            p.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, col));
            p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.0, col));
        }
    })
}

pub fn fixed_panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // What is left, not the whole panel: anything placed above (Paint's dock bar space) is not covered twice, and the
    // cursor ends exactly at the panel's edge. Item spacing added past it made a resizable panel a little taller on
    // every frame, so a dock grew while you picked colours.
    let rect = ui.available_rect_before_wrap();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let sw = (rect.width() - 150.0).min(child.spacing().slider_width).max(50.0);
    child.spacing_mut().slider_width = sw;
    let r = add(&mut child);
    #[cfg(test)]
    {
        let over = child.min_rect().width() - rect.width();
        // A pass thrown away for a new layout never shows.
        if over > 1.0 && !child.ctx().will_discard() {
            if let Ok(mut l) = PANEL_OVERFLOW.lock() {
                l.push((rect.left(), over));
            }
        }
    }
    let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing);
    ui.advance_cursor_after_rect(rect);
    ui.spacing_mut().item_spacing = spacing;
    r
}

#[cfg(test)]
pub static PANEL_OVERFLOW: std::sync::Mutex<Vec<(f32, f32)>> = std::sync::Mutex::new(Vec::new());

pub fn radio_eye(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "show this option", |p, c, hot| {
        let col = if on {
            ACCENT
        } else if hot {
            TEXT_SECONDARY
        } else {
            TEXT_MUTED
        };
        p.circle_stroke(c, 5.5, Stroke::new(1.3, col));
        if on {
            p.circle_filled(c, 3.0, col);
        }
    })
}

pub fn switch_icon(ui: &mut egui::Ui, col: Color32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let st = Stroke::new(1.3, col);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.add(Shape::closed_line(vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)], st));
    for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() {
        if i == 1 {
            p.circle_filled(pt(*x, 1.5), 1.9, col);
        } else {
            p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150)));
        }
    }
    resp.on_hover_text("Swap set: exactly one option is shown");
}

/// `glyph` drawn `width` wide instead of `size::ICON`.
pub fn glyph_sized(p: &Painter, id: &str, c: Pos2, col: Color32, width: f32) {
    scaled(p, c, width / size::ICON, || glyph(p, id, c, col));
}

/// What the closure `draw` adds to `p`, scaled by `s` about `c`. Icons are drawn for one size, so their shapes are scaled
/// afterwards (line widths too) rather than every icon taking a size.
pub fn scaled<R>(p: &Painter, c: Pos2, s: f32, draw: impl FnOnce() -> R) -> R {
    let first = p.add(Shape::Noop);
    let out = draw();
    let end = p.add(Shape::Noop);
    let t = egui::emath::TSTransform::new(c.to_vec2() * (1.0 - s), s);
    p.ctx().graphics_mut(|g| {
        let list = g.entry(p.layer_id());
        for i in first.0 + 1..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |cs| cs.shape.transform(t));
        }
    });
    out
}

/// A `size::BADGE` icon at the bottom right corner inside `rect` (a thumbnail), on a backing that keeps it readable
/// over any picture. Returns the badge's rect, for its tooltip.
pub fn corner_badge(p: &Painter, rect: Rect, id: &str, col: Color32) -> Rect {
    let badge = Rect::from_min_size(rect.right_bottom() - vec2(size::BADGE, size::BADGE), vec2(size::BADGE, size::BADGE));
    // The key-cap corner (3 px); the backing is mostly opaque so the picture under it can't hide the icon.
    p.rect_filled(badge, 3.0, a(DOCK, 217));
    // Glyphs keep about 1 px clear inside their box, so a full-size one stays off the backing's edge.
    glyph_sized(p, id, badge.center(), col, size::BADGE);
    badge
}

/// The icon `id`, drawn for a box of `size::ICON` around `c`. An unknown id is a plain ring; a test keeps the source
/// free of those.
pub fn glyph(p: &Painter, id: &str, c: Pos2, col: Color32) {
    if !draw_glyph(p, id, c, col) {
        p.circle_stroke(c, 5.0, Stroke::new(1.5, col));
    }
}

/// Whether the icon `id` is drawn by anything.
#[cfg(test)]
pub fn has_glyph(p: &Painter, id: &str) -> bool {
    draw_glyph(p, id, Pos2::ZERO, crate::theme::TEXT)
}

/// Draws the icon `id`, or says that there is none. Every icon id of Kiln is known here: the arms below, then the
/// modules' own icons.
pub(super) fn draw_glyph(p: &Painter, id: &str, c: Pos2, col: Color32) -> bool {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let st = Stroke::new(1.5, col);
    let thin = Stroke::new(1.1, col);
    let soft = a(col, 70);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let l = |p0: (f32, f32), p1: (f32, f32), s: Stroke| p.line_segment([pt(p0.0, p0.1), pt(p1.0, p1.1)], s);
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=16)
            .map(|i| {
                let t = a0 + (a1 - a0) * i as f32 / 16.0;
                pt(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect()
    };
    match id {
        "select" => {
            p.add(Shape::convex_polygon(
                vec![pt(-4.5, -7.5), pt(-4.5, 5.5), pt(-1.2, 2.4), pt(1.2, 7.8), pt(3.4, 6.8), pt(1.0, 1.8), pt(5.6, 1.8)],
                soft,
                st,
            ));
        }
        "light" => {
            p.circle_stroke(pt(0.0, -1.5), 4.2, st);
            l((-2.0, 3.6), (2.0, 3.6), thin);
            l((-1.5, 5.6), (1.5, 5.6), thin);
            for k in 0..5 {
                let t = -PI + 0.35 + k as f32 * 0.6;
                p.line_segment([pt(t.cos() * 6.0, -1.5 + t.sin() * 6.0), pt(t.cos() * 7.8, -1.5 + t.sin() * 7.8)], thin);
            }
        }
        "cube" | "obj" => {
            let (f, t, r) = (
                [pt(-6.0, -2.0), pt(1.0, -2.0), pt(1.0, 6.0), pt(-6.0, 6.0)],
                [pt(-6.0, -2.0), pt(-2.0, -6.5), pt(5.0, -6.5), pt(1.0, -2.0)],
                [pt(1.0, -2.0), pt(5.0, -6.5), pt(5.0, 1.5), pt(1.0, 6.0)],
            );
            if id == "cube" {
                p.add(Shape::convex_polygon(f.to_vec(), soft, st));
                p.add(Shape::convex_polygon(t.to_vec(), a(col, 40), st));
                p.add(Shape::convex_polygon(r.to_vec(), a(col, 25), st));
            } else {
                for q in [f, t, r] {
                    p.add(Shape::closed_line(q.to_vec(), thin));
                }
            }
        }
        "extrude" => {
            l((-6.0, 6.0), (6.0, 6.0), st);
            l((-6.0, 6.0), (-6.0, 2.0), thin);
            l((6.0, 6.0), (6.0, 2.0), thin);
            l((-6.0, 2.0), (6.0, 2.0), thin);
            l((0.0, 2.0), (0.0, -7.0), st);
            l((0.0, -7.0), (-3.0, -4.0), st);
            l((0.0, -7.0), (3.0, -4.0), st);
        }
        "inset" => {
            for (a, b, s) in [(6.5, 6.5, st), (3.0, 3.0, thin)] {
                l((-a, -b), (a, -b), s);
                l((a, -b), (a, b), s);
                l((a, b), (-a, b), s);
                l((-a, b), (-a, -b), s);
            }
        }
        "bevel" => {
            l((-7.0, 6.0), (-1.0, 6.0), st);
            l((-1.0, 6.0), (6.0, -1.0), st);
            l((6.0, -1.0), (6.0, -7.0), st);
            l((-1.0, 6.0), (6.0, 6.0), thin);
            l((6.0, 6.0), (6.0, -1.0), thin);
        }
        "bridge" => {
            for x in [-6.0, 6.0] {
                l((x, -6.5), (x, 6.5), st);
            }
            for y in [-4.0, 0.0, 4.0] {
                l((-6.0, y), (6.0, y), thin);
            }
        }
        "dissolve" => {
            p.add(Shape::closed_line(vec![pt(-6.5, -6.0), pt(6.5, -6.0), pt(6.5, 6.0), pt(-6.5, 6.0)], st));
            for y in [-6.0, -1.5, 3.0] {
                l((0.0, y), (0.0, y + 3.0), thin);
            }
        }
        "slide" => {
            for y in [-6.0, 6.0] {
                l((-7.0, y), (7.0, y), thin);
            }
            l((-3.0, -6.0), (-3.0, 6.0), st);
            l((0.0, 0.0), (6.5, 0.0), thin);
            l((6.5, 0.0), (4.0, -2.5), thin);
            l((6.5, 0.0), (4.0, 2.5), thin);
        }
        "crease" => {
            p.add(Shape::line(vec![pt(-7.0, 5.0), pt(0.0, -5.0), pt(7.0, 5.0)], st));
            l((0.0, -5.0), (0.0, 6.5), thin);
        }
        "smooth" => {
            p.add(Shape::line(vec![pt(-7.0, 5.5), pt(0.0, -6.5), pt(7.0, 5.5)], thin));
            let round = (0..=12).map(|i| i as f32 / 12.0 * PI).map(|t| pt(-7.0 * t.cos(), 5.5 - 6.0 * t.sin().powi(2)));
            p.add(Shape::line(round.collect(), st));
        }
        "bend" => {
            for r in [3.0, 7.0] {
                let arc = (0..=12).map(|i| i as f32 / 12.0 * PI).map(|t| pt(-r * t.cos(), 4.0 - r * 1.3 * t.sin()));
                p.add(Shape::line(arc.collect(), st));
            }
            l((-7.0, 4.0), (-3.0, 4.0), st);
            l((3.0, 4.0), (7.0, 4.0), st);
        }
        "twist" => {
            for y in [-7.0, 7.0] {
                l((-4.5, y), (4.5, y), thin);
            }
            for side in [-1.0, 1.0] {
                let turn = (0..=12).map(|i| i as f32 / 12.0).map(|t| pt(side * 4.5 * (t * PI).cos(), -7.0 + 14.0 * t));
                p.add(Shape::line(turn.collect(), st));
            }
        }
        "taper" => {
            p.add(Shape::closed_line(vec![pt(-2.5, -6.5), pt(2.5, -6.5), pt(7.0, 6.5), pt(-7.0, 6.5)], st));
        }
        "solidify" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -1.0), pt(-2.0, -5.5), pt(7.0, -5.5), pt(2.0, -1.0)], st));
            p.add(Shape::line(vec![pt(-7.0, -1.0), pt(-7.0, 4.0), pt(2.0, 4.0), pt(7.0, -0.5), pt(7.0, -5.5)], thin));
            l((2.0, -1.0), (2.0, 4.0), thin);
        }
        "monitor" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 3.0), pt(-7.0, 3.0)], st));
            l((0.0, 3.0), (0.0, 6.0), thin);
            l((-3.5, 6.5), (3.5, 6.5), st);
        }
        "wrench" => {
            l((-6.0, 6.0), (0.5, -0.5), st);
            // The jaw is open to the upper right.
            let jaw = (0..=12).map(|i| i as f32 / 12.0 * PI * 1.5).map(|t| pt(3.0 + 3.6 * t.cos(), -3.0 + 3.6 * t.sin()));
            p.add(Shape::line(jaw.collect(), st));
        }
        "loopcut" => {
            l((-6.5, -6.0), (6.5, -6.0), thin);
            l((-6.5, 6.0), (6.5, 6.0), thin);
            l((-6.5, -6.0), (-6.5, 6.0), thin);
            l((6.5, -6.0), (6.5, 6.0), thin);
            l((0.0, -8.0), (0.0, 8.0), st);
        }
        "door" => {
            p.add(Shape::line(vec![pt(-5.0, 7.0), pt(-5.0, -7.0), pt(5.0, -7.0), pt(5.0, 7.0)], st));
            l((-7.5, 7.0), (7.5, 7.0), thin);
            p.circle_filled(pt(2.2, 0.5), 1.4, col);
        }
        "corridor" => {
            p.add(Shape::line(vec![pt(-7.0, 7.0), pt(-7.0, -7.0), pt(7.0, -7.0)], st));
            p.add(Shape::line(vec![pt(0.0, 7.0), pt(0.0, 0.0), pt(7.0, 0.0)], st));
        }
        "hole" => {
            l((-6.5, -6.5), (6.5, -6.5), thin);
            l((6.5, -6.5), (6.5, 6.5), thin);
            l((6.5, 6.5), (-6.5, 6.5), thin);
            l((-6.5, 6.5), (-6.5, -6.5), thin);
            p.circle_stroke(pt(0.0, 0.0), 3.6, st);
        }
        "subdiv" => {
            l((-6.5, -6.5), (6.5, -6.5), st);
            l((6.5, -6.5), (6.5, 6.5), st);
            l((6.5, 6.5), (-6.5, 6.5), st);
            l((-6.5, 6.5), (-6.5, -6.5), st);
            l((0.0, -6.5), (0.0, 6.5), thin);
            l((-6.5, 0.0), (6.5, 0.0), thin);
        }
        "fog" => {
            l((-7.0, -4.0), (3.0, -4.0), st);
            l((-4.0, 0.0), (7.0, 0.0), st);
            l((-7.0, 4.0), (4.0, 4.0), st);
        }
        "merge" => {
            l((-6.5, -6.5), (0.0, 1.0), st);
            l((6.5, -6.5), (0.0, 1.0), st);
            l((0.0, 1.0), (0.0, 7.0), st);
            p.circle_stroke(pt(0.0, 1.0), 2.0, thin);
        }
        "separate" => {
            for (x, y) in [(-3.5, -3.5), (3.5, 3.5)] {
                l((x - 3.0, y - 3.0), (x + 3.0, y - 3.0), st);
                l((x + 3.0, y - 3.0), (x + 3.0, y + 3.0), st);
                l((x + 3.0, y + 3.0), (x - 3.0, y + 3.0), st);
                l((x - 3.0, y + 3.0), (x - 3.0, y - 3.0), st);
            }
        }
        "mirror" => {
            l((0.0, -8.0), (0.0, 8.0), thin);
            l((-2.5, -5.0), (-2.5, 5.0), st);
            l((-2.5, 5.0), (-7.0, 5.0), st);
            l((-7.0, 5.0), (-2.5, -5.0), st);
            l((2.5, -5.0), (2.5, 5.0), thin);
            l((2.5, 5.0), (7.0, 5.0), thin);
            l((7.0, 5.0), (2.5, -5.0), thin);
        }
        "mirror_h" => {
            l((-8.0, 0.0), (8.0, 0.0), thin);
            l((-5.0, -2.5), (5.0, -2.5), st);
            l((5.0, -2.5), (5.0, -7.0), st);
            l((5.0, -7.0), (-5.0, -2.5), st);
            l((-5.0, 2.5), (5.0, 2.5), thin);
            l((5.0, 2.5), (5.0, 7.0), thin);
            l((5.0, 7.0), (-5.0, 2.5), thin);
        }
        "smudge" => {
            // A finger drag: a solid blob pulling a fading smear behind it (QA-0142).
            p.circle_filled(pt(3.5, 0.0), 3.4, col);
            for (k, y) in [-3.5, 0.0, 3.5].into_iter().enumerate() {
                l((-6.5, y), (1.0, y), Stroke::new(1.8, col.gamma_multiply(0.7 - k as f32 * 0.2)));
            }
        }
        "droplet" => {
            // A water drop (QA-0142).
            let mut pts = vec![pt(0.0, -6.5)];
            let (from, to) = (58.0_f32.to_radians(), 302.0_f32.to_radians());
            for i in 0..=16 {
                let a = from + (to - from) * i as f32 / 16.0;
                pts.push(pt(a.sin() * 4.6, 2.0 - a.cos() * 4.6));
            }
            p.add(Shape::convex_polygon(pts, col.gamma_multiply(0.45), Stroke::new(1.6, col)));
        }
        "stamp" => {
            // A rubber stamp: knob, neck and a broad base over the ink line (QA-0188).
            p.circle_filled(pt(0.0, -5.0), 2.6, col);
            l((0.0, -3.0), (0.0, 0.5), Stroke::new(2.4, col));
            p.rect_filled(Rect::from_center_size(pt(0.0, 2.5), vec2(12.0, 4.0)), 1.0, col);
            l((-6.0, 6.5), (6.0, 6.5), Stroke::new(1.4, col.gamma_multiply(0.6)));
        }
        "line" => {
            l((-6.0, 6.0), (6.0, -6.0), Stroke::new(1.6, col));
            p.circle_filled(pt(-6.0, 6.0), 1.8, col);
            p.circle_filled(pt(6.0, -6.0), 1.8, col);
        }
        "eyedropper" => {
            // Bulb, collar, glass tube and a drop at the tip (QA-0142).
            l((4.0, -4.0), (6.0, -6.0), Stroke::new(3.6, col));
            l((1.5, -1.5), (4.5, -4.5), Stroke::new(1.6, col));
            l((2.5, -5.5), (5.5, -2.5), Stroke::new(1.6, col));
            l((-4.5, 4.5), (1.5, -1.5), Stroke::new(2.4, col.gamma_multiply(0.7)));
            p.circle_filled(pt(-6.0, 6.0), 1.2, col);
        }
        "radial" => {
            p.circle_filled(pt(0.0, 0.0), 1.6, col);
            for k in 0..6 {
                let t = k as f32 * TAU / 6.0 - FRAC_PI_2;
                l((3.0 * t.cos(), 3.0 * t.sin()), (7.5 * t.cos(), 7.5 * t.sin()), st);
            }
        }
        "kaleido" => {
            p.add(Shape::closed_line(
                vec![pt(0.0, -7.5), pt(6.5, -3.75), pt(6.5, 3.75), pt(0.0, 7.5), pt(-6.5, 3.75), pt(-6.5, -3.75)],
                thin,
            ));
            for k in 0..3 {
                let t = k as f32 * PI / 3.0 - FRAC_PI_2;
                l((-7.0 * t.cos(), -7.0 * t.sin()), (7.0 * t.cos(), 7.0 * t.sin()), thin);
            }
            p.circle_filled(pt(0.0, 0.0), 1.5, col);
        }
        "wrap" => {
            p.rect_stroke(Rect::from_min_size(pt(-4.0, -4.0), vec2(8.0, 8.0)), 0.0, thin, StrokeKind::Inside);
            for (dx, dy) in [(-8.0f32, 0.0f32), (8.0, 0.0), (0.0, -8.0), (0.0, 8.0)] {
                p.rect_stroke(
                    Rect::from_min_size(pt(-4.0 + dx, -4.0 + dy), vec2(8.0, 8.0)),
                    0.0,
                    Stroke::new(1.0, soft),
                    StrokeKind::Inside,
                );
            }
            l((-2.0, 0.0), (2.0, 0.0), st);
        }
        "paper" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -7.0), pt(3.0, -7.0), pt(6.0, -4.0), pt(6.0, 7.0), pt(-6.0, 7.0)], thin));
            l((3.0, -7.0), (3.0, -4.0), thin);
            l((3.0, -4.0), (6.0, -4.0), thin);
            for (x, y) in [(-3.0f32, -1.0f32), (1.0, 1.5), (-2.0, 4.0), (2.5, 4.8)] {
                p.circle_filled(pt(x, y), 0.9, col);
            }
        }
        "pressure" => {
            p.add(Shape::closed_line(vec![pt(-2.0, -1.0), pt(-4.5, -7.0), pt(4.5, -7.0), pt(2.0, -1.0)], thin));
            l((0.0, -1.0), (0.0, 3.0), thin);
            l((0.0, 7.5), (0.0, 3.5), st);
            p.add(Shape::line(vec![pt(-3.0, 5.0), pt(0.0, 7.8), pt(3.0, 5.0)], st));
            l((-6.0, 3.0), (6.0, 3.0), thin);
        }
        "linked" => {
            p.circle_stroke(pt(-3.5, 0.0), 3.5, st);
            p.circle_stroke(pt(3.5, 0.0), 3.5, st);
        }
        "grow" => {
            l((-2.5, -2.5), (2.5, -2.5), st);
            l((2.5, -2.5), (2.5, 2.5), st);
            l((2.5, 2.5), (-2.5, 2.5), st);
            l((-2.5, 2.5), (-2.5, -2.5), st);
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                l((a * 4.0, b * 4.0), (a * 7.0, b * 7.0), thin);
            }
        }
        "invert" => {
            p.circle_stroke(pt(0.0, 0.0), 6.5, st);
            p.circle_filled(pt(-2.0, 0.0), 3.5, col);
            l((0.0, -6.5), (0.0, 6.5), thin);
        }
        "uv" => {
            l((-6.5, -6.5), (6.5, -6.5), thin);
            l((6.5, -6.5), (6.5, 6.5), thin);
            l((6.5, 6.5), (-6.5, 6.5), thin);
            l((-6.5, 6.5), (-6.5, -6.5), thin);
            l((-3.5, 3.5), (3.5, 2.0), st);
            l((3.5, 2.0), (1.5, -3.5), st);
            l((1.5, -3.5), (-3.5, 3.5), st);
        }
        "knife" => {
            l((-7.0, 7.0), (-2.0, 2.0), Stroke::new(2.4, col));
            l((-2.0, 2.0), (7.0, -7.0), st);
            l((-2.0, 2.0), (2.0, 3.5), thin);
            l((2.0, 3.5), (7.0, -7.0), thin);
        }
        "room" => {
            p.add(Shape::line(vec![pt(-7.0, -5.0), pt(-7.0, 6.0), pt(7.0, 6.0), pt(7.0, -5.0)], st));
            p.add(Shape::line(vec![pt(-7.0, 6.0), pt(-3.0, 2.0), pt(3.0, 2.0), pt(7.0, 6.0)], thin));
            l((-3.0, 2.0), (-3.0, -6.0), thin);
            l((3.0, 2.0), (3.0, -6.0), thin);
        }
        "move" => {
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                l((0.0, 0.0), (dx * 7.0, dy * 7.0), st);
                let (ex, ey) = (dx * 7.0, dy * 7.0);
                p.add(Shape::convex_polygon(
                    vec![
                        pt(ex, ey),
                        pt(ex - dx * 3.0 - dy * 2.5, ey - dy * 3.0 - dx * 2.5),
                        pt(ex - dx * 3.0 + dy * 2.5, ey - dy * 3.0 + dx * 2.5),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        "scale" => {
            p.rect_stroke(Rect::from_min_max(pt(-7.0, -1.0), pt(1.0, 7.0)), 0.0, thin, StrokeKind::Inside);
            l((-2.0, 2.0), (6.5, -6.5), st);
            p.add(Shape::convex_polygon(vec![pt(7.0, -7.0), pt(1.5, -6.5), pt(6.5, -1.5)], col, Stroke::NONE));
        }
        "pose" => {
            p.circle_stroke(pt(0.0, -5.5), 2.2, st);
            l((0.0, -3.2), (0.0, 2.5), st);
            l((0.0, -1.5), (-5.0, -4.0), st);
            l((0.0, -1.5), (5.0, 0.5), st);
            l((0.0, 2.5), (-3.5, 7.5), st);
            l((0.0, 2.5), (4.0, 7.0), st);
        }
        "brush" | "paint3d" => {
            l((5.5, -7.0), (-1.0, 0.5), Stroke::new(2.2, col));
            p.add(Shape::convex_polygon(vec![pt(-1.5, 0.0), pt(1.0, 2.2), pt(-2.5, 7.0), pt(-6.5, 6.5)], soft, st));
            if id == "paint3d" {
                p.circle_stroke(pt(3.5, 4.0), 3.2, thin);
            }
        }
        "vcolor" => {
            p.add(Shape::closed_line(vec![pt(0.0, -6.5), pt(6.5, 5.5), pt(-6.5, 5.5)], thin));
            p.circle_filled(pt(0.0, -6.5), 2.3, GROUP_1);
            p.circle_filled(pt(6.5, 5.5), 2.3, GROUP_4);
            p.circle_filled(pt(-6.5, 5.5), 2.3, GROUP_6);
        }
        "face" => {
            p.add(Shape::convex_polygon(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], a(col, 120), thin));
        }
        "edge" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], Stroke::new(1.0, a(col, 90))));
            l((5.0, -6.0), (6.0, 5.0), Stroke::new(2.4, col));
        }
        "vertex" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)], Stroke::new(1.0, a(col, 90))));
            for q in [pt(-6.0, -4.0), pt(5.0, -6.0), pt(6.0, 5.0), pt(-5.0, 6.0)] {
                p.circle_filled(q, 2.0, col);
            }
        }
        "bone" => {
            p.add(Shape::convex_polygon(vec![pt(-6.0, 6.0), pt(-2.2, 0.8), pt(6.0, -6.0), pt(0.8, 2.2)], soft, thin));
            p.circle_filled(pt(-6.0, 6.0), 2.4, col);
            p.circle_stroke(pt(6.0, -6.0), 1.6, thin);
        }
        "mesh" => {
            p.add(Shape::closed_line(vec![pt(0.0, -7.5), pt(7.5, 6.0), pt(-7.5, 6.0)], st));
            l((-3.7, -0.8), (3.7, -0.8), thin);
            l((-3.7, -0.8), (0.0, 6.0), thin);
            l((3.7, -0.8), (0.0, 6.0), thin);
            for (x, y) in [(0.0, -7.5), (7.5, 6.0), (-7.5, 6.0)] {
                p.circle_filled(pt(x, y), 1.5, col);
            }
        }
        "weights" => {
            p.circle_stroke(pt(0.0, 0.0), 7.0, thin);
            p.circle_filled(pt(0.0, 0.0), 4.6, a(col, 55));
            p.circle_filled(pt(0.0, 0.0), 2.4, col);
        }
        "pivot" => {
            p.circle_stroke(pt(0.0, 0.0), 4.0, st);
            l((0.0, -8.0), (0.0, -5.0), st);
            l((0.0, 5.0), (0.0, 8.0), st);
            l((-8.0, 0.0), (-5.0, 0.0), st);
            l((5.0, 0.0), (8.0, 0.0), st);
            p.circle_filled(pt(0.0, 0.0), 1.2, col);
        }
        "liquid" => {
            let mut v = vec![pt(0.0, -8.0)];
            v.extend(arc(0.0, 2.2, 5.2, -0.45, PI + 0.45).into_iter().rev());
            p.add(Shape::convex_polygon(v, soft, st));
            p.circle_filled(pt(-1.8, 3.2), 1.1, a(col, 160));
        }
        "text" => {
            l((-6.0, -6.0), (6.0, -6.0), st);
            l((0.0, -6.0), (0.0, 6.0), st);
            l((-2.5, 6.0), (2.5, 6.0), thin);
        }
        "mask" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 12.0)), 1.0, st, StrokeKind::Inside);
            p.circle_filled(c, 4.2, soft);
            p.circle_stroke(c, 4.2, thin);
        }
        "onion" => {
            p.circle_stroke(pt(-3.0, 0.0), 5.2, Stroke::new(1.2, a(col, 120)));
            p.circle_stroke(pt(3.0, 0.0), 5.2, st);
        }
        "play" => {
            p.add(Shape::convex_polygon(vec![pt(-4.5, -6.5), pt(6.0, 0.0), pt(-4.5, 6.5)], col, Stroke::NONE));
        }
        "record" => {
            p.circle_stroke(c, 6.5, thin);
            p.circle_filled(c, 4.0, col);
        }
        "stop" => {
            p.rect_filled(Rect::from_center_size(c, vec2(11.0, 11.0)), 0.0, col);
        }
        "pause" => {
            for x in [-3.5f32, 3.5] {
                p.rect_filled(Rect::from_center_size(pt(x, 0.0), vec2(3.6, 12.0)), 1.0, col);
            }
        }
        "step_frame" => {
            p.add(Shape::convex_polygon(vec![pt(-2.5, -6.0), pt(6.0, 0.0), pt(-2.5, 6.0)], col, Stroke::NONE));
            p.rect_filled(Rect::from_center_size(pt(-5.0, 0.0), vec2(3.0, 12.0)), 1.0, col);
        }
        "step_into" => {
            l((0.0, -8.0), (0.0, 0.0), st);
            p.add(Shape::line(vec![pt(-4.0, -4.0), pt(0.0, 0.5), pt(4.0, -4.0)], st));
            p.circle_filled(pt(0.0, 5.5), 2.4, col);
        }
        "step_out" => {
            l((0.0, 1.0), (0.0, -7.0), st);
            p.add(Shape::line(vec![pt(-4.0, -3.0), pt(0.0, -7.5), pt(4.0, -3.0)], st));
            p.circle_filled(pt(0.0, 5.5), 2.4, col);
        }
        "step_over" => {
            p.add(Shape::line(arc(0.0, 1.0, 6.5, PI, TAU), st));
            p.add(Shape::line(vec![pt(2.8, -1.0), pt(6.5, 1.5), pt(8.5, -2.8)], st));
            p.circle_filled(pt(0.0, 5.0), 2.4, col);
        }
        "play_scene" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(17.0, 15.0)), 2.0, st, StrokeKind::Inside);
            l((-8.0, -3.5), (8.0, -3.5), thin);
            p.add(Shape::convex_polygon(vec![pt(-2.5, -1.0), pt(3.5, 2.3), pt(-2.5, 5.6)], col, Stroke::NONE));
        }
        "key" => {
            p.add(Shape::convex_polygon(vec![pt(0.0, -6.5), pt(5.5, 0.0), pt(0.0, 6.5), pt(-5.5, 0.0)], soft, st));
        }
        "curve" => {
            p.add(Shape::line(
                (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        pt(-7.0 + 14.0 * t, 6.0 - 12.0 * (t * t * (3.0 - 2.0 * t)))
                    })
                    .collect(),
                st,
            ));
            p.circle_filled(pt(-7.0, 6.0), 1.6, col);
            p.circle_filled(pt(7.0, -6.0), 1.6, col);
        }
        "dope" => {
            for (i, y) in [-5.5f32, 0.0, 5.5].iter().enumerate() {
                l((-8.0, *y), (8.0, *y), Stroke::new(1.0, a(col, 90)));
                let x = [-3.5f32, 2.5, -0.5][i];
                p.add(Shape::convex_polygon(vec![pt(x, y - 2.8), pt(x + 2.8, *y), pt(x, y + 2.8), pt(x - 2.8, *y)], col, Stroke::NONE));
            }
        }
        "columns" => {
            p.rect_stroke(Rect::from_min_max(pt(-7.0, -6.0), pt(7.0, 6.0)), 1.5, st, StrokeKind::Inside);
            l((0.0, -6.0), (0.0, 6.0), st);
        }
        "heading" => {
            l((-4.5, -6.0), (-4.5, 6.0), st);
            l((4.5, -6.0), (4.5, 6.0), st);
            l((-4.5, 0.0), (4.5, 0.0), st);
        }
        "bold" => {
            let heavy = Stroke::new(2.4, col);
            l((-3.5, -6.0), (-3.5, 6.0), heavy);
            p.add(Shape::line(vec![pt(-3.5, -6.0), pt(1.5, -6.0), pt(3.5, -3.0), pt(1.5, 0.0), pt(-3.5, 0.0)], heavy));
            p.add(Shape::line(vec![pt(1.5, 0.0), pt(4.5, 3.0), pt(2.0, 6.0), pt(-3.5, 6.0)], heavy));
        }
        "italic" => {
            l((-1.0, -6.0), (5.0, -6.0), st);
            l((-5.0, 6.0), (1.0, 6.0), st);
            l((2.0, -6.0), (-2.0, 6.0), st);
        }
        "bullets" => {
            for y in [-5.0f32, 0.0, 5.0] {
                p.circle_filled(pt(-6.0, y), 1.3, col);
                l((-2.5, y), (7.0, y), st);
            }
        }
        "quote" => {
            // A bar down the side of three lines.
            l((-5.5, -6.0), (-5.5, 6.0), Stroke::new(2.2, col));
            for (y, to) in [(-4.5, 6.5), (0.0, 6.5), (4.5, 2.5)] {
                l((-2.0, y), (to, y), st);
            }
        }
        "code" => {
            p.add(Shape::line(vec![pt(-4.0, -4.0), pt(-7.0, 0.0), pt(-4.0, 4.0)], st));
            p.add(Shape::line(vec![pt(4.0, -4.0), pt(7.0, 0.0), pt(4.0, 4.0)], st));
            l((1.5, -6.0), (-1.5, 6.0), st);
        }
        "checkbox" => {
            p.rect_stroke(Rect::from_min_max(pt(-6.5, -6.5), pt(6.5, 6.5)), 2.0, st, StrokeKind::Inside);
            p.add(Shape::line(vec![pt(-3.5, 0.0), pt(-1.0, 2.8), pt(3.8, -2.8)], st));
        }
        "link" => {
            // Two rings of a chain, leaning.
            p.add(Shape::line(vec![pt(-1.0, -3.0), pt(2.5, -6.5), pt(6.5, -2.5), pt(3.0, 1.0)], st));
            p.add(Shape::line(vec![pt(1.0, 3.0), pt(-2.5, 6.5), pt(-6.5, 2.5), pt(-3.0, -1.0)], st));
            l((-2.5, 2.5), (2.5, -2.5), st);
        }
        "wikilink" => {
            // The brackets of [[a link]], one bold pair: two thin pairs read as a film strip at this size.
            for side in [-1.0f32, 1.0] {
                p.add(Shape::line(
                    vec![pt(side * 2.5, -6.0), pt(side * 6.0, -6.0), pt(side * 6.0, 6.0), pt(side * 2.5, 6.0)],
                    Stroke::new(2.2, col),
                ));
            }
        }
        "note" => {
            // A page with a folded corner and lines of text.
            p.add(Shape::closed_line(vec![pt(-5.5, -7.0), pt(1.5, -7.0), pt(5.5, -3.0), pt(5.5, 7.0), pt(-5.5, 7.0)], st));
            p.add(Shape::line(vec![pt(1.5, -7.0), pt(1.5, -3.0), pt(5.5, -3.0)], thin));
            l((-3.0, 0.5), (3.0, 0.5), thin);
            l((-3.0, 3.5), (1.5, 3.5), thin);
        }
        "paste" => {
            // A clipboard with a sheet's lines.
            p.rect_stroke(Rect::from_min_max(pt(-5.5, -5.5), pt(5.5, 7.0)), 0.0, st, StrokeKind::Inside);
            p.rect_filled(Rect::from_min_max(pt(-2.5, -7.5), pt(2.5, -3.5)), 0.0, col);
            l((-3.0, 0.0), (3.0, 0.0), thin);
            l((-3.0, 3.0), (3.0, 3.0), thin);
        }
        "outline" => {
            // A solid shape with a line around it.
            p.rect_filled(Rect::from_center_size(c, vec2(7.0, 7.0)), 0.0, col);
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 0.0, st, StrokeKind::Inside);
        }
        "drive" => {
            // A slider and its handle: one value drives another.
            l((-6.5, 0.0), (6.5, 0.0), st);
            p.rect_filled(Rect::from_center_size(pt(2.0, 0.0), vec2(4.0, 9.0)), 0.0, col);
        }
        "flame" => {
            p.add(Shape::closed_line(
                vec![pt(0.5, -7.5), pt(4.5, -2.0), pt(5.0, 2.5), pt(2.5, 6.5), pt(-2.5, 6.5), pt(-5.0, 2.5), pt(-3.5, -1.5), pt(-1.5, 0.0)],
                st,
            ));
            p.add(Shape::line(vec![pt(-1.5, 6.0), pt(-1.0, 3.5), pt(0.5, 1.5), pt(1.8, 4.0), pt(1.5, 6.0)], thin));
        }
        "tag" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(0.0, -6.0), pt(7.0, 1.0), pt(1.0, 7.0), pt(-7.0, -1.0)], st));
            p.circle_filled(pt(-3.5, -2.5), 1.4, col);
        }
        "effect" => {
            p.add(Shape::convex_polygon(
                vec![pt(0.0, -8.0), pt(1.9, -1.9), pt(8.0, 0.0), pt(1.9, 1.9), pt(0.0, 8.0), pt(-1.9, 1.9), pt(-8.0, 0.0), pt(-1.9, -1.9)],
                soft,
                thin,
            ));
            p.circle_filled(pt(5.5, -5.5), 1.2, col);
        }
        "folder" => {
            p.add(Shape::closed_line(vec![pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0), pt(-8.0, 6.0)], st));
            p.add(Shape::line(vec![pt(-8.0, -1.0), pt(8.0, -1.0)], thin));
        }
        "open" => {
            p.add(Shape::closed_line(vec![pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(6.0, -3.0), pt(6.0, 6.0), pt(-8.0, 6.0)], st));
            p.add(Shape::line(vec![pt(-8.0, 6.0), pt(-5.0, 0.0), pt(8.5, 0.0), pt(6.0, 6.0)], thin));
        }
        "fit" => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                p.add(Shape::line(vec![pt(sx * 7.0, sy * 3.0), pt(sx * 7.0, sy * 7.0), pt(sx * 3.0, sy * 7.0)], st));
            }
            p.rect_filled(Rect::from_center_size(c, vec2(5.0, 5.0)), 0.0, soft);
        }
        "export" => {
            l((0.0, 3.5), (0.0, -7.0), st);
            p.add(Shape::line(vec![pt(-3.5, -3.5), pt(0.0, -7.2), pt(3.5, -3.5)], st));
            p.add(Shape::line(vec![pt(-7.0, 1.0), pt(-7.0, 7.0), pt(7.0, 7.0), pt(7.0, 1.0)], st));
        }
        "import" => {
            l((0.0, -7.0), (0.0, 3.5), st);
            p.add(Shape::line(vec![pt(-3.5, 0.2), pt(0.0, 3.8), pt(3.5, 0.2)], st));
            p.add(Shape::line(vec![pt(-7.0, 1.0), pt(-7.0, 7.0), pt(7.0, 7.0), pt(7.0, 1.0)], st));
        }
        "volume" | "mute" => {
            p.add(Shape::convex_polygon(
                vec![pt(-8.0, -3.0), pt(-4.0, -3.0), pt(1.0, -7.5), pt(1.0, 7.5), pt(-4.0, 3.0), pt(-8.0, 3.0)],
                soft,
                st,
            ));
            if id == "mute" {
                l((4.0, -4.0), (9.0, 4.0), st);
                l((9.0, -4.0), (4.0, 4.0), st);
            } else {
                p.add(Shape::line(arc(1.5, 0.0, 4.5, -0.9, 0.9), st));
                p.add(Shape::line(arc(1.5, 0.0, 8.0, -0.9, 0.9), st));
            }
        }
        "rows_compact" | "rows" | "rows_large" => {
            let (n, h) = match id {
                "rows_compact" => (4, 2.0),
                "rows_large" => (2, 5.0),
                _ => (3, 3.0),
            };
            let step = 18.0 / n as f32;
            for k in 0..n {
                let y = -9.0 + step * (k as f32 + 0.5) - h / 2.0;
                p.rect_filled(Rect::from_min_size(pt(-8.0, y), vec2(16.0, h)), 1.0, col);
            }
        }
        "undo" | "redo" => {
            let f = if id == "redo" { -1.0 } else { 1.0 };
            let v: Vec<Pos2> =
                arc(0.0, 1.0, 5.5, -FRAC_PI_2 * 1.2, FRAC_PI_2 * 1.0).into_iter().map(|q| pos2(c.x + (q.x - c.x) * f, q.y)).collect();
            p.add(Shape::line(v, st));
            let tip = pt(-5.0 * f, -4.0);
            p.add(Shape::convex_polygon(
                vec![tip + vec2(2.0 * f, -3.2), tip + vec2(-2.2 * f, 0.4), tip + vec2(2.8 * f, 2.6)],
                col,
                Stroke::NONE,
            ));
        }
        "delete" => {
            l((-5.5, -3.5), (5.5, -3.5), st);
            l((-2.0, -5.5), (2.0, -5.5), st);
            p.add(Shape::closed_line(vec![pt(-4.5, -3.5), pt(-3.8, 7.0), pt(3.8, 7.0), pt(4.5, -3.5)], st));
            l((-1.4, -1.0), (-1.2, 4.5), thin);
            l((1.4, -1.0), (1.2, 4.5), thin);
        }
        "paint" => {
            // Three paint dots, fading out: the colour wheel's stand-in in the Docks menu.
            for (x, y, alpha) in [(-3.5f32, -3.0f32, 255u8), (3.5, -3.0, 170), (0.0, 3.5, 90)] {
                p.circle_filled(pt(x, y), 3.2, a(col, alpha));
            }
        }
        "layers" => {
            for (k, o) in [4.0f32, 0.0, -4.0].iter().enumerate() {
                let cl = if k == 2 { col } else { a(col, 150) };
                p.add(Shape::closed_line(vec![pt(0.0, o - 3.2), pt(7.5, *o), pt(0.0, o + 3.2), pt(-7.5, *o)], Stroke::new(1.2, cl)));
            }
        }
        // The layers with the top one full of colour.
        "filled_layer" => {
            for o in [4.0f32, 0.0] {
                p.add(Shape::line(vec![pt(-7.5, o), pt(0.0, o + 3.2), pt(7.5, o)], Stroke::new(1.2, a(col, 150))));
            }
            let top = vec![pt(0.0, -7.2), pt(7.5, -4.0), pt(0.0, -0.8), pt(-7.5, -4.0)];
            p.add(Shape::convex_polygon(top, col, Stroke::NONE));
        }
        "portrait" | "landscape" => {
            let size = if id == "portrait" { vec2(10.0, 14.0) } else { vec2(14.0, 10.0) };
            let page = Rect::from_center_size(c, size);
            p.rect_filled(page, 1.5, soft);
            p.rect_stroke(page, 1.5, st, StrokeKind::Inside);
        }
        "box" => {
            p.rect_filled(Rect::from_center_size(c, vec2(13.0, 10.0)), 0.0, a(col, 40));
            p.rect_stroke(Rect::from_center_size(c, vec2(13.0, 10.0)), 0.0, Stroke::new(1.3, col), StrokeKind::Inside);
        }
        "physics" => {
            p.add(Shape::line(
                (0..=14)
                    .map(|i| {
                        let t = i as f32 / 14.0;
                        pt(-7.0 + 14.0 * t, (t * 3.0 * PI).sin() * 4.5 * (1.0 - t * 0.5))
                    })
                    .collect(),
                st,
            ));
        }
        "grid" => {
            for k in [-4.0f32, 0.0, 4.0] {
                l((k, -7.0), (k, 7.0), thin);
                l((-7.0, k), (7.0, k), thin);
            }
        }
        "plus" => {
            l((0.0, -6.0), (0.0, 6.0), st);
            l((-6.0, 0.0), (6.0, 0.0), st);
        }
        "up" | "down" | "left" | "right" => {
            let k = |x: f32, y: f32| match id {
                "up" => (x, -y),
                "left" => (-y, x),
                "right" => (y, x),
                _ => (x, y),
            };
            p.add(Shape::line(
                vec![pt(k(-4.5, -2.2).0, k(-4.5, -2.2).1), pt(k(0.0, 2.6).0, k(0.0, 2.6).1), pt(k(4.5, -2.2).0, k(4.5, -2.2).1)],
                Stroke::new(1.7, col),
            ));
        }
        "close" => {
            l((-4.2, -4.2), (4.2, 4.2), Stroke::new(1.7, col));
            l((4.2, -4.2), (-4.2, 4.2), Stroke::new(1.7, col));
        }
        "minus" => {
            l((-6.0, 0.0), (6.0, 0.0), st);
        }
        "clip" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 6.0), pt(-7.0, 6.0)], thin));
            for k in 0..4 {
                let t = k as f32 / 4.0;
                let (x0, y0) = (-9.0 + 18.0 * t, 9.0 - 18.0 * t);
                l((x0, y0), (x0 + 2.6, y0 - 2.6), st);
            }
        }
        "measure" => {
            p.rect_stroke(Rect::from_min_size(pt(-8.0, -3.0), vec2(16.0, 6.0)), 1.0, st, StrokeKind::Inside);
            for k in 0..5 {
                let x = -6.0 + k as f32 * 3.0;
                l((x, -3.0), (x, if k % 2 == 0 { 0.5 } else { -0.8 }), thin);
            }
        }
        "poly" => {
            let q = [pt(-7.0, 5.0), pt(-5.0, -6.0), pt(3.0, -4.0), pt(7.0, 2.0), pt(1.0, 6.5)];
            p.add(Shape::closed_line(q.to_vec(), st));
            for v in q {
                p.circle_filled(v, 1.7, col);
            }
        }
        "ellipse" => {
            p.circle_stroke(pt(0.0, 0.0), 7.0, st);
            p.circle_filled(pt(0.0, 0.0), 1.2, col);
        }
        "sculpt" => {
            p.add(Shape::line(
                (0..=14)
                    .map(|i| {
                        let t = i as f32 / 14.0;
                        pt(-8.0 + 16.0 * t, 5.0 - (t * PI).sin().max(0.0).powf(1.6) * 9.0)
                    })
                    .collect(),
                st,
            ));
            l((-8.0, 6.0), (8.0, 6.0), thin);
        }
        "scatter" => {
            for (x, y, r) in
                [(-5.0f32, -4.0f32, 1.8f32), (3.0, -6.0, 1.4), (6.0, 1.0, 1.8), (-1.0, 2.0, 2.2), (-6.5, 5.0, 1.3), (3.5, 6.0, 1.3)]
            {
                p.circle_filled(pt(x, y), r, col);
            }
        }
        // A ferrule with separate hairs fanning out below it, for the brush's Bristles section.
        "entity" => {
            p.add(Shape::convex_polygon(vec![pt(0.0, -7.5), pt(7.0, 0.0), pt(0.0, 7.5), pt(-7.0, 0.0)], soft, st));
            p.circle_filled(c, 1.8, col);
        }
        "trigger" => {
            for (a0, b0) in [
                ((-7.0, -7.0), (-2.0, -7.0)),
                ((2.0, -7.0), (7.0, -7.0)),
                ((7.0, -7.0), (7.0, -2.0)),
                ((7.0, 2.0), (7.0, 7.0)),
                ((7.0, 7.0), (2.0, 7.0)),
                ((-2.0, 7.0), (-7.0, 7.0)),
                ((-7.0, 7.0), (-7.0, 2.0)),
                ((-7.0, -2.0), (-7.0, -7.0)),
            ] {
                l(a0, b0, st);
            }
            p.circle_filled(c, 2.0, col);
        }
        "decal" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 1.0, thin, StrokeKind::Inside);
            p.circle_filled(pt(-1.0, 1.0), 4.0, soft);
            p.circle_stroke(pt(-1.0, 1.0), 4.0, st);
            p.circle_filled(pt(4.0, -4.0), 1.4, col);
        }
        "docks" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(16.0, 14.0)), 1.5, st, StrokeKind::Inside);
            l((2.5, -6.5), (2.5, 6.5), st);
            l((2.5, 0.0), (7.5, 0.0), thin);
        }
        "dots" => {
            for x in [-5.0f32, 0.0, 5.0] {
                p.circle_filled(pt(x, 0.0), 1.5, col);
            }
        }
        "board" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(15.0, 14.0)), 1.5, st, StrokeKind::Inside);
            for (x, h) in [(-3.5f32, 7.0f32), (0.0, 4.0), (3.5, 6.0)] {
                l((x, -3.5), (x, -3.5 + h), st);
            }
        }
        "calendar" => {
            p.rect_stroke(Rect::from_min_max(pt(-7.0, -5.5), pt(7.0, 7.0)), 1.5, st, StrokeKind::Inside);
            l((-6.5, -1.5), (6.5, -1.5), thin);
            l((-3.5, -7.5), (-3.5, -4.0), st);
            l((3.5, -7.5), (3.5, -4.0), st);
            p.circle_filled(pt(3.0, 3.0), 1.4, col);
        }
        "roadmap" => {
            for (x0, x1, y) in [(-7.0f32, 0.0f32, -5.0f32), (-3.0, 4.5, 0.0), (1.5, 7.0, 5.0)] {
                l((x0, y), (x1, y), Stroke::new(2.6, col));
            }
        }
        "archive" => {
            p.rect_stroke(Rect::from_min_max(pt(-7.5, -6.5), pt(7.5, -2.5)), 1.0, st, StrokeKind::Inside);
            p.add(Shape::line(vec![pt(-6.0, -2.5), pt(-6.0, 6.5), pt(6.0, 6.5), pt(6.0, -2.5)], st));
            l((-2.0, 1.0), (2.0, 1.0), st);
        }
        "sort" => {
            for (x, y) in [(7.0f32, -5.0f32), (3.0, 0.0), (-1.0, 5.0)] {
                l((-7.0, y), (x, y), st);
            }
        }
        "menu" => {
            for y in [-4.5f32, 0.0, 4.5] {
                l((-6.5, y), (6.5, y), st);
            }
        }
        "wind" => {
            for (y, len) in [(-4.5f32, 12.0f32), (0.0, 15.0), (4.5, 10.0)] {
                p.add(Shape::line(
                    (0..=10)
                        .map(|i| {
                            let t = i as f32 / 10.0;
                            pt(-7.5 + len * t, y - (t * 5.0).sin() * 1.4)
                        })
                        .collect(),
                    st,
                ));
            }
            p.circle_filled(pt(6.0, -4.5), 1.1, col);
        }
        "camera" => {
            p.rect_stroke(Rect::from_center_size(pt(-1.5, 0.0), vec2(11.0, 9.0)), 1.5, st, StrokeKind::Inside);
            p.add(Shape::convex_polygon(vec![pt(4.5, -1.5), pt(8.5, -4.0), pt(8.5, 4.0), pt(4.5, 1.5)], soft, thin));
            p.circle_filled(pt(-1.5, 0.0), 1.7, col);
        }
        "camview" => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                p.add(Shape::line(vec![pt(sx * 7.5, sy * 3.0), pt(sx * 7.5, sy * 5.5), pt(sx * 4.5, sy * 5.5)], st));
            }
            p.circle_stroke(c, 2.0, thin);
        }
        "anchor" => {
            p.circle_stroke(pt(0.0, -5.0), 2.0, st);
            l((0.0, -3.0), (0.0, 6.0), st);
            l((-3.0, -0.5), (3.0, -0.5), thin);
            p.add(Shape::line(arc(0.0, 1.0, 6.0, 0.2, PI - 0.2), st));
        }
        "fxlayer" => {
            p.rect_stroke(Rect::from_min_size(pt(-8.0, -1.0), vec2(16.0, 7.5)), 1.0, thin, StrokeKind::Inside);
            p.add(Shape::convex_polygon(
                vec![
                    pt(0.0, -8.5),
                    pt(1.4, -4.4),
                    pt(5.5, -3.0),
                    pt(1.4, -1.6),
                    pt(0.0, 2.5),
                    pt(-1.4, -1.6),
                    pt(-5.5, -3.0),
                    pt(-1.4, -4.4),
                ],
                soft,
                st,
            ));
        }
        "ramp" => {
            for i in 0..4 {
                let strip = Rect::from_min_size(pt(-6.0 + i as f32 * 3.0, -6.0), pt(-3.0, 6.0) - pt(-6.0, -6.0));
                p.rect_filled(strip, 0.0, col.gamma_multiply(1.0 - i as f32 * 0.28));
            }
            p.rect_stroke(Rect::from_min_max(pt(-6.0, -6.0), pt(6.0, 6.0)), 0.0, thin, StrokeKind::Middle);
        }
        "blend" => {
            p.circle_filled(pt(-2.5, 0.0), 4.8, a(col, 110));
            p.circle_stroke(pt(2.5, 0.0), 4.8, thin);
        }
        "switch" => {
            p.add(Shape::closed_line(
                vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)],
                thin,
            ));
            for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() {
                if i == 1 {
                    p.circle_filled(pt(*x, 1.5), 1.9, col);
                } else {
                    p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150)));
                }
            }
        }
        "create" => {
            p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 2.0, thin, StrokeKind::Inside);
            l((0.0, -4.0), (0.0, 4.0), st);
            l((-4.0, 0.0), (4.0, 0.0), st);
        }
        "wire" => {
            p.add(Shape::closed_line(vec![pt(-7.0, -6.0), pt(7.0, -6.0), pt(7.0, 6.0), pt(-7.0, 6.0)], thin));
            l((-7.0, -6.0), (7.0, 6.0), thin);
            l((0.0, -6.0), (0.0, 6.0), thin);
            l((-7.0, 0.0), (7.0, 0.0), thin);
            for (x, y) in [(-7.0, -6.0), (7.0, 6.0), (0.0, 0.0)] {
                p.circle_filled(pt(x, y), 1.5, col);
            }
        }
        "pen" => {
            p.add(Shape::closed_line(vec![pt(-7.0, 7.0), pt(-6.0, 2.5), pt(3.0, -6.5), pt(6.5, -3.0), pt(-2.5, 6.0)], thin));
            l((0.5, -4.0), (4.0, -0.5), thin);
        }
        "nib" => {
            p.add(Shape::closed_line(vec![pt(0.0, 8.0), pt(-5.0, -0.5), pt(-3.0, -7.5), pt(3.0, -7.5), pt(5.0, -0.5)], thin));
            l((0.0, 8.0), (0.0, 1.0), thin);
            p.circle_filled(pt(0.0, -0.5), 1.5, col);
        }
        "eraser" => {
            p.add(Shape::closed_line(vec![pt(-8.0, 2.0), pt(0.0, -6.0), pt(7.0, 1.0), pt(1.0, 7.0), pt(-3.0, 7.0)], thin));
            l((-4.0, -2.0), (3.0, 5.0), thin);
            l((-3.0, 7.0), (8.0, 7.0), thin);
        }
        "bucket" => {
            p.add(Shape::closed_line(vec![pt(-6.0, -2.5), pt(5.0, -2.5), pt(3.5, 7.0), pt(-4.5, 7.0)], thin));
            p.add(Shape::line(vec![pt(-6.0, -2.5), pt(-0.5, -8.0), pt(5.0, -2.5)], thin));
            p.rect_filled(Rect::from_min_max(pt(-5.0, 2.0), pt(4.2, 6.5)), 0.0, soft);
        }
        // A head and shoulders filled in: a shape without its inside.
        "silhouette" => {
            p.circle_filled(pt(0.0, -3.5), 3.5, col);
            let mut shoulders = arc(0.0, 8.0, 7.0, PI, TAU);
            shoulders.push(pt(7.0, 8.0));
            p.add(Shape::convex_polygon(shoulders, col, Stroke::NONE));
        }
        // A circle from no colour to full, for the Saturation check.
        "saturation" => {
            p.add(Shape::convex_polygon(arc(0.0, 0.0, 7.0, -PI * 0.5, PI * 0.5), col, Stroke::NONE));
            p.circle_stroke(pt(0.0, 0.0), 7.0, st);
        }
        // Two colours that run into each other, for the Colour-blind check.
        "colour_blind" => {
            p.circle_filled(pt(-3.0, 0.0), 5.0, soft);
            p.circle_stroke(pt(-3.0, 0.0), 5.0, st);
            p.circle_stroke(pt(3.0, 0.0), 5.0, st);
        }
        // A rough zigzag over a flat patch, for Scribble flats.
        "scribble" => {
            p.rect_filled(Rect::from_min_max(pt(-6.5, -4.5), pt(6.5, 6.5)), 2.0, soft);
            p.add(Shape::line(vec![pt(-6.0, 2.5), pt(-3.0, -5.5), pt(-1.5, 4.5), pt(1.5, -4.5), pt(3.0, 4.0), pt(6.5, -6.0)], thin));
        }
        "sparkle" => {
            for (x, y, r) in [(-3.0f32, -2.0f32, 5.0f32), (4.5, 4.0, 3.0)] {
                p.add(Shape::convex_polygon(
                    vec![
                        pt(x, y - r),
                        pt(x + r * 0.28, y - r * 0.28),
                        pt(x + r, y),
                        pt(x + r * 0.28, y + r * 0.28),
                        pt(x, y + r),
                        pt(x - r * 0.28, y + r * 0.28),
                        pt(x - r, y),
                        pt(x - r * 0.28, y - r * 0.28),
                    ],
                    soft,
                    thin,
                ));
            }
        }
        // Quick access (Paint): a lightning bolt, quick to reach.
        "bolt" => {
            let pts = vec![pt(1.5, -7.0), pt(-4.5, 1.0), pt(-0.5, 1.0), pt(-1.5, 7.0), pt(4.5, -1.0), pt(0.5, -1.0)];
            p.add(Shape::closed_line(pts, Stroke::new(1.5, col)));
        }
        "check" => {
            p.add(Shape::line(vec![pt(-5.5, 0.5), pt(-1.5, 4.5), pt(6.0, -4.5)], Stroke::new(2.0, col)));
        }
        // Git chip states: nothing saved yet, files changed, needs a choice, waiting to sync.
        "dashed" => {
            for k in 0..8 {
                let a0 = k as f32 * TAU / 8.0;
                p.add(Shape::line(arc(0.0, 0.0, 6.0, a0, a0 + TAU / 16.0 * 1.2), thin));
            }
        }
        // A pen leaning over, with an arc for how far it leans (pen tilt, QA-0145).
        "tilt" => {
            l((-6.0, 6.0), (-5.0, 3.0), st);
            l((-6.0, 6.0), (-3.0, 5.0), st);
            l((-5.0, 3.0), (1.0, -3.0), st);
            l((-3.0, 5.0), (3.0, -1.0), st);
            l((1.0, -3.0), (3.0, -1.0), st);
            p.add(Shape::line(arc(-6.0, 6.0, 11.0, -PI * 0.5, -PI * 0.2), st));
        }
        "warning" => {
            p.add(Shape::closed_line(vec![pt(0.0, -6.5), pt(7.0, 5.5), pt(-7.0, 5.5)], st));
            l((0.0, -2.0), (0.0, 1.5), st);
            p.circle_filled(pt(0.0, 3.6), 0.9, col);
        }
        "sync" => {
            for half in [0.0, PI] {
                p.add(Shape::line(arc(0.0, 0.0, 5.4, half + 0.3, half + PI - 0.9), st));
                let e = pt(5.4 * (half + PI - 0.9).cos(), 5.4 * (half + PI - 0.9).sin());
                p.add(Shape::convex_polygon(vec![e + vec2(-2.4, -2.4), e + vec2(2.4, -2.4), e + vec2(0.0, 2.4)], col, Stroke::NONE));
            }
        }
        "gear" => {
            p.circle_stroke(c, 4.6, st);
            p.circle_stroke(c, 1.8, thin);
            for k in 0..8 {
                let ang = k as f32 * TAU / 8.0;
                let (cs, sn) = (ang.cos(), ang.sin());
                l((cs * 4.6, sn * 4.6), (cs * 7.2, sn * 7.2), Stroke::new(2.4, col));
            }
        }
        "user" => {
            p.circle_stroke(pt(0.0, -3.5), 3.2, st);
            p.add(Shape::line(arc(0.0, 8.5, 6.5, PI, TAU), st));
        }
        "team" => {
            p.circle_stroke(pt(-3.2, -3.0), 2.5, st);
            p.add(Shape::line(arc(-3.2, 6.0, 5.0, PI, TAU), st));
            p.circle_stroke(pt(4.0, -2.2), 2.1, thin);
            p.add(Shape::line(arc(4.0, 6.0, 4.0, PI * 1.05, TAU * 0.98), thin));
        }
        "help" => {
            p.circle_stroke(c, 7.0, st);
            p.text(c + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(crate::theme::text::SMALL), col);
        }
        "variable" | "function" => {
            let name = if id == "variable" { "x" } else { "f" };
            p.text(c, egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(crate::theme::text::SMALL), col);
            if id == "variable" {
                p.add(Shape::line(arc(0.0, 0.0, 6.6, PI - 0.7, PI + 0.7), thin));
                p.add(Shape::line(arc(0.0, 0.0, 6.6, -0.7, 0.7), thin));
            } else {
                l((-4.6, -5.0), (-4.6, 5.0), thin);
                l((4.6, -5.0), (4.6, 5.0), thin);
            }
        }
        // The steps of a conversation, with "variable" and "function" above.
        "flag" => {
            p.add(Shape::line(
                [(-4.0, 7.0), (-4.0, -6.5), (5.5, -6.5), (3.0, -3.0), (5.5, 0.5), (-4.0, 0.5)].map(|q| pt(q.0, q.1)).to_vec(),
                st,
            ));
        }
        "condition" => {
            p.add(Shape::convex_polygon(vec![pt(0.0, -8.0), pt(8.0, 0.0), pt(0.0, 8.0), pt(-8.0, 0.0)], soft, st));
            p.text(c, egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(crate::theme::text::SMALL), col);
        }
        "fork" => {
            l((-7.5, 0.0), (-2.5, 0.0), st);
            for up in [-1.0, 1.0] {
                p.add(Shape::line(vec![pt(-2.5, 0.0), pt(1.5, up * 4.5), pt(7.0, up * 4.5)], st));
                p.add(Shape::line(vec![pt(4.5, up * 4.5 - 2.5), pt(7.0, up * 4.5), pt(4.5, up * 4.5 + 2.5)], st));
            }
        }
        "jump" => {
            let mut way = arc(-1.0, 4.0, 6.0, PI, PI * 1.5);
            way.push(pt(7.0, -2.0));
            p.add(Shape::line(way, st));
            p.add(Shape::line(vec![pt(4.0, -5.0), pt(7.0, -2.0), pt(4.0, 1.0)], st));
        }
        "finish" => {
            p.circle_stroke(c, 7.0, st);
            p.rect_filled(Rect::from_center_size(c, vec2(6.0, 6.0)), 0.0, col);
        }
        "search" => {
            p.circle_stroke(pt(-1.5, -1.5), 4.6, st);
            l((1.8, 1.8), (6.5, 6.5), Stroke::new(1.8, col));
        }
        "git" => {
            for q in [(-4.0, -6.0), (-4.0, 6.0), (4.0, -1.0)] {
                p.circle_stroke(pt(q.0, q.1), 1.9, st);
            }
            l((-4.0, -4.1), (-4.0, 4.1), st);
            l((-4.0, 2.0), (4.0, -1.0 + 1.9), thin);
        }
        "star" => {
            let mut v: Vec<Pos2> = vec![];
            for k in 0..10 {
                let r = if k % 2 == 0 { 7.0 } else { 3.0 };
                let ang = -FRAC_PI_2 + k as f32 * PI / 5.0;
                v.push(pt(ang.cos() * r, ang.sin() * r));
            }
            p.add(Shape::convex_polygon(v, soft, st));
        }
        _ if icons::draw(p, id, c, col) || scene_icons::draw(p, id, c, col) => {}
        // The module icons are drawn larger than the rest, so they are brought down to the same box.
        _ => return scaled(p, c, 0.85, || icon(p, id, c, col)),
    }
    true
}
