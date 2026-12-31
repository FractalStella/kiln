//! Paint's keyboard shortcuts and the canvas: view, pointer and tool input.
use super::*;
use crate::gfx::brush::settings::key;

/// How far, in points, an Alt + right press must move before it sizes the tip instead of picking a colour.
const SIZE_DRAG_SLOP: f32 = 3.0;

/// A canvas area smaller than this (in points) is the empty one from before the first frame.
const HAD_AREA: f32 = 1.0;
/// The least change of the canvas area's size that counts as a resize.
const AREA_CHANGED: f32 = 0.5;

/// The empty canvas's "Paste picture" button, by its place in the row.
pub(super) const START_PASTE: usize = 2;

impl Paint {
    /// Finishes the drag under way, if any, as its own undo step: an action that changes the picture comes after it.
    pub(super) fn finish_drag(&mut self, d: &mut Doc) {
        if self.drag.is_some() {
            self.pointer_up(d);
        }
    }
    /// The end of a press on the canvas: the drag is done.
    fn pointer_up(&mut self, d: &mut Doc) {
        self.end_draw(d);
        self.drag_button = None;
        self.tile_off = (0, 0);
        self.fine = None;
        self.rules.assist_track = None;
        self.shift_held = false;
        self.pen.pressure = None;
    }
    pub(super) fn handle_keys(&mut self, ui: &egui::Ui, doc: &mut Doc) {
        let ctx = ui.ctx();
        let (events, mods) = ctx.input(|i| (i.events.clone(), i.modifiers));
        let spring_key = self
            .spring
            .is_some()
            .then(|| crate::ui::keymap::keys(super::actions::TAB, super::actions::tool_action(self.tool)).map(|k| k.logical_key))
            .flatten();
        // A held momentary tool's key is let go of even while a text field has the keys, so the tool does not stick.
        if events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: false, .. } if Some(*key) == spring_key)) {
            if let Some((t, at, used)) = self.spring.take() {
                if used || at.elapsed() > SPRING {
                    self.tool = t;
                }
            }
        }
        if self.keys_were.field || ctx.text_edit_focused() {
            return;
        }
        let mut copied = false;
        let mut pasted = false;
        let inside = !self.board.inside.is_empty();
        for e in &events {
            // In a group the canvas is out of sight, and only Undo and Redo are left of its keys.
            let undoes = match e {
                egui::Event::Key { key: egui::Key::Z | egui::Key::Y, modifiers, .. } => modifiers.command,
                egui::Event::Key { key: egui::Key::ArrowLeft, modifiers, .. } => modifiers.alt,
                egui::Event::Key { key: egui::Key::BrowserBack | egui::Key::BrowserForward, .. } => true,
                _ => false,
            };
            if inside && !undoes {
                if matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)) {
                    self.status = super::inside::OUT_FIRST.into();
                }
                continue;
            }
            match e {
                // A pen's Back button arrives as Alt+Left, Browser Back or the mouse's Back button: it undoes (QA-0070);
                // Forward redoes. Only over the canvas, as elsewhere they belong to what is under the pointer.
                egui::Event::Key { key: egui::Key::BrowserBack, pressed: true, .. } if self.back_undoes => self.undo(doc),
                egui::Event::Key { key: egui::Key::BrowserForward, pressed: true, .. } if self.back_undoes => self.redo(doc),
                egui::Event::Key { key: egui::Key::ArrowLeft, pressed: true, modifiers, repeat: false, .. }
                    if modifiers.alt && !modifiers.command && !modifiers.shift && self.back_undoes =>
                {
                    self.undo(doc)
                }
                egui::Event::Copy => {
                    self.copy_or_layer(doc);
                    copied = true;
                }
                egui::Event::Cut => {
                    self.finish_drag(doc);
                    self.copy_sel(doc);
                    self.clear_sel(doc);
                    copied = true;
                }
                // A picture alone on the clipboard, such as Paint's own copy, comes as PasteImage with no text (QA-0293).
                egui::Event::Paste(_) | egui::Event::PasteImage(_) if !pasted => {
                    pasted = true;
                    self.finish_drag(doc);
                    self.paste(doc);
                }
                egui::Event::Key { key, pressed: true, modifiers, repeat, .. }
                    if !*repeat
                        || (modifiers.command && matches!(key, egui::Key::Z | egui::Key::Y))
                        || matches!(key, egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::ArrowUp | egui::Key::ArrowDown) =>
                {
                    use egui::Key as K;
                    if modifiers.command {
                        match key {
                            K::Z if modifiers.shift => self.redo(doc),
                            K::Z => self.undo(doc),
                            K::Y => self.redo(doc),
                            K::C if !modifiers.shift && !copied => self.copy_or_layer(doc),
                            K::X if !copied => {
                                self.finish_drag(doc);
                                self.copy_sel(doc);
                                self.clear_sel(doc);
                            }
                            _ => {}
                        }
                        continue;
                    }
                    match key {
                        // They closed or answered the open menu or drop-down.
                        K::Enter | K::Escape if self.keys_were.popup => {}
                        K::Escape if self.hold.is_some() => self.hold_cancel(),
                        K::Enter if self.pick.xform.is_some() => self.xform_commit(doc),
                        K::Escape if self.pick.xform.is_some() => self.xform_cancel(doc),
                        K::Enter if self.pick.crop.is_some() => self.crop_commit(doc),
                        K::Escape if self.pick.crop.is_some() => self.pick.crop = None,
                        K::Enter if !self.pick.outline.is_empty() => {
                            // A loop still being drawn is done as on release; what stays open after that is a polygon.
                            self.finish_drag(doc);
                            if !self.pick.outline.is_empty() {
                                self.poly_close(doc);
                            }
                        }
                        K::Escape if !self.pick.outline.is_empty() => self.pick.outline.clear(),
                        _ if !modifiers.alt && self.pick.xform.is_none() && self.lettering_key(doc, *key, modifiers.shift) => {}
                        // Alt+Backspace is Fill selection's, unless the user gave that other keys.
                        K::Backspace if self.pick.xform.is_some() || modifiers.alt => {}
                        K::Backspace => {
                            self.finish_drag(doc);
                            if !self.assist_remove_picked(doc) {
                                self.clear_sel(doc);
                            }
                        }
                        K::Escape => self.deselect(),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        let _ = mods;
    }

    /// Drops what waits for a tool that is no longer in use: a half-clicked polygon and a mirror line not yet drawn. A
    /// held momentary tool gives the tool back, so both wait for it.
    fn tool_upkeep(&mut self) {
        if self.spring.is_some() || self.drag.is_some() {
            return;
        }
        if self.tool != Tool::Lasso && !self.pick.outline.is_empty() {
            self.pick.outline.clear();
            self.pick.sel_base = None;
        }
        self.rules.sym_arm &= self.takes_symmetry();
    }

    /// In the 3x3 preview a selection started in any of the nine copies belongs to the middle one (QA-0072): the offset
    /// that moves the click into it. Other tools, and every tool without the preview, get none.
    pub(super) fn tile_origin(&self, doc: &Doc, x: i32, y: i32) -> (i32, i32) {
        if self.opts.tile && self.tool.selects() {
            (x.div_euclid(doc.buf.w) * doc.buf.w, y.div_euclid(doc.buf.h) * doc.buf.h)
        } else {
            (0, 0)
        }
    }
    fn stray(&self, pos: Pos2) -> bool {
        self.pen.pen_at.is_some_and(|(p, t)| t.elapsed().as_millis() < 400 && p.distance(pos) > 12.0)
    }
    fn shifted_fine(&self, pos: Pos2) -> (f32, f32) {
        let (fx, fy) = self.to_texel_f(pos);
        (fx - self.tile_off.0 as f32, fy - self.tile_off.1 as f32)
    }
    /// A mouse's Back button undoes and its Forward button redoes.
    pub(super) fn back_button(&mut self, d: &mut Doc, button: egui::PointerButton) {
        match button {
            egui::PointerButton::Extra1 => self.undo(d),
            egui::PointerButton::Extra2 => self.redo(d),
            _ => {}
        }
    }

    pub(super) fn canvas_ui(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) -> Option<usize> {
        let rect = ui.available_rect_before_wrap();
        let before = std::mem::replace(&mut self.view.canvas_rect, rect);
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        // The work area around the canvas shows Kiln's background like the rest of the window (QA-0127); the canvas
        // itself is cut out of it below.
        painter.rect_filled(rect, 0.0, crate::theme::back_fill());
        let Some(d) = doc.as_mut() else {
            // Ctrl+V starts a canvas from a copied picture, such as a screenshot, which comes as PasteImage with no text.
            let pasted = self.dialog.is_none()
                && !ui.ctx().text_edit_focused()
                && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))));
            let picked = crate::theme::empty_state(ui, rect, "Start a canvas", "", &["New canvas…", "Import", "Paste picture"]);
            return picked.or(pasted.then_some(START_PASTE));
        };
        if self.view.fit_pending {
            // A canvas picked in this frame is drawn from the next one on: fitting now would use the size of the old one.
            if self.canvases.cur == Some(d.id) {
                self.fit(d);
                self.view.fit_pending = false;
            }
        } else if before.width() > HAD_AREA && before.height() > HAD_AREA && (before.size() - rect.size()).abs().max_elem() > AREA_CHANGED {
            // A dock was resized, shown or hidden: the view fits again, or keeps the picture where it was in the middle.
            if self.view.fit_state == Some((self.view.pan, self.view.zoom)) && self.pick.xform.is_none() {
                self.fit(d);
            } else {
                self.view.pan += (rect.size() - before.size()) * 0.5;
            }
        }
        self.view.flip_w = self.view.flip_view.then_some(d.buf.w as f32);
        self.view.page_px = vec2(d.buf.w as f32, d.buf.h as f32);
        let ctx = ui.ctx().clone();
        let pointer = crate::ui::pointer::Pointer::of(&ctx);
        self.pace = pointer.speed;
        let own = |p: Pos2| ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id());
        // Also over what the board has on it (nodes, name tabs), which take the clicks.
        if resp.contains_pointer() {
            self.scroll_view(&ctx, pointer.pos);
        }
        self.back_undoes = resp.hovered() && self.dialog.is_none();
        crate::modules::set_back_is_undo(&ctx, self.back_undoes);
        let space = ctx.input(|i| i.key_down(egui::Key::Space)) && !ctx.text_edit_focused();
        let events = crate::platform::tablet::merged(ctx.viewport_id(), &ctx.input(|i| i.events.clone()));
        let free = self.dialog.is_none() && self.live.is_none() && !self.keys_were.field && !ctx.text_edit_focused();
        self.hold_resize(&ctx, pointer.pos, resp.hovered(), free);
        for e in events {
            // Nothing is painted or picked up while the key sizes the tip.
            if self.hold.is_some() && matches!(e, egui::Event::PointerButton { pressed: true, .. }) {
                continue;
            }
            let mods = ctx.input(|i| i.modifiers);
            let guide_ok = match &e {
                egui::Event::PointerButton { pos, pressed: true, .. } => {
                    rect.contains(*pos)
                        && own(*pos)
                        && !self.board_takes(*pos)
                        && !space
                        && self.pick.xform.is_none()
                        && self.live.is_none()
                }
                _ => true,
            };
            if guide_ok && (self.sym_event(&e, d) || self.assist_event(&e, d) || self.guide_event(&e, d)) {
                continue;
            }
            let inside = match &e {
                egui::Event::PointerButton { pos, .. } => rect.contains(*pos) && own(*pos) && !self.board_takes(*pos),
                _ => false,
            };
            if self.frames_event(&e, inside) {
                continue;
            }
            let used = self.xform_event(&e, d, inside, space, mods)
                || match &e {
                    egui::Event::PointerButton { pos, .. } => self.crop_event(&e, d, inside && !space && !self.stray(*pos), mods.shift),
                    egui::Event::PointerMoved(pos) if self.stray(*pos) => false,
                    _ => self.crop_event(&e, d, false, mods.shift),
                };
            let used = used
                || match &e {
                    egui::Event::PointerButton { pos, .. } => self.lettering_event(&e, d, inside && !space && !self.stray(*pos), mods),
                    egui::Event::PointerMoved(pos) if self.stray(*pos) => false,
                    _ => self.lettering_event(&e, d, false, mods),
                };
            if used {
                continue;
            }
            match e {
                egui::Event::PointerButton { pos, button, pressed: true, modifiers, .. }
                    if rect.contains(pos)
                        && own(pos)
                        && !self.board_takes(pos)
                        && !self.over_ruler(pos)
                        && self.drag.is_none()
                        && !matches!(button, egui::PointerButton::Extra1 | egui::PointerButton::Extra2)
                        && !self.stray(pos) =>
                {
                    let (x, y) = self.to_texel(pos);
                    self.tile_off = self.tile_origin(d, x, y);
                    let (x, y) = (x - self.tile_off.0, y - self.tile_off.1);
                    let ((x, y), fine) = self.snapped(d, (x, y), self.shifted_fine(pos), None);
                    self.fine = Some(fine);
                    self.shift_held = modifiers.shift;
                    let draws = button == egui::PointerButton::Primary && !space && self.pick.xform.is_none();
                    let boxes = draws && !modifiers.alt && self.tool != Tool::Rotate && self.band_starts(pos);
                    if draws && !boxes {
                        // Back to the canvas: what was picked on the board is let go.
                        self.board.sel.clear();
                    }
                    if boxes {
                        let more = |m: egui::Modifiers| m.shift || m.command;
                        let shift = more(modifiers) || ctx.input(|i| more(i.modifiers));
                        self.begin_band(pos, shift);
                    } else if space && modifiers.command && button == egui::PointerButton::Primary {
                        self.drag = Some(Drag::Zoom { anchor: pos, zoom0: self.view.zoom });
                    } else if ((space && modifiers.shift) || (self.tool == Tool::Rotate && !space))
                        && button == egui::PointerButton::Primary
                    {
                        let centre = self.view.canvas_rect.center();
                        let angle0 = (pos - centre).angle();
                        if let Some(s) = &mut self.spring {
                            s.2 = true;
                        }
                        self.drag = Some(Drag::Turn { centre, angle0, rot0: self.view.rot });
                    } else if button == egui::PointerButton::Middle || (space && button == egui::PointerButton::Primary) {
                        self.drag = Some(Drag::Pan { last: pos });
                    } else if button == egui::PointerButton::Secondary && modifiers.alt && self.pick.xform.is_none() && self.sizes_tip() {
                        let (size0, opacity0) = self.tip_now();
                        self.drag = Some(Drag::Size { start: pos, at: (x, y), size0, opacity0, moved: false });
                    } else if (button == egui::PointerButton::Primary
                        // A right-click off the paper of the artboards opens their menu (`board_menu`), and draws nothing.
                        || button == egui::PointerButton::Secondary && !(self.board.board_on && self.off_paper(pos)))
                        && self.pick.xform.is_none()
                    {
                        self.begin_draw(
                            d,
                            x,
                            y,
                            if button == egui::PointerButton::Secondary { 2 } else { 1 },
                            modifiers.alt,
                            modifiers.command,
                        );
                    }
                    self.drag_button = self.drag.is_some().then_some(button);
                }
                egui::Event::PointerButton {
                    button: button @ (egui::PointerButton::Extra1 | egui::PointerButton::Extra2),
                    pressed: true,
                    ..
                } if self.back_undoes => self.back_button(d, button),
                // Only the button that started the drag ends it.
                egui::Event::PointerButton { pos, button, pressed: false, .. }
                    if !self.stray(pos) && (self.drag.is_none() || self.drag_button.is_none_or(|b| b == button)) =>
                {
                    if let Some(Drag::Size { at, moved: false, .. }) = self.drag {
                        self.drag = None;
                        self.begin_draw(d, at.0, at.1, 2, true, false);
                    }
                    self.pointer_up(d);
                }
                egui::Event::PointerMoved(pos) if !self.stray(pos) => {
                    let (x, y) = self.to_texel(pos);
                    self.mouse = Some((x, y));
                    let (x, y) = (x - self.tile_off.0, y - self.tile_off.1);
                    let from = match &self.drag {
                        Some(Drag::Draw(dr)) => Some((dr.x0, dr.y0)),
                        _ => None,
                    };
                    let ((x, y), fine) = if from.is_some() {
                        self.snapped(d, (x, y), self.shifted_fine(pos), from)
                    } else {
                        ((x, y), self.shifted_fine(pos))
                    };
                    let ((x, y), fine) = if from.is_some() { self.assist_follow((x, y), fine) } else { ((x, y), fine) };
                    self.fine = Some(fine);
                    let shift = ctx.input(|i| i.modifiers.shift);
                    match &self.drag {
                        Some(Drag::Pan { last }) => {
                            // Step by step, so a turn, flip or zoom by key during the drag is kept.
                            self.view.pan += pos - *last;
                            self.drag = Some(Drag::Pan { last: pos });
                        }
                        Some(Drag::Zoom { anchor, zoom0 }) => {
                            let (anchor, goal) = (*anchor, *zoom0 * ((pos.x - anchor.x) * ZOOM_DRAG_RATE).exp());
                            self.zoom_at(anchor, goal / self.view.zoom);
                        }
                        Some(Drag::Turn { centre, angle0, rot0 }) => {
                            let (centre, angle0, rot0) = (*centre, *angle0, *rot0);
                            let mut rot = rot0 + (pos - centre).angle() - angle0;
                            if shift && self.tool == Tool::Rotate {
                                let step = ROTATE_STEP;
                                rot = (rot / step).round() * step;
                            }
                            self.turn_view_to(rot);
                        }
                        Some(Drag::Pick(b)) => {
                            let b = *b;
                            self.pick_at(d, x, y, b);
                        }
                        Some(Drag::Draw(_)) => self.follow_draw(d, x, y, shift),
                        Some(Drag::Scribble(_)) => self.scribble_follow(fine.into()),
                        Some(Drag::Folder { from, .. }) => {
                            let from = *from;
                            self.drag = Some(Drag::Folder { from, to: (x, y) });
                        }
                        Some(Drag::Size { start, size0, opacity0, moved, .. }) => {
                            let (start, size0, opacity0, moved) = (*start, *size0, *opacity0, *moved);
                            if moved || pos.distance(start) > SIZE_DRAG_SLOP {
                                if let Some(Drag::Size { moved, .. }) = &mut self.drag {
                                    *moved = true;
                                }
                                self.size_tip(size0, opacity0, pos - start);
                            }
                        }
                        None => {}
                    }
                }
                egui::Event::PointerGone => {
                    self.pen.pen_at = None;
                    self.mouse = None;
                    self.pen.pressure = None;
                }
                egui::Event::Touch { phase, force, pos, .. } => {
                    // A lift clears the pen's spot even when its end event carries no force, so the mouse is not
                    // held back after the pen leaves (QA-0153).
                    if matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel) {
                        self.pen.pen_at = None;
                    } else if force.is_some() {
                        self.pen.pen_at = Some((pos, std::time::Instant::now()));
                    }
                    self.pen.pressure = crate::modules::pen_force(self.pen.pressure, phase, force);
                }
                _ => {}
            }
        }
        self.show_drawn(d);
        // A release that never came (let go outside the window, or the window lost the focus) still ends the drag.
        // While the pen is down its system mouse copy can report stray button changes, so then only focus counts.
        let pen_down = self.pen.pen_at.is_some();
        if ctx.input(|i| !i.focused || (!pen_down && !i.pointer.any_down())) {
            self.finish_drag(d);
            self.rules.guide_drag = None;
            self.rules.assist_drag = None;
            self.rules.sym_drag = None;
        }
        self.tool_upkeep();
        // A resting pen's tiny moves never reach egui (ui::pointer), so the hover spot is read from the sample.
        if self.drag.is_none()
            && resp.hovered()
            && let Some(at) = pointer.pos.filter(|p| !self.stray(*p))
        {
            let (x, y) = self.to_texel(at);
            self.mouse = Some((x, y));
        }
        self.crop_upkeep(d, ctx.input(|i| i.focused) && (pen_down || ctx.input(|i| i.pointer.any_down())));
        self.hold_snap(d);
        if self.airbrush(d) {
            ctx.request_repaint();
        }
        if !resp.hovered() && self.drag.is_none() {
            self.mouse = None;
        }
        self.text_ui(&ctx, d);
        // A window over the canvas (New canvas, Import...) has the keys; Ctrl+Z must not undo a hidden canvas step.
        if self.dialog.is_none() && self.live.is_none() {
            self.handle_keys(ui, d);
        }
        if self.tool == Tool::Rotate && resp.double_clicked() {
            self.turn_view_to(0.0);
        }
        let mut own_cursor = false;
        let (_, shown) = self.shown_tool();
        if shown != self.cursor_tool {
            self.cursor_tool = shown;
            self.tool_flash = resp.hovered().then(std::time::Instant::now);
        }
        if resp.hovered() {
            let zooming = matches!(self.drag, Some(Drag::Zoom { .. })) || (space && ctx.input(|i| i.modifiers.command));
            let turning = matches!(self.drag, Some(Drag::Turn { .. })) || (self.tool == Tool::Rotate && !space && self.drag.is_none());
            ctx.set_cursor_icon(if zooming {
                egui::CursorIcon::ZoomIn
            } else if turning {
                egui::CursorIcon::Alias
            } else if space {
                egui::CursorIcon::Grab
            } else if matches!(self.drag, Some(Drag::Pan { .. })) {
                egui::CursorIcon::Grabbing
            } else {
                own_cursor = true;
                egui::CursorIcon::None
            });
        }
        self.xform_paint(d);
        self.board_draw(&painter, ctx.pixels_per_point());
        let (view, premul) = self.show_canvas(d);
        let ppp = ctx.pixels_per_point();
        let o = rect.min + self.view.pan + self.board_offset();
        // Only the canvas itself keeps its true colours; Kiln's background shows faintly around it (QA-0127).
        let page = vec2(d.buf.w as f32, d.buf.h as f32) * self.view.zoom;
        let around = if self.opts.tile { page } else { vec2(0.0, 0.0) };
        let reach = (page + around * 2.0) * 0.5;
        crate::wallpaper::exclude(
            ERect::from_center_size(o + page * 0.5, super::view::inscribed(reach, self.view.rot) * 2.0).intersect(rect),
        );
        let sel = self.pick.sel.unwrap_or(d.buf.full());
        let mut flags = if self.srgb_target { canvas::F_SRGB } else { 0 };
        if self.opts.tile {
            flags |= canvas::F_TILE;
        }
        if self.opts.grid {
            flags |= canvas::F_GRID;
        }
        if self.opts.hard_pixels {
            flags |= canvas::F_HARD;
        }
        if self.view.flip_view {
            flags |= canvas::F_FLIP_X;
        }
        if premul {
            flags |= canvas::F_PREMUL;
        }
        let u = U {
            canvas_origin: [o.x * ppp, o.y * ppp],
            zoom: self.view.zoom * ppp,
            ppp,
            tex_size: [d.buf.w as f32, d.buf.h as f32],
            flags,
            mode: 0,
            adj: [0.0; 4],
            sel: [sel.x as f32, sel.y as f32, sel.w as f32, sel.h as f32],
            m: [0.0; 4],
            p0: [0.0; 4],
            p1: [0.0; 4],
            glow_col: [0.0; 4],
            area: [0.0; 4],
            reps: [0.0; 4],
            turn: [self.view.rot.cos(), self.view.rot.sin(), 0.0, 0.0],
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, DrawCb { slot: 0, u, view }));
        self.frames_draw(&painter, d);
        let z = self.view.zoom;
        let w = d.buf.w as f32;
        let flip = self.view.flip_view;
        let (half, turn) = (self.half_page(), self.view.rot);
        let tp = |x: f32, y: f32| {
            let v = vec2((if flip { w - x } else { x }) * z, y * z) - half;
            let (s, c) = turn.sin_cos();
            o + half + vec2(v.x * c - v.y * s, v.x * s + v.y * c)
        };
        self.sym_draw(&painter, d, &tp);
        self.assist_draw(&painter, d, &tp);
        if !self.pick.outline.is_empty() {
            let line: Vec<Pos2> = self.pick.outline.iter().map(|p| tp(p.0, p.1)).collect();
            painter.add(egui::Shape::line(line.clone(), EStroke::new(2.0, crate::theme::BACKGROUND)));
            painter.add(egui::Shape::line(line, EStroke::new(1.0, crate::theme::TEXT)));
        }
        self.guides_draw(&painter, d, &tp);
        self.scribbles_draw(&painter, d);
        // Move on a folder: the canvas frame where its layers will land, shown until the release moves them (D19).
        if let Some(Drag::Folder { from, to }) = self.drag {
            let (dx, dy) = ((to.0 - from.0) as f32, (to.1 - from.1) as f32);
            let (w, h) = (d.buf.w as f32, d.buf.h as f32);
            let frame: Vec<Pos2> = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].iter().map(|(x, y)| tp(x + dx, y + dy)).collect();
            painter.add(egui::Shape::closed_line(frame.clone(), EStroke::new(2.0, crate::theme::BACKGROUND)));
            painter.add(egui::Shape::closed_line(frame, EStroke::new(1.0, crate::theme::ACCENT)));
        }
        self.xform_draw(&painter);
        self.crop_draw(&painter, d);
        self.letter_draw(&painter, &ctx, d);
        self.panel_draw(&painter);
        if let Some(s) = self.pick.sel {
            let (a, b) = (tp(s.x as f32, s.y as f32), tp((s.x + s.w) as f32, (s.y + s.h) as f32));
            // All four corners go through tp: with the view turned (QA-0143) the box is not upright on screen.
            let (c, e) = (tp((s.x + s.w) as f32, s.y as f32), tp(s.x as f32, (s.y + s.h) as f32));
            let mut pts = vec![a, c, b, e, a];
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
            // Marching ants: the dashes slide along the border (about 8 px a second) and the view repaints to keep them moving.
            let period = 9.0;
            let phase = (ctx.input(|i| i.time) * 8.0).rem_euclid(period as f64) as f32;
            painter.extend(egui::Shape::dashed_line_with_offset(&pts, EStroke::new(2.0, crate::theme::BACKGROUND), &[5.0], &[4.0], phase));
            painter.extend(egui::Shape::dashed_line_with_offset(&pts, EStroke::new(1.0, crate::theme::TEXT), &[5.0], &[4.0], phase + 4.5));
            // Only while the window has focus: an unfocused Paint keeps its ants still (the design rule for quiet animation).
            if ctx.input(|i| i.focused) {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        // Where the Clone stamp and Healing brush copy from: a ring with a cross, in the colour of the current tool (QA-0188).
        if let (true, Some((sx, sy))) = (resp.hovered() || matches!(self.drag, Some(Drag::Draw(_))), self.clone_marker()) {
            let (centre, r) =
                (tp(sx as f32 + 0.5, sy as f32 + 0.5), (self.tool_brush().vals.num(key::SIZE) * 0.5 * self.view.zoom).max(5.0));
            let col = crate::theme::ACCENT;
            for (w, c) in [(3.0, crate::theme::BACKGROUND), (1.4, col)] {
                painter.circle_stroke(centre, r, EStroke::new(w, c));
                painter.line_segment([centre - egui::vec2(r, 0.0) * 0.5, centre + egui::vec2(r, 0.0) * 0.5], EStroke::new(w, c));
                painter.line_segment([centre - egui::vec2(0.0, r) * 0.5, centre + egui::vec2(0.0, r) * 0.5], EStroke::new(w, c));
            }
        }
        // The brush outline stays while drawing (QA-0084) and while Alt + right drag resizes the tip, so the size is seen
        // changing; panning, zooming, turning and picking hide it. It follows the shared pointer sample: hover_pos is empty
        // while a pen or touch is down, which hid the outline mid-stroke.
        let shows_outline = matches!(self.drag, None | Some(Drag::Draw(_) | Drag::Scribble(_) | Drag::Size { .. }));
        if let (Some((mx, my)), true) = (self.mouse, shows_outline && self.hold.is_none()) {
            if (resp.hovered() || self.drag.is_some()) && !space {
                let round = if self.is_soft(self.tool) {
                    let vals = &self.tool_brush().vals;
                    // Only a pen that touches (or a stroke under way) sizes the outline by pressure; a hovering pen shows
                    // the brush at its full size, the one a hard press draws. The last reading is kept after a lift.
                    let touching = self.pen.pen_at.is_some() || self.drag.is_some();
                    let held = self.pen.pen_pressure.then(|| if touching { self.force() } else { 1.0 });
                    let factor = held.map_or(1.0, |p| crate::gfx::brush::engine::pressure_size_factor(vals.dynm(key::SIZE_DYN), p));
                    Some(vals.num(key::SIZE) * factor)
                } else if self.tool == Tool::Flats {
                    Some(self.tip_now().0)
                } else {
                    None
                };
                if let Some(size) = round {
                    if let Some(at) = pointer.pos {
                        let r = size * 0.5 * self.view.zoom;
                        if self.is_soft(self.tool) {
                            let edge = self.tip_edge(at, r);
                            painter.add(egui::Shape::closed_line(edge.clone(), EStroke::new(2.0, crate::theme::BACKGROUND)));
                            painter.add(egui::Shape::closed_line(edge, EStroke::new(1.0, crate::theme::TEXT)));
                        } else {
                            painter.circle_stroke(at, r + 1.0, EStroke::new(1.0, crate::theme::BACKGROUND));
                            painter.circle_stroke(at, r, EStroke::new(1.0, crate::theme::TEXT));
                        }
                    }
                } else {
                    let sz = if self.tool.kind() == ToolKind::Pixel { self.tool_tip().size } else { 1 };
                    let off = -((sz - 1) / 2);
                    let (x0, y0, x1, y1) = ((mx + off) as f32, (my + off) as f32, (mx + off + sz) as f32, (my + off + sz) as f32);
                    // Drawn as four turned corners, so the box stays square when the view is turned (QA-0143).
                    let box_pts = vec![tp(x0, y0), tp(x1, y0), tp(x1, y1), tp(x0, y1), tp(x0, y0)];
                    painter.add(egui::Shape::line(box_pts.clone(), EStroke::new(3.0, crate::theme::BACKGROUND)));
                    painter.add(egui::Shape::line(box_pts, EStroke::new(1.0, crate::theme::TEXT)));
                }
            }
        }
        if let (Some((mx, my)), true) =
            (self.mouse, resp.hovered() && (ctx.input(|i| i.modifiers.alt) && !self.tool.selects() || self.tool == Tool::Pick))
        {
            if let Some((sx, sy)) = self.sample_xy(d, mx, my) {
                crate::texgen::ui::loupe(
                    &painter,
                    ERect::from_center_size(tp(mx as f32 + 0.5, my as f32 + 0.5), egui::vec2(self.view.zoom, self.view.zoom)),
                    rect,
                    self.col.c1,
                    d.seen(sx, sy),
                );
            }
        }
        if let Some(h) = self.hold {
            let size = self.tip_now().0;
            cursor::size_ring(&painter, h.centre, size * self.view.zoom * 0.5, size, None);
        }
        if let Some(Drag::Size { start, moved: true, .. }) = self.drag {
            let (size, opacity) = self.tip_now();
            cursor::size_ring(&painter, start, size * self.view.zoom * 0.5, size, opacity);
        }
        if let (true, Some(at)) = (own_cursor, pointer.pos) {
            self.draw_cursor(&painter, &ctx, at);
        }
        if self.drag.is_some() || d.push_at.get().is_some() {
            ctx.request_repaint();
        }
        None
    }
}
