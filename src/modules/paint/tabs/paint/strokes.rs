//! Pointer drawing: press, drag and release of the paint tools, soft strokes, hold-to-snap and lasso points.
use super::*;
use crate::gfx::brush::settings::key;

/// A brush value in percent that means all of it: Stabilizer holds the pen point still, Opacity paints the whole colour.
pub(super) const BRUSH_FULL: f32 = 100.0;

impl Paint {
    /// Where the lasso's pen point goes for the pointer at `at`: with Lasso fill on, the brush's Stabilizer value holds it
    /// back (it covers `1 - steady` of the way to the pointer each move), as a brush stroke's stabiliser does; otherwise
    /// it is the pointer itself.
    fn lasso_follow(&self, at: (f32, f32)) -> (f32, f32) {
        let steady = if self.opts.lasso_fill { self.kit.brush().vals.num(key::STABILIZE) / BRUSH_FULL } else { 0.0 };
        match self.pick.outline.last() {
            Some(last) if steady > 0.0 => (last.0 + (at.0 - last.0) * (1.0 - steady), last.1 + (at.1 - last.1) * (1.0 - steady)),
            _ => at,
        }
    }

    /// A wiggly brush (its Wiggle setting) paints on a layer that shakes: one is made when the current layer does not.
    fn wiggle_begin(&mut self, doc: &mut Doc) {
        if self.tool == Tool::Eraser || !self.is_soft(self.tool) || !self.lays_colour() || doc.stack.editing_mask() {
            return;
        }
        let vals = &self.kit.brush_for(self.tool).vals;
        let (amount, size) = (vals.num(key::WIGGLE).round() as u32, vals.num(key::WIGGLE_SIZE).round() as u32);
        if amount == 0 {
            return;
        }
        if doc.stack.wiggle_layer(&mut doc.buf, layers::Wiggle { on: true, amount, size }) {
            let name = &doc.stack.list[doc.stack.active].name;
            self.note(match self.wiggle_still(doc) {
                Some(why) => format!("{name} is a wiggly layer. {why}"),
                None => format!("Everything on {name} wiggles"),
            });
        }
    }
    pub(super) fn begin_draw(&mut self, doc: &mut Doc, x: i32, y: i32, button: u8, alt: bool, ctrl: bool) {
        if !self.adjust_yield(doc) {
            return;
        }
        // Any drag may move or change the selection; it is one step, filed once the drag ends (no step if unchanged).
        self.sel_edit();
        // The Rotate tool turns the view (input.rs); a press it does not take, such as the right button, paints nothing.
        if self.tool.kind() == ToolKind::View {
            return;
        }
        let selecting = self.tool.selects();
        // On the selection tools Alt takes away from the selection, as in other painting apps; elsewhere it picks a colour.
        if (alt && !selecting) || self.tool == Tool::Pick {
            self.pick_at(doc, x, y, button);
            self.drag = Some(Drag::Pick(button));
            if let Some(s) = &mut self.spring {
                s.2 = true;
            }
            return;
        }
        // The Text and Panels tools take their presses themselves (`letters`).
        if self.tool.kind() == ToolKind::Text {
            return;
        }
        if self.tool == Tool::Flats {
            let at = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
            return self.scribble_begin(doc, at.into(), button);
        }
        let (x, y) = self.assist_begin(doc, x, y);
        // Ctrl+click picks where to copy from (Alt stays the picker); it changes no pixels, so any layer will do.
        let copies = self.paints().copies();
        if copies && ctrl {
            self.clone_src = Some((x, y));
            self.clone_off = None;
            self.note(format!("Copying from {x}, {y}"));
            return;
        }
        // Auto-select: Move takes the layer under the pointer first, as painting apps do. A selection keeps the
        // current layer, since the move carries what is selected on it.
        if self.tool == Tool::Move
            && self.opts.move_auto
            && self.pick.sel.is_none()
            && let Some(k) = doc.stack.painted_at(&doc.buf, x, y)
            && k != doc.stack.active
        {
            doc.stack.switch(&mut doc.buf, k);
        }
        if !doc.stack.list[doc.stack.active].shown && !self.tool.selects() {
            self.status = "This layer is hidden: show it to draw on it".into();
            return;
        }
        if self.tool == Tool::Move
            && self.pick.sel.is_none()
            && doc.stack.list[doc.stack.active].folder
            && !doc.stack.editing_mask()
            && !doc.stack.hidden_by_folder(doc.stack.active)
        {
            let block = doc.stack.block(doc.stack.active);
            if block.clone().any(|j| doc.stack.list[j].lock_pos || doc.stack.list[j].lock_pixels) {
                self.status = "A layer in this folder is locked: unlock it in the Layers panel to move the folder".into();
            } else {
                self.drag = Some(Drag::Folder { from: (x, y), to: (x, y) });
            }
            return;
        }
        let edit = if self.tool == Tool::Move { layers::Edit::Transform } else { layers::Edit::Paint };
        if !self.tool.selects() && self.refuse(doc, edit) {
            return;
        }
        if self.tool == Tool::Move && self.refuse_part(doc) {
            return;
        }
        if copies && self.clone_src.is_none() {
            self.status = "Ctrl+click on the canvas first, to set where to copy from".into();
            return;
        }
        // After every refusal, so a press that paints nothing makes no layer.
        self.wiggle_begin(doc);
        let (a, o) = if button == 2 { (self.paint_colour(2), self.paint_colour(1)) } else { (self.paint_colour(1), self.paint_colour(2)) };
        let tool = self.tool;
        // A polygon being clicked out keeps the mode and the selection its first corner started with.
        let next_corner = tool == Tool::Lasso && self.opts.lasso_poly && !self.pick.outline.is_empty();
        if !next_corner {
            self.pick.cur_mode = match (selecting, self.shift_held, alt) {
                (false, ..) => lasso::SelMode::Replace,
                (_, true, true) => lasso::SelMode::Intersect,
                (_, true, false) => lasso::SelMode::Add,
                (_, false, true) => lasso::SelMode::Subtract,
                _ => self.pick.sel_mode,
            };
            self.pick.sel_base = (self.pick.cur_mode != lasso::SelMode::Replace && !(tool.selects() && tool.spec().click))
                .then(|| self.pick.sel.map(|r| (r, self.active_shape())))
                .flatten();
        }
        if !((tool.selects() && !tool.spec().click) || tool.kind() == ToolKind::Move) {
            self.pick.float = None;
        }
        doc.buf.guard = self.guard_for_tool();
        // The eraser takes paint away on an alpha-locked layer too (QA-0274).
        doc.buf.lock_alpha = doc.stack.keeps_alpha() && tool != Tool::Eraser && !(tool.selects() || tool.kind() == ToolKind::Move);
        doc.stack.lend_colours(&mut doc.buf);
        // An indexed canvas shows its own colour from the first dab, not only once the stroke ends.
        let (a, o) = doc.buf.colours.as_ref().map_or((a, o), |l| (l.nearest(a), l.nearest(o)));
        doc.buf.begin();
        if doc.buf.colours.is_some() {
            doc.buf.inks = [a, o].iter().map(|c| [c[0], c[1], c[2]]).collect();
        }
        let lays_colour = self.lays_colour() || (tool == Tool::Lasso && self.opts.lasso_fill);
        if a[3] != 0 && lays_colour {
            self.push_recent(if button == 2 { self.col.c2 } else { self.col.c1 });
        }
        let at = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let eo = self.opts.clone();
        let brush = self.kit.brush_for(tool).clone();
        let size = self.kit.tip(tool).size;
        let tip = tool_kit::Tip { size: pressed(size, self.size_pressure()), ..self.kit.tip(tool) };
        let mut d = Draw {
            soft: vec![],
            from: at,
            raw: at,
            tool,
            x0: x,
            y0: y,
            lx: if tool == Tool::Gradient { i32::MIN } else { x },
            ly: y,
            a,
            o,
            new_sel: false,
            mv: None,
            mv_to: None,
            filled: 0,
            path: vec![at],
            rest_at: at,
            rest_since: std::time::Instant::now(),
            snapped: false,
            eo: eo.clone(),
            brush: brush.clone(),
            tip,
            size,
            sel_from: None,
        };
        let sel = self.pick.sel;
        // A locked layer's pixels can't be carried away: a Ctrl+drag inside its selection moves only the outline.
        let pinned = doc.stack.list[doc.stack.active].lock_pixels || doc.stack.list[doc.stack.active].lock_pos;
        {
            let mut c = Ctx { o: &eo, sym: sym_of(doc), sel, tip, space: doc.stack.blend };
            match tool {
                // Inside a selection the lasso carries it like the rectangle does; anywhere else it starts a new one.
                Tool::Lasso if self.opts.lasso_poly && !self.pick.outline.is_empty() => self.poly_point(doc, at),
                Tool::Lasso => {
                    let filling = self.opts.lasso_fill;
                    if !filling && self.inside_selection(x, y) && self.pick.cur_mode == lasso::SelMode::Replace {
                        d.sel_from = self.carry_outline(doc, ctrl, pinned, &mut d.mv);
                    } else {
                        if self.pick.cur_mode == lasso::SelMode::Replace && !filling {
                            self.deselect();
                        }
                        self.pick.outline = vec![at];
                    }
                }
                Tool::Select => {
                    if self.inside_selection(x, y) && self.pick.cur_mode == lasso::SelMode::Replace {
                        d.sel_from = self.carry_outline(doc, ctrl, pinned, &mut d.mv);
                    } else {
                        self.pick.sel = None;
                        self.pick.shape = None;
                        d.new_sel = true;
                    }
                }
                Tool::Fill => {
                    // A reference layer (not the current one) is the picture the fill finds its region in.
                    // Both read in place, not copied (B4): every layer from the kept all-layers picture.
                    let reference = doc.stack.reference_at();
                    let all = reference.is_none() && eo.fill_all && doc.refresh_view();
                    let seen = match reference {
                        Some(k) => doc.stack.list[k].buf.as_ref().map(|b| &b.px[..]),
                        None if all => doc.view.as_ref().map(|v| &v.px[..]),
                        None => None,
                    };
                    flood_seen(&mut doc.buf, seen, &c, x, y, a);
                }
                Tool::Move => {
                    // What of a linked layer is off the canvas is still there: it does not come in on the other side.
                    d.eo.wrap &= doc.stack.linked_here().is_none();
                    d.mv = Some(self.carry(doc, ctrl));
                }
                Tool::Wand | Tool::ColourRange => {
                    // The wand finds the touching area on the layer or the whole picture; Colour range the colour
                    // wherever it is, on the picture its options name (QA-0259).
                    let range = tool == Tool::ColourRange;
                    let from = match (range, eo.wand_all) {
                        (true, _) => eo.range_from,
                        (false, true) => Sample::Picture,
                        (false, false) => Sample::Layer,
                    };
                    let (w, h) = (doc.buf.w, doc.buf.h);
                    let picked = self.picked(doc);
                    let src = doc.sampled(from, &picked);
                    let spans = if !range {
                        super::fill::region(&src, w, h, x, y, eo.tol, None, eo.fill_gap, 0)
                    } else {
                        ops::colour_spans(&src, w, h, x, y, eo.tol)
                    };
                    let new = lasso::Shape::from_spans(&spans);
                    let base = if self.pick.cur_mode == lasso::SelMode::Replace { None } else { self.base_shape() };
                    self.pick.shape = match (base, new) {
                        (Some(b), Some(n)) => lasso::Shape::combine(&b, &n, self.pick.cur_mode),
                        (Some(b), None) => Some(b),
                        (None, n) => n,
                    };
                    self.pick.sel = self.pick.shape.as_ref().map(|s| s.area);
                }
                t if self.is_soft(t) => {
                    // Clone and Heal copy from the source the last Ctrl+click set; an aligned source keeps the
                    // distance the first stroke found.
                    if let (true, Some(src)) = (copies, self.clone_src)
                        && (!eo.clone_aligned || self.clone_off.is_none())
                    {
                        self.clone_off = Some((src.0 - x, src.1 - y));
                    }
                    let start = if self.shift_held { self.line_from.unwrap_or(at) } else { at };
                    d.soft = self.soft_strokes(doc, &eo, &brush, t, start, at, a, o);
                }
                t if t.kind() == ToolKind::Pixel => brush_at(&mut doc.buf, &mut c, t, x, y, a),
                _ => {}
            }
        }
        self.drag = Some(Drag::Draw(d));
        if tool.spec().click {
            self.end_draw(doc);
        }
    }
    /// The smooth-brush strokes (one per mirrored or wrapped copy) of a press at `start`, carried on to `to` when that differs.
    pub(super) fn soft_strokes(
        &self,
        doc: &mut Doc,
        eo: &Opts,
        brush: &crate::gfx::brush::model::Brush,
        t: Tool,
        start: (f32, f32),
        to: (f32, f32),
        a: [u8; 4],
        o: [u8; 4],
    ) -> Vec<(symmetry::Aff, (f32, f32), soft::Stroke)> {
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let keep = doc.stack.keeps_alpha() && t != Tool::Eraser;
        let group = soft::Group::new();
        let lean = self.canvas_lean();
        let sel = self.pick.sel;
        // A wet brush can look at every layer; one that is not cleaned starts with the last stroke's paint (QA-0165).
        let flat =
            soft::Stroke::wants_flat(brush).then(|| Arc::new(crate::gfx::brush::wet::Flat { w: doc.buf.w, h: doc.buf.h, px: doc.flat() }));
        let resume = self.wet_carry.clone().filter(|(uuid, _)| *uuid == brush.uuid && soft::Stroke::keeps_paint(brush));
        // Clone and Heal copy the picture: the layer as the stroke began, or every layer as it showed (QA-0188).
        // The layer itself is read from the stroke's own saved pixels, so nothing is copied for it.
        let paints = super::brush_panel::paints_of(t, brush);
        let source = (paints.copies() && self.clone_src.is_some()).then(|| soft::Source {
            off: self.clone_off.unwrap_or((0, 0)),
            all: eo.clone_all.then(|| Arc::new(crate::gfx::brush::wet::Flat { w: doc.buf.w, h: doc.buf.h, px: doc.flat() })),
        });
        // Dither and the copies lay no single colour: a transparent colour erases only where Dither puts it.
        let erase = t == Tool::Eraser || (a[3] == 0 && paints == soft::Paints::Colour);
        // Paper only shapes where paint lands: the eraser lifts it evenly.
        let paper = if erase { None } else { eo.paper() };
        let mut out = vec![];
        // A copying brush is not mirrored: each copy would copy from the one source.
        let sym = if paints.copies() { symmetry::Sym::of(&symmetry::Symmetry::default(), w, h) } else { sym_of(doc) };
        for (flip, shift) in copies(eo, sym, w, h) {
            let from = mirrored(start, flip, shift);
            let (main, other) = ([a[0], a[1], a[2]], [o[0], o[1], o[2]]);
            let mut stroke = soft::Stroke::new(brush, from, main, other, erase, keep, &group);
            stroke.lean(leaned(lean, flip));
            stroke.barrel(crate::platform::tablet::barrel());
            stroke.pace(self.pace);
            stroke.blend_in(doc.stack.blend);
            if let Some(p) = &paper {
                stroke.on_paper(p.clone());
            }
            if let Some(f) = &flat {
                stroke.sample_from(f.clone());
            }
            if let Some((_, c)) = &resume {
                stroke.resume(*c);
            }
            if let Some(s) = &source {
                stroke.copy_from(s.clone());
            }
            stroke.clear_colours(a[3] == 0, o[3] == 0);
            stroke.dab(&mut doc.buf, from, self.force(), sel);
            if start != to {
                stroke.follow(&mut doc.buf, mirrored(to, flip, shift), self.force(), sel, false);
            }
            out.push((flip, shift, stroke));
        }
        soft::Stroke::show_together(out.iter_mut().map(|(_, _, s)| s), &mut doc.buf, sel);
        out
    }
    /// An airbrush brush (Build-up on) keeps adding paint while the pen rests; true while one is doing so, so the
    /// caller asks for another frame.
    pub(super) fn airbrush(&mut self, doc: &mut Doc) -> bool {
        let (sel, force) = (self.pick.sel, self.force());
        let Some(Drag::Draw(d)) = &mut self.drag else { return false };
        if d.snapped || d.soft.is_empty() {
            return false;
        }
        let mut on = false;
        for (_, _, stroke) in &mut d.soft {
            on |= stroke.rest(&mut doc.buf, force, sel);
        }
        if on {
            self.show_drawn(doc);
        }
        on
    }

