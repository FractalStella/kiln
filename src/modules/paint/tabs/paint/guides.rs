//! Paint's rulers, guides and layout grid with snapping (QA-0186). The rulers are the shared canvas2d ones; guides
//! are kept per canvas in canvas pixels, a vertical guide by its x and a horizontal one by its y.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guides {
    pub v: Vec<f32>,
    pub h: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// A vertical line, placed by x, pulled out of the left ruler.
    V,
    /// A horizontal line, placed by y, pulled out of the top ruler.
    H,
}

impl Guides {
    pub fn list(&self, axis: Axis) -> &Vec<f32> {
        match axis {
            Axis::V => &self.v,
            Axis::H => &self.h,
        }
    }
    pub fn list_mut(&mut self, axis: Axis) -> &mut Vec<f32> {
        match axis {
            Axis::V => &mut self.v,
            Axis::H => &mut self.h,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.v.is_empty() && self.h.is_empty()
    }
    /// Keeps the guides on the picture after a canvas-wide step, on whole pixels.
    pub fn follow(&mut self, place: &super::layers::Remap) {
        let v: Vec<(f32, f32)> = self.v.iter().map(|x| place.at((*x, 0.0))).collect();
        let h: Vec<(f32, f32)> = self.h.iter().map(|y| place.at((0.0, *y))).collect();
        let (upright, flat) = if place.swaps_axes() { (h, v) } else { (v, h) };
        self.v = upright.into_iter().map(|p| p.0.round()).collect();
        self.h = flat.into_iter().map(|p| p.1.round()).collect();
    }
    /// The guide nearest to a canvas point within `reach` canvas pixels.
    pub fn hit(&self, p: (f32, f32), reach: f32) -> Option<(Axis, usize)> {
        let near = |axis: Axis, at: f32| {
            self.list(axis).iter().enumerate().map(move |(i, g)| ((g - at).abs(), axis, i)).filter(|(d, _, _)| *d <= reach)
        };
        near(Axis::V, p.0).chain(near(Axis::H, p.1)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, axis, i)| (axis, i))
    }
}

/// The widest bleed or safe margin that can be set, in millimetres.
pub const MOST_MM: f32 = 50.0;
/// How dark the bleed is shaded.
const BLEED_SHADE: u8 = 70;

/// Where the paper is cut and where the safe area ends on a canvas, each as [left, top, right, bottom] in pixels.
/// None where the lines would meet: the canvas is too small for that much.
pub fn page_lines(size: (f32, f32), dpi: u32, bleed_mm: f32, margin_mm: f32) -> [Option<[f32; 4]>; 2] {
    let px = |mm: f32| (mm.max(0.0) * super::new_texture::Unit::Mm.px_per(dpi)).round();
    let inside = |by: f32| (2.0 * by < size.0.min(size.1)).then(|| [by, by, size.0 - by, size.1 - by]);
    [inside(px(bleed_mm)), inside(px(bleed_mm) + px(margin_mm))]
}

/// The line nearest to `at` within `reach`.
pub fn snap_axis(at: f32, lines: impl IntoIterator<Item = f32>, reach: f32) -> Option<f32> {
    lines.into_iter().map(|l| ((l - at).abs(), l)).filter(|(d, _)| *d <= reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, l)| l)
}

/// Where a canvas point snaps on each axis: to a guide, a grid line (every `grid` pixels) or the canvas edge.
pub fn snap_point(p: (f32, f32), g: &Guides, grid: Option<f32>, size: (f32, f32), reach: f32) -> (Option<f32>, Option<f32>) {
    let lines = |at: f32, guides: &[f32], end: f32| {
        let mut l = guides.to_vec();
        l.extend([0.0, end]);
        if let Some(step) = grid.filter(|s| *s >= 1.0) {
            l.extend([(at / step).floor() * step, (at / step).ceil() * step]);
        }
        l
    };
    (snap_axis(p.0, lines(p.0, &g.v, size.0), reach), snap_axis(p.1, lines(p.1, &g.h, size.1), reach))
}

