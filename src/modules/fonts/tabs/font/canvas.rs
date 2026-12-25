//! The drawing area of the picked character: the guide lines, the width it takes, the ink, and the pointer.
use super::*;
use theme::size;

/// The part of the canvas the names of the guide lines may take: the guide letter starts after it.
const NAMES_PART: f32 = 0.2;
/// A dash of the two side lines, and the gap after it.
const SIDE_DASH: f32 = 4.0;

impl FontTab {
    pub(super) fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(area, Sense::click_and_drag());
        crate::wallpaper::solid(ui, area, crate::wallpaper::Solid::Canvas);
        let p = ui.painter_at(area);
        let ctx = ui.ctx().clone();
        let cell = vec2(CELL as f32, CELL as f32);
        let auto = self.cam.pan == egui::Vec2::ZERO && (self.cam.zoom - self.fit_k).abs() < 1e-3;
        if auto || self.cam.fit_pending {
            let side = (area.width().min(area.height()) - 28.0).max(120.0);
            self.cam.fit(area, cell, (area.width().min(area.height()) - side) / 2.0);
            self.fit_k = self.cam.zoom;
        }
        let panning = self.cam.input(ui, &resp, area);
        let rect = self.cam.content_rect(area, cell);
        let k = self.cam.zoom;
        // Ink stops at the edge of the drawing. It shows only to a pointer that is past it.
        if resp.contains_pointer() && ctx.pointer_latest_pos().is_some_and(|at| !rect.contains(at)) {
            p.rect_stroke(rect, 0.0, Stroke::new(1.0, theme::SEPARATOR), StrokeKind::Outside);
        }
        let d = &self.doc;
        let names = [
            format!("Ascender {}", d.asc),
            format!("Capital {}", d.cap),
            format!("Small letter {}", d.xh),
            "Baseline 0".to_string(),
            format!("Descender -{}", d.desc),
        ]
        .map(|name| p.layout_no_wrap(name, egui::FontId::proportional(theme::text::SMALL), theme::TEXT_MUTED.gamma_multiply(0.8)));
        // On a small canvas the names would run into the guide letter: only the lines stay, the panel has the numbers.
        let widest = names.iter().map(|name| name.size().x).fold(0.0, f32::max);
        let named = widest + size::GAP_M < rect.left() - area.left() + rect.width() * NAMES_PART;
        for (i, gy) in self.doc.guides().iter().enumerate() {
            let y = rect.top() + gy * k;
            if y < area.top() + 2.0 || y > area.bottom() - 2.0 {
                continue;
            }
            let col = if i == 3 { theme::ACCENT.gamma_multiply(0.55) } else { theme::TEXT_MUTED.gamma_multiply(0.38) };
            p.line_segment([pos2(area.left(), y), pos2(area.right(), y)], Stroke::new(1.0, col));
            if named {
                let name = names[i].clone();
                p.galley(pos2(area.left() + size::GAP_M, y - 2.0 - name.size().y), name, theme::TEXT_MUTED);
            }
        }
        let cap_px = (self.doc.cap as f32 / UNIT * k).max(8.0);
        if self.guide_letter {
            let size = cap_px / 0.727;
            p.text(
                pos2(rect.center().x, rect.top() + BASE * k + size * 0.24),
                egui::Align2::CENTER_BOTTOM,
                self.doc.label(self.sel),
                egui::FontId::proportional(size),
                theme::TEXT.gamma_multiply(0.07),
            );
        }
        if let Some(t) = self.thumbs.get(&self.sel) {
            let (lsb, adv) = self.doc.spacing(self.sel, t.ink);
            let x0 = rect.left() + (t.ink.0 as f32 - lsb / UNIT) * k;
            let x1 = x0 + adv / UNIT * k;
            for x in [x0, x1].into_iter().filter(|x| area.x_range().contains(*x)) {
                let line = [pos2(x, area.top()), pos2(x, area.bottom())];
                p.extend(egui::Shape::dashed_line(&line, Stroke::new(1.0, theme::INFO.gamma_multiply(0.6)), SIDE_DASH, SIDE_DASH));
            }
            let wide = p.layout_no_wrap(format!("{} wide", adv.round()), egui::FontId::proportional(theme::text::SMALL), theme::INFO);
            let after = x1 + size::GAP_M;
            // Without room beside the line at the right, before it.
            let x = if after + wide.size().x <= area.right() { after } else { x1 - size::GAP_M - wide.size().x };
            p.galley(pos2(x, area.top() + size::GAP_M), wide, theme::INFO);
        }
        if let Some(t) = &self.canvas {
            p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::TEXT);
        }
        if !self.doc.is_drawn(self.sel) && self.pen.is_none() {
            p.text(
                pos2(rect.center().x, rect.bottom() - 14.0),
                egui::Align2::CENTER_BOTTOM,
                "Draw the character here, sitting on the baseline",
                egui::FontId::proportional(theme::text::BODY),
                theme::TEXT_MUTED,
            );
        }

        let to_canvas = |q: Pos2| pos2((q.x - rect.left()) / k, (q.y - rect.top()) / k);
        let (pp, ps, down, moves, latest) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_pressed(egui::PointerButton::Secondary),
                i.pointer.primary_down() || i.pointer.secondary_down(),
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::PointerMoved(q) => Some(*q),
                        _ => None,
                    })
                    .collect::<Vec<Pos2>>(),
                i.pointer.latest_pos(),
            )
        });
        for e in crate::platform::tablet::merged(ctx.viewport_id(), &ctx.input(|i| i.events.clone())) {
            if let egui::Event::Touch { phase, force, .. } = e {
                self.pressure = crate::modules::pen_force(self.pressure, phase, force);
            }
        }
        let active = self.drawing_now();
        if (pp || ps) && resp.hovered() && !active && !panning {
            if let Some(q) = latest {
                self.press(to_canvas(q), ps);
            }
        } else if active && down {
            if self.moving.is_some() {
                if let Some(q) = latest {
                    self.move_to(to_canvas(q));
                }
            } else if moves.is_empty() {
                if let (Some(q), true) = (latest, self.steady > 0.0) {
                    self.stroke_to(to_canvas(q));
                }
            } else {
                for q in moves {
                    self.stroke_to(to_canvas(q));
                }
            }
            if self.steady > 0.0 && self.pen.is_some() {
                ctx.request_repaint();
            }
        }
        if active && !down {
            self.release();
        }
        if !down {
            self.pressure = None;
        }
        if resp.hovered() || active {
            if let Some(q) = latest {
                if rect.contains(q) {
                    match self.tool {
                        Tool::Fill | Tool::Move => {
                            ctx.set_cursor_icon(if self.tool == Tool::Move { egui::CursorIcon::Move } else { egui::CursorIcon::Crosshair })
                        }
                        _ => {
                            ctx.set_cursor_icon(egui::CursorIcon::None);
                            let r = (self.size * 0.5 * k).max(1.5);
                            p.circle_stroke(q, r, Stroke::new(1.0, theme::a(theme::SHADOW, 160)));
                            p.circle_stroke(q, r + 1.0, Stroke::new(1.0, theme::a(theme::TEXT, 170)));
                        }
                    }
                }
            }
        }
    }
}