    /// A freehand stroke that has rested for `HOLD_SNAP` becomes the shape its path was heading for (QA-0203): the
    /// stroke is drawn again as that line, rectangle or ellipse, and the rest of the drag leaves it alone.
    pub(super) fn hold_snap(&mut self, doc: &mut Doc) {
        if hidden(Hidden::HoldSnap) {
            return;
        }
        let (sel, force) = (self.pick.sel, self.force());
        let Some(Drag::Draw(d)) = &mut self.drag else { return };
        if d.snapped || d.mv.is_some() || d.rest_since.elapsed() < HOLD_SNAP || !d.eo.hold_snap || d.path.len() < 3 {
            return;
        }
        let soft_tool = !d.soft.is_empty();
        if !soft_tool && d.tool.kind() != ToolKind::Pixel {
            return;
        }
        let Some(found) = quickshape::recognise(&d.path) else {
            d.rest_since = std::time::Instant::now();
            return;
        };
        d.snapped = true;
        let (tool, a, o, eo, brush, tip) = (d.tool, d.a, d.o, d.eo.clone(), d.brush.clone(), d.tip);
        doc.buf.revert();
        if soft_tool {
            let line = quickshape::outline(&found);
            // A line, rectangle or quad keeps its corners sharp; an ellipse's many points make a smooth curve.
            let sharp = matches!(found, quickshape::Snap::Line(..) | quickshape::Snap::Rect(..) | quickshape::Snap::Quad(..));
            let strokes = self.soft_strokes(doc, &eo, &brush, tool, line[0], line[0], a, o);
            let Some(Drag::Draw(d)) = &mut self.drag else { return };
            d.soft = strokes;
            d.raw = line[line.len() - 1];
            for p in &line[1..] {
                for (flip, shifted, stroke) in &mut d.soft {
                    stroke.follow(&mut doc.buf, mirrored(*p, *flip, *shifted), force, sel, true);
                    if sharp {
                        stroke.corner(&mut doc.buf, sel);
                    }
                }
            }
            soft::Stroke::show_together(d.soft.iter_mut().map(|(_, _, s)| s), &mut doc.buf, sel);
        } else {
            let mut shape_opts = eo.clone();
            shape_opts.fill_shape = false;
            let col = if tool == Tool::Eraser { [0; 4] } else { a };
            let mut c = Ctx { o: &shape_opts, sym: sym_of(doc), sel, tip, space: doc.stack.blend };
            for (kind, p0, p1) in quickshape::pixel_pieces(&found) {
                shape(&mut doc.buf, &mut c, kind, p0.0, p0.1, p1.0, p1.1, col, false);
            }
        }
        doc.buf.keep_inside_guard();
        self.note("Snapped to a shape");
    }
    /// The pen moved, and the picture shows it.
    pub(super) fn move_draw(&mut self, doc: &mut Doc, x: i32, y: i32, shift: bool) {
        self.follow_draw(doc, x, y, shift);
        self.show_drawn(doc);
    }
    /// Draws and shows what the pointer did since the last frame, once, however many points the pen sent in it: the smooth
    /// brush's points, the place of a carried piece, an open Lasso fill.
    pub(super) fn show_drawn(&mut self, doc: &mut Doc) {
        self.carry_on(doc);
        self.fill_loop_on(doc);
        let sel = self.pick.sel;
        let Some(Drag::Draw(d)) = &mut self.drag else { return };
        if d.snapped || d.soft.is_empty() {
            return;
        }
        soft::Stroke::show_together(d.soft.iter_mut().map(|(_, _, s)| s), &mut doc.buf, sel);
        doc.buf.keep_inside_guard();
    }
    /// Puts the carried piece where the pointer has taken it, with the selection round it.
    fn carry_on(&mut self, doc: &mut Doc) {
        let Some(Drag::Draw(d)) = &mut self.drag else { return };
        let (Some(m), Some((x, y))) = (&mut d.mv, d.mv_to.take()) else { return };
        if let Some(shape) = place_moved(&mut doc.buf, m, x, y, d.eo.wrap) {
            self.pick.shape = Some(shape);
        }
        if self.pick.sel.is_some() {
            self.pick.sel = Some(Rect::new(x, y, m.fl.w, m.fl.h)).filter(|r| !r.is_empty());
        }
    }
    pub(super) fn follow_draw(&mut self, doc: &mut Doc, x: i32, y: i32, shift: bool) {
        let sel = self.pick.sel;
        let (lean_now, pace) = (self.canvas_lean(), self.pace);
        let force = self.force();
        let pressure = self.size_pressure();
        let fine = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let Some(Drag::Draw(d)) = &mut self.drag else {
            return;
        };
        let now = pressed(d.size, pressure);
        // A shape is drawn again on every move: the firmest press it had sets its size, so lifting the pen does not
        // thin it.
        d.tip.size = if d.tool.kind() == ToolKind::Shape { d.tip.size.max(now) } else { now };
        let tip = d.tip;
        let eo = &d.eo;
        if d.snapped {
            return;
        }
        d.raw = fine;
        if d.path.last().is_none_or(|p| (p.0 - fine.0).hypot(p.1 - fine.1) >= 0.5) {
            d.path.push(fine);
        }
        if (d.rest_at.0 - fine.0).hypot(d.rest_at.1 - fine.1) * self.view.zoom > HOLD_SLOP {
            d.rest_at = fine;
            d.rest_since = std::time::Instant::now();
        }
        if d.tool == Tool::Lasso && d.mv.is_none() && d.sel_from.is_none() {
            if !self.opts.lasso_poly {
                let point = self.lasso_follow(fine);
                if self.pick.outline.last().is_none_or(|p| (p.0 - point.0).hypot(p.1 - point.1) >= 0.7) {
                    self.pick.outline.push(point);
                }
            }
            return;
        }
        if !d.soft.is_empty() {
            let lean = lean_now;
            for (flip, shifted, stroke) in &mut d.soft {
                stroke.lean(leaned(lean, *flip));
                stroke.barrel(crate::platform::tablet::barrel());
                stroke.pace(pace);
                stroke.follow(&mut doc.buf, mirrored(fine, *flip, *shifted), force, sel, true);
            }
            return;
        }
        let mut new_sel = None;
        {
            let mut c = Ctx { o: eo, sym: sym_of(doc), sel, tip, space: doc.stack.blend };
            match d.tool {
                t if t.kind() == ToolKind::Pixel => {
                    brush_line(&mut doc.buf, &mut c, t, (d.lx, d.ly), (x, y), d.a);
                    d.lx = x;
                    d.ly = y;
                }
                Tool::Line | Tool::Shape if eo.smooth && !eo.wrap && !c.sym.active() => {
                    let Some(what) = d.tool.outline(eo) else { return };
                    doc.buf.revert();
                    let mut to = fine;
                    if shift {
                        let (ex, ey) = ops::constrain_pixels(what == soft::Outline::Line, (d.x0, d.y0), (x, y));
                        to = (ex as f32 + 0.5, ey as f32 + 0.5);
                    }
                    for (from, to) in line_parts(eo.arrow && what == soft::Outline::Line, d.from, to, tip.size as f32) {
                        soft::smooth_shape(
                            &mut doc.buf,
                            what,
                            from,
                            to,
                            tip.size as f32,
                            eo.fill_shape && what != soft::Outline::Line,
                            tip.round,
                            (d.a[3] != 0).then_some([d.a[0], d.a[1], d.a[2]]),
                            sel,
                            doc.stack.blend,
                        );
                    }
                }
                Tool::Line | Tool::Shape => {
                    let Some(what) = d.tool.outline(eo) else { return };
                    doc.buf.revert();
                    shape(&mut doc.buf, &mut c, what, d.x0, d.y0, x, y, d.a, shift);
                }
                Tool::Gradient => {
                    if (d.lx, d.ly) != (x, y) {
                        d.lx = x;
                        d.ly = y;
                        doc.buf.revert();
                        gradient(&mut doc.buf, &c, d.x0, d.y0, x, y, d.a, d.o);
                    }
                }
                Tool::Select | Tool::Lasso => {
                    if let Some((r, shape)) = &d.sel_from {
                        let (dx, dy) = (x - d.x0, y - d.y0);
                        self.pick.shape = shape.as_ref().map(|s| s.moved_to(s.area.x + dx, s.area.y + dy));
                        new_sel = Some(Rect::new(r.x + dx, r.y + dy, r.w, r.h));
                    } else if d.new_sel {
                        // Corners in either order, cut to the canvas: a drag wholly off it selects nothing.
                        let (ax, ay) = (d.x0.min(x), d.y0.min(y));
                        let r = Rect::new(ax, ay, d.x0.max(x) - ax + 1, d.y0.max(y) - ay + 1).clip(doc.buf.w, doc.buf.h);
                        new_sel = Some(r);
                    } else if let (Some(m), Some(_)) = (&d.mv, sel) {
                        d.mv_to = Some((m.sx + x - d.x0, m.sy + y - d.y0));
                    }
                }
                // The layer, or the selection when there is one; the selection follows it.
                Tool::Move => {
                    if let Some(m) = &d.mv {
                        d.mv_to = Some((m.sx + x - d.x0, m.sy + y - d.y0));
                    }
                }
                _ => {}
            }
        }
        doc.buf.keep_inside_guard();
        if new_sel.is_some() {
            self.pick.sel = new_sel.filter(|r| !r.is_empty());
            if d.tool == Tool::Select && d.new_sel {
                self.pick.shape = new_sel.filter(|_| self.opts.sel_ellipse).and_then(lasso::Shape::from_ellipse);
            }
        }
    }
    /// Sets the selection to `new`, joined with the one there was when the press came (`base`: Shift adds, Alt takes away,
    /// both keep the overlap). A click or a tiny loop leaves the selection as it was.
    pub(super) fn join_sel(&mut self, base: Option<(Rect, Option<lasso::Shape>)>, new: Option<lasso::Shape>) {
        self.sel_edit();
        let Some((rect, shape)) = base else {
            self.pick.shape = new;
            self.pick.sel = self.pick.shape.as_ref().map(|s| s.area);
            return;
        };
        match (shape.clone().or_else(|| lasso::Shape::from_rect(rect)), new) {
            (Some(b), Some(n)) => {
                self.pick.shape = lasso::Shape::combine(&b, &n, self.pick.cur_mode);
                self.pick.sel = self.pick.shape.as_ref().map(|s| s.area);
            }
            _ => {
                self.pick.shape = shape;
                self.pick.sel = Some(rect);
            }
        }
    }
    /// A click in Polygon mode adds a corner; a click on the first corner closes the shape (Enter does too).
    pub(super) fn poly_point(&mut self, doc: &mut Doc, at: (f32, f32)) {
        let first = self.pick.outline[0];
        if self.pick.outline.len() >= 3 && (first.0 - at.0).hypot(first.1 - at.1) <= POLY_CLOSE_PX {
            self.poly_close(doc);
        } else {
            self.pick.outline.push(at);
        }
    }
    /// The loop the lasso has drawn, unless it is too small to see. Lasso fill can have smooth edges like the brushes;
    /// a selection takes whole pixels (Feather softens it).
    fn lasso_loop(&self, doc: &Doc, smooth: bool) -> Option<lasso::Shape> {
        lasso::Shape::from_outline(&self.pick.outline, doc.buf.w, doc.buf.h, smooth).filter(|s| s.area.w * s.area.h > 1)
    }
    /// Selects the polygon being clicked out, joined with the selection there was.
    pub(super) fn poly_close(&mut self, doc: &mut Doc) {
        let new = self.lasso_loop(doc, self.opts.lasso_fill && self.opts.smooth);
        self.pick.outline.clear();
        if self.opts.lasso_fill {
            self.pick.sel_base = None;
            self.lasso_fill(doc, new);
            return;
        }
        let base = self.pick.sel_base.take();
        self.join_sel(base, new);
    }
    pub(super) fn end_draw(&mut self, doc: &mut Doc) {
        self.carry_on(doc);
        let Some(d) = self.drag.take() else { return };
        let mut loop_fill = None;
        match d {
            Drag::Folder { from, to } => {
                let k = doc.stack.active;
                doc.stack.shift_folder(&mut doc.buf, k, to.0 - from.0, to.1 - from.1);
                if to != from {
                    Self::mark_changed(doc);
                }
            }
            Drag::Draw(mut d) => {
                let carried = d.mv.is_some() || d.sel_from.is_some();
                if d.tool == Tool::Lasso && !carried && !d.eo.lasso_poly && d.eo.lasso_fill {
                    // The loop so far, shown while it was open, goes: the whole loop is one step of its own.
                    doc.buf.cancel();
                    loop_fill = Some(self.lasso_loop(doc, d.eo.smooth));
                    self.pick.outline.clear();
                    self.pick.sel_base = None;
                } else if d.tool == Tool::Lasso && !carried && !d.eo.lasso_poly {
                    // A click, or a loop too small to see, is a click away: it clears the selection.
                    self.pick.shape = self.lasso_loop(doc, false);
                    self.pick.sel = self.pick.shape.as_ref().map(|s| s.area);
                    self.pick.outline.clear();
                }
                if !d.soft.is_empty() {
                    let (force, sel) = (self.force(), self.pick.sel);
                    for (flip, shift, stroke) in &mut d.soft {
                        stroke.follow(&mut doc.buf, mirrored(d.raw, *flip, *shift), force, sel, false);
                    }
                    // Wet paper belongs to one canvas: another canvas starts dry.
                    if self.damp.0 != self.canvases.cur {
                        self.damp = (self.canvases.cur, Default::default());
                    }
                    let now = self.start.elapsed().as_secs_f64();
                    soft::Stroke::finish_together(d.soft.iter_mut().map(|(_, _, s)| s), &mut doc.buf, sel, &mut self.damp.1, now);
                    let uuid = d.brush.uuid.clone();
                    self.wet_carry =
                        d.soft.first().and_then(|(_, _, s)| s.carried()).filter(|_| soft::Stroke::keeps_paint(&d.brush)).map(|c| (uuid, c));
                    self.line_from = Some(d.raw);
                }
                if d.tool == Tool::Select && d.new_sel && self.pick.sel.is_some_and(|s| s.w * s.h <= 1) {
                    self.pick.sel = None;
                    // With the ellipse on, the one pixel is a shape too: left here it would be joined to the selection.
                    self.pick.shape = None;
                }
                if d.tool.selects()
                    && !d.tool.spec().click
                    && !carried
                    && !(d.tool == Tool::Lasso && d.eo.lasso_poly)
                    && !(d.tool == Tool::Lasso && d.eo.lasso_fill)
                {
                    if let Some(base) = self.pick.sel_base.take() {
                        let new = if d.tool == Tool::Select {
                            self.pick.shape.clone().or_else(|| self.pick.sel.and_then(lasso::Shape::from_rect))
                        } else {
                            self.pick.shape.clone()
                        };
                        self.join_sel(Some(base), new);
                    }
                }
                let linked = d.mv.as_ref().filter(|_| doc.stack.linked_here().is_some());
                if let Some((dx, dy)) = linked.map(|m| (m.lies.x - m.sx, m.lies.y - m.sy)) {
                    doc.stack.place_linked(&mut doc.buf, |l| l.place(|(x, y)| (x + dx as f32, y + dy as f32)));
                    Self::mark_changed(doc);
                    d.mv = None;
                } else if doc.buf.end() {
                    // Carried pixels move the selection with them: one step holds both.
                    match d.mv.is_some().then(|| self.take_sel_edit(doc.id)).flatten() {
                        Some(before) => {
                            let after = (self.pick.sel, self.pick.shape.clone());
                            doc.stack.wrote_moving(aids::Aid::Selection(before), aids::Aid::Selection(after));
                        }
                        None => doc.stack.wrote(),
                    }
                    Self::mark_changed(doc);
                }
                doc.buf.guard = None;
                doc.buf.lock_alpha = false;
                // A carried selection stays floating: the next drag moves the same piece.
                self.pick.float = match (d.mv, self.pick.sel) {
                    (Some(mv), Some(at)) if !d.eo.wrap => {
                        Some(Float { doc: doc.id, layer: doc.stack.active, version: doc.buf.version, at, mv })
                    }
                    _ => None,
                };
            }
            Drag::Scribble(s) => self.scribble_end(doc, s),
            // The colour let go on, not every colour passed on the way.
            Drag::Pick(button) => {
                let n = usize::from(button == 2);
                if !self.col.clear[n] {
                    self.push_recent(if n == 1 { self.col.c2 } else { self.col.c1 });
                }
            }
            _ => {}
        }
        if let Some(shape) = loop_fill {
            self.lasso_fill(doc, shape);
        }
    }
}
