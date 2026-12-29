// The drawings of the icons are in crates/look/src/icon.rs, with their names; what is left here goes to controls/.
use super::*;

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