/// The pixel a snapped line stands for: the one after it, or the one before it when a drag from `from` ends there, so
/// a box drawn between two guides covers exactly the pixels between them.
pub fn pixel_of(line: f32, from: Option<i32>) -> i32 {
    let l = line.round() as i32;
    match from {
        Some(f) if l > f => l - 1,
        _ => l,
    }
}

impl Paint {
    fn guides_of(&self, doc: u32) -> Guides {
        self.rules.guides.get(&doc).cloned().unwrap_or_default()
    }
    fn page_lines_of(&self, doc: &Doc) -> [Option<[f32; 4]>; 2] {
        if !self.opts.page_guides {
            return [None, None];
        }
        page_lines((doc.buf.w as f32, doc.buf.h as f32), self.view.dpi, self.opts.bleed_mm, self.opts.margin_mm)
    }
    /// The bleed shaded, a solid line where the paper is cut and a dashed one round the safe area.
    fn page_draw(&self, painter: &egui::Painter, doc: &Doc, tp: &dyn Fn(f32, f32) -> Pos2) {
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let corners = |[l, t, r, b]: [f32; 4]| [tp(l, t), tp(r, t), tp(r, b), tp(l, b)];
        let [trim, safe] = self.page_lines_of(doc);
        let line = EStroke::new(crate::theme::BORDER_WIDTH, crate::theme::INFO);
        if let Some(trim) = trim {
            let (out, cut) = (corners([0.0, 0.0, w, h]), corners(trim));
            let shade = crate::theme::a(crate::theme::SHADOW, BLEED_SHADE);
            for i in 0..4 {
                let j = (i + 1) % 4;
                let strip = vec![out[i], out[j], cut[j], cut[i]];
                painter.add(egui::Shape::convex_polygon(strip, shade, EStroke::NONE));
            }
            painter.add(egui::Shape::closed_line(cut.to_vec(), line));
        }
        if let Some(safe) = safe {
            let mut ring = corners(safe).to_vec();
            ring.push(ring[0]);
            let dash = crate::theme::size::GAP_S;
            painter.extend(egui::Shape::dashed_line(&ring, line, dash, dash));
        }
    }

    /// The rulers this frame, when they are on and the view is upright: (top strip, left strip).
    pub(super) fn ruler_strips(&self) -> Option<(ERect, ERect)> {
        if !self.opts.rulers || self.view.rot != 0.0 {
            return None;
        }
        let r = self.view.canvas_rect;
        let s = crate::theme::size::RULER;
        Some((
            ERect::from_min_max(pos2(r.left() + s, r.top()), pos2(r.right(), r.top() + s)),
            ERect::from_min_max(pos2(r.left(), r.top() + s), pos2(r.left() + s, r.bottom())),
        ))
    }
    pub(super) fn over_ruler(&self, p: Pos2) -> bool {
        let s = crate::theme::size::RULER;
        self.ruler_strips().is_some() && (p.y < self.view.canvas_rect.top() + s || p.x < self.view.canvas_rect.left() + s)
    }
    /// The canvas point under the pointer after snapping, for the tools that snap: the pixel, and the exact point.
    pub(super) fn snapped(&self, doc: &Doc, at: (i32, i32), fine: (f32, f32), from: Option<(i32, i32)>) -> ((i32, i32), (f32, f32)) {
        let mut g = self.guides_of(doc.id);
        for r in self.page_lines_of(doc).into_iter().flatten() {
            g.v.extend([r[0], r[2]]);
            g.h.extend([r[1], r[3]]);
        }
        let grid = self.opts.layout_grid.then_some(self.opts.grid_step as f32);
        if !self.opts.snap || !self.tool.snaps() {
            return (at, fine);
        }
        let reach = crate::theme::size::SNAP_REACH / self.view.zoom.max(0.01);
        let (sx, sy) = snap_point(fine, &g, grid, (doc.buf.w as f32, doc.buf.h as f32), reach);
        let x = sx.map_or(at.0, |l| pixel_of(l, from.map(|f| f.0)));
        let y = sy.map_or(at.1, |l| pixel_of(l, from.map(|f| f.1)));
        ((x, y), (sx.unwrap_or(fine.0), sy.unwrap_or(fine.1)))
    }

