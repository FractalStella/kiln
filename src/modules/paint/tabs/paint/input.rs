//! Paint's keyboard shortcuts and the canvas: view, pointer and tool input.
use super::*;

impl Paint {
    pub(super) fn handle_keys(&mut self, ui: &egui::Ui, doc: &mut Doc) {
        let ctx = ui.ctx();
        if ctx.text_edit_focused() {
            return;
        }
        let (events, mods) = ctx.input(|i| (i.events.clone(), i.modifiers));
        let mut copied = false;
        let picker_key = crate::ui::keymap::keys(super::actions::TAB, super::actions::tool_action(Tool::Pick)).map(|k| k.logical_key);
        for e in &events {
            match e {
                egui::Event::Key { key, pressed: false, .. } if Some(*key) == picker_key => {
                    if let Some((t, at, used)) = self.spring.take() {
                        if used || at.elapsed() > SPRING {
                            self.set_tool(t);
                        }
                    }
                }
                // A pen's Back button arrives as Alt+Left, Browser Back or the mouse's Back button: it undoes (QA-0070).
                egui::Event::Key { key: egui::Key::BrowserBack, pressed: true, .. } => self.undo(doc),
                egui::Event::Key { key: egui::Key::ArrowLeft, pressed: true, modifiers, repeat: false, .. }
                    if modifiers.alt && !modifiers.command && !modifiers.shift && self.back_undoes =>
                {
                    self.undo(doc)
                }
                egui::Event::Copy => {
                    self.copy_sel(doc);
                    copied = true;
                }
                egui::Event::Cut => {
                    self.copy_sel(doc);
                    self.clear_sel(doc);
                    copied = true;
                }
                egui::Event::Paste(_) => self.paste(doc),
                egui::Event::Key { key, pressed: true, modifiers, repeat, .. }
                    if !*repeat || (modifiers.command && matches!(key, egui::Key::Z | egui::Key::Y)) =>
                {
                    use egui::Key as K;
                    if modifiers.command {
                        match key {
                            K::Z if modifiers.shift => self.redo(doc),
                            K::Z => self.undo(doc),
                            K::Y => self.redo(doc),
                            K::C if !modifiers.shift && !copied => self.copy_sel(doc),
                            K::X if !copied => {
                                self.copy_sel(doc);
                                self.clear_sel(doc);
                            }
                            _ => {}
                        }
                        continue;
                    }
                    match key {
                        K::Backspace => self.clear_sel(doc),
                        K::Escape => {
                            self.deselect();
                            self.adj = [0.0; 4];
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        let _ = mods;
    }

    /// In the 3x3 preview a selection started in any of the nine copies belongs to the middle one (QA-0072): the offset
    /// that moves the click into it. Other tools, and every tool without the preview, get none.
    pub(super) fn tile_origin(&self, doc: &Doc, x: i32, y: i32) -> (i32, i32) {
        if self.opts.tile && matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand) {
            (x.div_euclid(doc.buf.w) * doc.buf.w, y.div_euclid(doc.buf.h) * doc.buf.h)
        } else {
            (0, 0)
        }
    }
    /// The pointer's angle about the canvas's middle, for Shift+Space turning.
    fn pointer_angle(&self, pos: Pos2) -> f32 {
        let at = self.screen_of(self.view_wh.x * 0.5, self.view_wh.y * 0.5);
        (pos.y - at.y).atan2(pos.x - at.x)
    }
    fn stray(&self, pos: Pos2) -> bool {
        self.pen_at.is_some_and(|(p, t)| t.elapsed().as_millis() < 400 && p.distance(pos) > 12.0)
    }
    fn shifted_fine(&self, pos: Pos2) -> (f32, f32) {
        let (fx, fy) = self.to_texel_f(pos);
        (fx - self.tile_off.0 as f32, fy - self.tile_off.1 as f32)
    }
    pub(super) fn canvas_ui(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) -> Option<usize> {
        let rect = ui.available_rect_before_wrap();
        self.canvas_rect = rect;
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, crate::theme::BACKGROUND);
        let Some(d) = doc.as_mut() else {
            return crate::theme::empty_state(ui, rect, "Start a canvas", "", &["New canvas…", "Import"]);
        };
        if self.fit_pending {
            self.fit(d);
            self.fit_pending = false;
        }
        self.view_wh = vec2(d.buf.w as f32, d.buf.h as f32);
        let ctx = ui.ctx().clone();
        let own = |p: Pos2| ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id());
        if resp.hovered() {
            let (scroll, zd, hp) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
            if let Some(p) = hp {
                if scroll != 0.0 {
                    self.zoom_at(p, (scroll * 0.004).exp());
                }
                if zd != 1.0 {
                    self.zoom_at(p, zd);
                }
            }
        }
        self.back_undoes = resp.hovered() && self.dialog.is_none();
        crate::modules::set_back_is_undo(&ctx, self.back_undoes);
        let space = ctx.input(|i| i.key_down(egui::Key::Space)) && !ctx.text_edit_focused();
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::PointerButton { pos, button, pressed: true, modifiers, .. }
                    if rect.contains(pos)
                        && own(pos)
                        && !self.over_header(pos)
                        && self.drag.is_none()
                        && button != egui::PointerButton::Extra1
                        && !self.stray(pos) =>
                {
                    let (x, y) = self.to_texel(pos);
                    self.tile_off = self.tile_origin(d, x, y);
                    let (x, y) = (x - self.tile_off.0, y - self.tile_off.1);
                    self.fine = Some(self.shifted_fine(pos));
                    self.shift_held = modifiers.shift;
                    if space && modifiers.command && button == egui::PointerButton::Primary {
                        self.drag = Some(Drag::Zoom { anchor: pos, zoom0: self.zoom });
                    } else if space && modifiers.shift && button == egui::PointerButton::Primary && !self.board_on {
                        self.drag = Some(Drag::Turn { from: self.pointer_angle(pos), turn0: self.view_turn });
                    } else if button == egui::PointerButton::Middle || (space && button == egui::PointerButton::Primary) {
                        self.drag = Some(Drag::Pan { start: pos, pan0: self.pan });
                    } else if button == egui::PointerButton::Primary || button == egui::PointerButton::Secondary {
                        if self.adj != [0.0; 4] {
                            self.adj = [0.0; 4];
                        }
                        self.begin_draw(
                            d,
                            x,
                            y,
                            if button == egui::PointerButton::Secondary { 2 } else { 1 },
                            modifiers.alt,
                            modifiers.command,
                        );
                    }
                }
                egui::Event::PointerButton { button: egui::PointerButton::Extra1, pressed: true, .. } if self.back_undoes => self.undo(d),
                egui::Event::PointerButton { pos, pressed: false, .. } if !self.stray(pos) => {
                    self.end_draw(d);
                    self.tile_off = (0, 0);
                    self.fine = None;
                    self.shift_held = false;
                    self.pressure = None;
                }
                egui::Event::PointerMoved(pos) if !self.stray(pos) => {
                    let (x, y) = self.to_texel(pos);
                    self.mouse = Some((x, y));
                    let (x, y) = (x - self.tile_off.0, y - self.tile_off.1);
                    self.fine = Some(self.shifted_fine(pos));
                    let shift = ctx.input(|i| i.modifiers.shift);
                    match &self.drag {
                        Some(Drag::Pan { start, pan0 }) => self.pan = *pan0 + (pos - *start),
                        Some(Drag::Zoom { anchor, zoom0 }) => {
                            let (anchor, goal) = (*anchor, *zoom0 * ((pos.x - anchor.x) * ZOOM_DRAG_RATE).exp());
                            self.zoom_at(anchor, goal / self.zoom);
                        }
                        Some(Drag::Turn { from, turn0 }) => {
                            let to = *turn0 + self.pointer_angle(pos) - *from;
                            self.turn_to(to);
                        }
                        Some(Drag::Pick(b)) => {
                            let b = *b;
                            self.pick_at(d, x, y, b);
                        }
                        Some(Drag::Draw(_)) => self.move_draw(d, x, y, shift),
                        None => {}
                    }
                }
                egui::Event::PointerGone => {
                    self.pen_at = None;
                    self.mouse = None;
                    self.pressure = None;
                }
                egui::Event::Touch { phase, force, pos, .. } => {
                    if force.is_some() {
                        self.pen_at = if matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel) {
                            None
                        } else {
                            Some((pos, std::time::Instant::now()))
                        };
                    }
                    self.pressure = crate::modules::pen_force(self.pressure, phase, force);
                    self.pen_seen |= force.is_some();
                }
                _ => {}
            }
        }
        if !resp.hovered() && self.drag.is_none() {
            self.mouse = None;
        }
        // A window over the canvas (New canvas, Import...) has the keys; Ctrl+Z must not undo a hidden canvas step.
        if self.dialog.is_none() {
            self.handle_keys(ui, d);
        }
        if resp.hovered() {
            let zooming = matches!(self.drag, Some(Drag::Zoom { .. })) || (space && ctx.input(|i| i.modifiers.command));
            let turning = matches!(self.drag, Some(Drag::Turn { .. })) || (space && ctx.input(|i| i.modifiers.shift));
            ctx.set_cursor_icon(if zooming {
                egui::CursorIcon::ZoomIn
            } else if turning {
                egui::CursorIcon::AllScroll
            } else if space {
                egui::CursorIcon::Grab
            } else if self.tool == Tool::Pick {
                egui::CursorIcon::Copy
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        self.board_draw(&painter, ctx.pixels_per_point());
        if d.refresh_view() {
            if let Some(view) = &mut d.view {
                d.gpu.sync(&self.gpu.device, &self.gpu.queue, view);
            }
        } else {
            d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
        }
        let ppp = ctx.pixels_per_point();
        let o = rect.min + self.pan + self.board_offset();
        // Only the canvas itself keeps its true colours; Kiln's background shows faintly around it (QA-0127).
        let k = if self.opts.tile { 1.0 } else { 0.0 };
        let (w, h) = (d.buf.w as f32, d.buf.h as f32);
        let corners = [(-k * w, -k * h), ((1.0 + k) * w, -k * h), ((1.0 + k) * w, (1.0 + k) * h), (-k * w, (1.0 + k) * h)];
        // Turned, this is the box around the turned page: the faint wallpaper also gives way in its corners.
        let page = ERect::from_points(&corners.map(|(x, y)| self.screen_of(x, y)));
        crate::wallpaper::exclude(page.intersect(rect));
        let sel = self.sel.unwrap_or(d.buf.full());
        let mut flags = if self.srgb_target { canvas::F_SRGB } else { 0 };
        if self.opts.tile {
            flags |= canvas::F_TILE;
        }
        if self.opts.grid {
            flags |= canvas::F_GRID;
        }
        if self.adj != [0.0; 4] {
            flags |= canvas::F_ADJ;
        }
        if self.flip_view {
            flags |= canvas::F_FLIP_X;
        }
        let u = U {
            canvas_origin: [o.x * ppp, o.y * ppp],
            zoom: self.zoom * ppp,
            ppp,
            tex_size: [d.buf.w as f32, d.buf.h as f32],
            flags,
            mode: 0,
            adj: self.adj,
            sel: [sel.x as f32, sel.y as f32, sel.w as f32, sel.h as f32],
            // The turned view (QA-0143): screen to unturned screen, about the canvas's middle in device pixels.
            m: [self.turn_now().cos(), self.turn_now().sin(), -self.turn_now().sin(), self.turn_now().cos()],
            p0: [(o.x + w * self.zoom * 0.5) * ppp, (o.y + h * self.zoom * 0.5) * ppp, 0.0, 0.0],
            p1: [0.0; 4],
            glow_col: [0.0; 4],
            area: [0.0; 4],
            reps: [0.0; 4],
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, DrawCb { slot: 0, u, view: d.gpu.view.clone() }));
        let tp = |x: f32, y: f32| self.screen_of(x, y);
        if self.opts.sym_x || self.opts.sym_y {
            let st = EStroke::new(1.0, crate::theme::INFO);
            if self.opts.sym_x {
                painter.extend(egui::Shape::dashed_line(&[tp(w / 2.0, -6.0 / self.zoom), tp(w / 2.0, h + 6.0 / self.zoom)], st, 4.0, 4.0));
            }
            if self.opts.sym_y {
                painter.extend(egui::Shape::dashed_line(&[tp(-6.0 / self.zoom, h / 2.0), tp(w + 6.0 / self.zoom, h / 2.0)], st, 4.0, 4.0));
            }
        }
        if !self.outline.is_empty() {
            let line: Vec<Pos2> = self.outline.iter().map(|p| tp(p.0, p.1)).collect();
            painter.add(egui::Shape::line(line.clone(), EStroke::new(2.0, crate::theme::BACKGROUND)));
            painter.add(egui::Shape::line(line, EStroke::new(1.0, crate::theme::TEXT)));
        }
        if let Some(s) = self.sel {
            let (x0, y0, x1, y1) = (s.x as f32, s.y as f32, (s.x + s.w) as f32, (s.y + s.h) as f32);
            let mut pts = vec![tp(x0, y0), tp(x1, y0), tp(x1, y1), tp(x0, y1), tp(x0, y0)];
            if let Some(shape) = self.active_shape() {
                if !shape.edges.is_empty() {
                    // A wand selection can have holes and several parts: its border is drawn line by line.
                    for (a, b) in shape.edges.iter() {
                        let line = [tp(s.x as f32 + a.0, s.y as f32 + a.1), tp(s.x as f32 + b.0, s.y as f32 + b.1)];
                        painter.line_segment(line, EStroke::new(2.0, crate::theme::BACKGROUND));
                        painter.line_segment(line, EStroke::new(1.0, crate::theme::TEXT));
                    }
                    pts.clear();
                } else {
                    pts = shape.outline.iter().map(|p| tp(s.x as f32 + p.0, s.y as f32 + p.1)).collect();
                    pts.extend(pts.first().copied());
                }
            }
            painter.extend(egui::Shape::dashed_line(&pts, EStroke::new(1.0, crate::theme::BACKGROUND), 5.0, 4.0));
            painter.extend(egui::Shape::dashed_line_with_offset(&pts, EStroke::new(1.0, crate::theme::TEXT), &[5.0], &[4.0], 4.5));
        }
        // The brush outline stays while drawing, so the eraser is still seen at work (QA-0084); panning and picking hide it.
        let drawing_or_idle = matches!(self.drag, None | Some(Drag::Draw(_)));
        if let (Some((mx, my)), true) = (self.mouse, drawing_or_idle) {
            if resp.hovered() && !space {
                // While the pen presses, the outline shows the size the pressure gives, not the full size (QA-0144).
                let pressed = matches!(self.drag, Some(Drag::Draw(_))).then(|| self.pressure.filter(|_| self.pen_pressure)).flatten();
                let round = if self.is_soft(self.tool) {
                    let vals = &self.opts.brush.vals;
                    let held = if self.pen_pressure { self.pressure } else { None };
                    let factor = held.map_or(1.0, |p| {
                        crate::gfx::brush::engine::pressure_size_factor(
                            crate::gfx::brush::settings::paint_app(vals),
                            vals.dynm("size_dyn"),
                            p,
                        )
                    });
                    Some(vals.num("size") * factor)
                } else if matches!(self.tool, Tool::Smudge | Tool::Blur) {
                    Some(self.opts.smear_size)
                } else {
                    None
                };
                if let Some(size) = round {
                    if let Some(at) = ctx.input(|i| i.pointer.hover_pos()) {
                        let r = size * 0.5 * self.zoom;
                        painter.circle_stroke(at, r + 1.0, EStroke::new(1.0, crate::theme::BACKGROUND));
                        painter.circle_stroke(at, r, EStroke::new(1.0, crate::theme::TEXT));
                    }
                } else {
                    let size = if pressed.is_some() { self.eff_opts().size } else { self.opts.size };
                    let sz = if is_brush(self.tool) { if self.tool == Tool::Spray { (size * 3).max(3) } else { size } } else { 1 };
                    let off = -((sz - 1) / 2);
                    let (x0, y0, x1, y1) = ((mx + off) as f32, (my + off) as f32, (mx + off + sz) as f32, (my + off + sz) as f32);
                    let square = vec![tp(x0, y0), tp(x1, y0), tp(x1, y1), tp(x0, y1)];
                    painter.add(egui::Shape::closed_line(square.clone(), EStroke::new(2.5, crate::theme::BACKGROUND)));
                    painter.add(egui::Shape::closed_line(square, EStroke::new(1.0, crate::theme::TEXT)));
                }
            }
        }
        if let (Some((mx, my)), true) = (self.mouse, resp.hovered() && (ctx.input(|i| i.modifiers.alt) || self.tool == Tool::Pick)) {
            if let Some((sx, sy)) = self.sample_xy(d, mx, my) {
                crate::texgen::ui::loupe(
                    &painter,
                    ERect::from_two_pos(tp(mx as f32, my as f32), tp(mx as f32 + 1.0, my as f32 + 1.0)),
                    rect,
                    self.c1,
                    d.stack.seen(&d.buf, sx, sy),
                );
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        }
        if self.drag.is_some() || d.push_at.get().is_some() {
            ctx.request_repaint();
        }
        None
    }
}