    /// Rulers and the guide drag: a press on a ruler pulls out a new guide, the Move tool grabs a guide on the canvas,
    /// and a guide let go over a ruler or outside the canvas area is taken away. True when the event was used.
    pub(super) fn guide_event(&mut self, e: &egui::Event, doc: &Doc) -> bool {
        let rect = self.view.canvas_rect;
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if rect.contains(*pos) => {
                let s = crate::theme::size::RULER;
                let (x, y) = self.to_texel_f(*pos);
                let grab = if self.ruler_strips().is_some() && pos.y < rect.top() + s && pos.x >= rect.left() + s {
                    Some((Axis::H, None, y))
                } else if self.ruler_strips().is_some() && pos.x < rect.left() + s && pos.y >= rect.top() + s {
                    Some((Axis::V, None, x))
                } else if self.tool == Tool::Move && self.opts.show_guides && self.drag.is_none() {
                    let reach = crate::theme::size::SNAP_REACH / self.view.zoom.max(0.01);
                    self.rules.guides.get(&doc.id).and_then(|g| g.hit((x, y), reach)).map(|(a, i)| (a, Some(i), 0.0))
                } else {
                    None
                };
                let Some((axis, at, v)) = grab else { return false };
                self.edit_aid(doc.id, self.guides_aid(doc.id));
                let g = self.rules.guides.entry(doc.id).or_default();
                let i = at.unwrap_or_else(|| {
                    g.list_mut(axis).push(v.round());
                    g.list(axis).len() - 1
                });
                self.opts.show_guides = true;
                self.rules.guide_drag = Some((axis, i));
                true
            }
            egui::Event::PointerMoved(pos) if self.rules.guide_drag.is_some() => {
                let Some((axis, i)) = self.rules.guide_drag else { return false };
                let (x, y) = self.to_texel_f(*pos);
                let v = match axis {
                    Axis::V => x,
                    Axis::H => y,
                };
                if let Some(g) = self.rules.guides.get_mut(&doc.id).and_then(|g| g.list_mut(axis).get_mut(i)) {
                    *g = v.round();
                }
                true
            }
            egui::Event::PointerButton { pos, pressed: false, .. } if self.rules.guide_drag.is_some() => {
                let Some((axis, i)) = self.rules.guide_drag.take() else { return false };
                if (!rect.contains(*pos) || self.over_ruler(*pos))
                    && let Some(list) = self.rules.guides.get_mut(&doc.id).map(|g| g.list_mut(axis))
                    && i < list.len()
                {
                    list.remove(i);
                    self.note("Guide taken away");
                }
                true
            }
            _ => false,
        }
    }

    /// The layout grid, the guides and the rulers over the canvas; `tp` maps a canvas point to the screen.
    pub(super) fn guides_draw(&self, painter: &egui::Painter, doc: &Doc, tp: &dyn Fn(f32, f32) -> Pos2) {
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        if self.opts.layout_grid {
            let step = self.opts.grid_step.max(1) as f32;
            if step * self.view.zoom >= GRID_MIN_GAP {
                let [r, g, b, a] = self.opts.grid_colour;
                let st = EStroke::new(1.0, Color32::from_rgba_unmultiplied(r, g, b, a));
                let mut x = step;
                while x < w {
                    painter.line_segment([tp(x, 0.0), tp(x, h)], st);
                    x += step;
                }
                let mut y = step;
                while y < h {
                    painter.line_segment([tp(0.0, y), tp(w, y)], st);
                    y += step;
                }
            }
        }
        self.page_draw(painter, doc, tp);
        let g = self.guides_of(doc.id);
        if self.opts.show_guides {
            let far = (w.max(h) + self.view.canvas_rect.size().max_elem() / self.view.zoom.max(0.01)) * 2.0;
            let st = EStroke::new(1.0, crate::theme::INFO);
            let mut clip = painter.clone();
            clip.set_clip_rect(self.view.canvas_rect);
            for &x in &g.v {
                clip.line_segment([tp(x, -far), tp(x, far)], st);
            }
            for &y in &g.h {
                clip.line_segment([tp(-far, y), tp(far, y)], st);
            }
        }
        let Some((top, left)) = self.ruler_strips() else { return };
        let o = tp(0.0, 0.0);
        let (one_x, one_y) = (tp(1.0, 0.0).x - o.x, tp(0.0, 1.0).y - o.y);
        crate::ui::canvas2d::ruler_h_at(painter, top, o.x, one_x, crate::theme::TEXT_MUTED);
        crate::ui::canvas2d::ruler_v_at(painter, left, o.y, one_y, crate::theme::TEXT_MUTED);
        let corner = ERect::from_min_size(self.view.canvas_rect.min, egui::Vec2::splat(crate::theme::size::RULER));
        painter.rect_filled(corner, 0.0, crate::theme::a(crate::theme::SHADOW, 120));
        if self.opts.show_guides {
            let mark = crate::theme::size::GAP_S;
            for &x in &g.v {
                let sx = tp(x, 0.0).x;
                if top.x_range().contains(sx) {
                    painter.line_segment([pos2(sx, top.top()), pos2(sx, top.bottom())], EStroke::new(mark * 0.5, crate::theme::INFO));
                }
            }
            for &y in &g.h {
                let sy = tp(0.0, y).y;
                if left.y_range().contains(sy) {
                    painter.line_segment([pos2(left.left(), sy), pos2(left.right(), sy)], EStroke::new(mark * 0.5, crate::theme::INFO));
                }
            }
        }
    }

    /// The View menu: rulers, guides, the layout grid and snapping, and the pixel grid.
    pub(super) fn view_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        crate::ui::menu::named(ui, "eye", "View", |ui| {
            let check = |ui: &mut egui::Ui, on: &mut bool, label: &str, tip: &str| {
                crate::ui::menu::check(ui, on, label).on_hover_text(tip);
            };
            use super::actions::{GRID, GUIDES, HARD_PIXELS, LAYOUT_GRID, PAGE_GUIDES, RULERS, SNAP, menu_label};
            let rulers_tip = "Rulers along the top and left; drag from one to pull out a guide";
            check(ui, &mut self.opts.rulers, &menu_label(&RULERS), rulers_tip);
            let guides_tip = "Show the guides. With Move, drag a guide to move it, or onto a ruler to take it away";
            check(ui, &mut self.opts.show_guides, &menu_label(&GUIDES), guides_tip);
            check(ui, &mut self.opts.layout_grid, &menu_label(&LAYOUT_GRID), "Lines every so many pixels, to lay out and snap to");
            let snap_tip =
                "Selections, shapes, lines, gradients and text snap to guides, the layout grid, page guides and the canvas edges";
            check(ui, &mut self.opts.snap, &menu_label(&SNAP), snap_tip);
            let page_tip = "For printing: the bleed shaded, the cut line and the safe area. Sizes are in Paint settings";
            check(ui, &mut self.opts.page_guides, &menu_label(&PAGE_GUIDES), page_tip);
            check(ui, &mut self.opts.grid, &menu_label(&GRID), "A line round every pixel, from 2x zoom");
            check(
                ui,
                &mut self.opts.hard_pixels,
                &menu_label(&HARD_PIXELS),
                "Show every pixel as a hard square at any zoom, for pixel art",
            );
            self.assist_menu(ui, d);
            ui.separator();
            let has = self.rules.guides.get(&d.id).is_some_and(|g| !g.is_empty());
            if crate::theme::enabled_group(ui, has, "There are no guides on this canvas", |ui| {
                crate::ui::menu::item(ui, "clear", "Clear guides").on_hover_text("Take every guide off this canvas")
            })
            .inner
            .clicked()
            {
                self.edit_aid(d.id, self.guides_aid(d.id));
                self.rules.guides.remove(&d.id);
                ui.close();
            }
            self.view_more(ui);
        });
    }
}

/// The layout grid is hidden when its lines would be closer than this on screen.
const GRID_MIN_GAP: f32 = 4.0;

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/guides/tests.rs"]
mod tests;
