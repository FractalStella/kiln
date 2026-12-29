//! Selections and history: carrying and clearing pieces, picking colours, undo and redo, and tool-state helpers.
use super::*;

/// A selection as undo keeps it: its box and its shape.
pub type SelState = (Option<Rect>, Option<lasso::Shape>);

pub(super) fn same_shape(a: &Option<lasso::Shape>, b: &Option<lasso::Shape>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.area == b.area && std::sync::Arc::ptr_eq(&a.bits, &b.bits),
        _ => false,
    }
}

impl Paint {
    /// After an undo or redo: an aid step puts its state back.
    fn apply_selection_step(&mut self, d: &mut Doc) {
        if let Some(aid) = d.stack.applied.take() {
            self.put_aid(d, aid);
        }
    }

    pub(super) fn inside_selection(&self, x: i32, y: i32) -> bool {
        self.pick.sel.is_some_and(|s| s.contains(x, y)) && self.active_shape().is_none_or(|shape| shape.holds(x, y))
    }
    /// A Select or Lasso press inside the selection: it moves the outline (what it returns: where the outline was),
    /// or with Ctrl a copy of the pixels (put in `mv`), which a locked layer does not allow.
    pub(super) fn carry_outline(&self, doc: &Doc, ctrl: bool, pinned: bool, mv: &mut Option<Mv>) -> Option<(Rect, Option<lasso::Shape>)> {
        if ctrl && !pinned {
            *mv = Some(self.carry(doc, true));
            return None;
        }
        self.pick.sel.map(|r| (r, self.active_shape()))
    }
    /// The piece a Select, Lasso or Move drag carries: the one still floating from the last drag, or the selection
    /// (the whole layer when nothing is selected) lifted now.
    pub(super) fn carry(&self, doc: &Doc, copy: bool) -> Mv {
        let sel = self.pick.sel;
        if let (Some(f), Some(at)) = (&self.pick.float, sel) {
            if f.doc == doc.id && f.layer == doc.stack.active && f.version == doc.buf.version && f.at == at && !self.opts.wrap {
                return Mv { sx: at.x, sy: at.y, lies: at, ..f.mv.clone() };
            }
        }
        // A whole layer is only as big as what is drawn on it: the empty rest need not be carried (QA-0270).
        let from = sel.or_else(|| doc.buf.drawn_area()).unwrap_or_default();
        Mv::lift(&doc.buf, from, self.active_shape(), copy)
    }
    /// The one way to clear a selection, for every selection tool: a click away, Esc, Ctrl+D (as in painting apps; the
    /// module-scope rule in docs/design.md) and Edit > Deselect.
    pub(super) fn deselect(&mut self) {
        self.sel_edit();
        self.drop_selection();
    }
    /// Clears the selection without an undo step of its own: for changes that are a step already (a canvas resize).
    pub(super) fn drop_selection(&mut self) {
        self.rules.aid_check.excuse();
        self.pick.sel = None;
        self.pick.shape = None;
        self.pick.float = None;
    }
    /// Select all: the whole canvas, dropping any shape the old selection had.
    pub(super) fn select_all(&mut self, doc: &Doc) {
        self.deselect();
        self.pick.sel = Some(doc.buf.full());
    }
    pub(super) fn sample_xy(&self, doc: &Doc, x: i32, y: i32) -> Option<(i32, i32)> {
        if self.opts.tile {
            Some((x.rem_euclid(doc.buf.w), y.rem_euclid(doc.buf.h)))
        } else if x < 0 || y < 0 || x >= doc.buf.w || y >= doc.buf.h {
            None
        } else {
            Some((x, y))
        }
    }
    pub(super) fn pick_at(&mut self, doc: &Doc, x: i32, y: i32, button: u8) {
        let Some((x, y)) = self.sample_xy(doc, x, y) else { return };
        // The sample is the pixel, or a 3x3 or 5x5 square of them, averaged by alpha so empty pixels do not dim it.
        let r = match self.opts.pick_size {
            3 => 1,
            5 => 2,
            _ => 0,
        };
        let seen = doc.stack.seer(&doc.buf);
        let (mut sum, mut alpha) = ([0f32; 3], 0f32);
        for py in y - r..=y + r {
            for px in x - r..=x + r {
                let (px, py) = if self.opts.tile {
                    (px.rem_euclid(doc.buf.w), py.rem_euclid(doc.buf.h))
                } else if px < 0 || py < 0 || px >= doc.buf.w || py >= doc.buf.h {
                    continue;
                } else {
                    (px, py)
                };
                let p = if self.opts.pick_layer { doc.buf.get(px, py) } else { seen(px, py) };
                let a = p[3] as f32 / 255.0;
                alpha += a;
                for k in 0..3 {
                    sum[k] += p[k] as f32 * a;
                }
            }
        }
        // An empty sample picks transparent, so the picker can take the eraser colour back (QA-0045).
        if alpha <= 0.0 {
            self.set_clear(button);
            return;
        }
        let c = sum.map(|v| (v / alpha).round().clamp(0.0, 255.0) as u8);
        self.set_color(button, c);
    }

    /// A drag that is not a step yet (a stroke, a layer effect, a guide, a ruler, the mirror): undo and redo wait for it,
    /// or they would tear the history under it.
    fn mid_drag(&self) -> bool {
        self.drag.is_some()
            || self.layer_list.fx_drag.is_some()
            || self.rules.guide_drag.is_some()
            || self.rules.assist_drag.is_some()
            || self.rules.sym_drag.is_some()
    }
    pub(super) fn undo(&mut self, doc: &mut Doc) {
        if self.mid_drag() {
            return;
        }
        if self.live.is_some() {
            return self.adjust_cancel(doc);
        }
        if self.pick.xform.is_some() {
            return self.xform_undo(doc);
        }
        // Edits waiting to be filed go first, so the undo takes them back and not the step before.
        self.flush_aids(doc);
        let size = (doc.buf.w, doc.buf.h);
        if doc.stack.undo(&mut doc.buf) {
            self.after_history(doc, size);
            self.apply_selection_step(doc);
        }
    }
    pub(super) fn redo(&mut self, doc: &mut Doc) {
        if self.mid_drag() {
            return;
        }
        if self.pick.xform.is_some() {
            return self.xform_redo();
        }
        if self.live.is_some() {
            return;
        }
        self.flush_aids(doc);
        let size = (doc.buf.w, doc.buf.h);
        if doc.stack.redo(&mut doc.buf) {
            self.after_history(doc, size);
            self.apply_selection_step(doc);
        }
    }
    /// Before a jump through the History panel: the open adjustment and transform go, so each step taken is one
    /// row of the list.
    pub(super) fn settle_for_history(&mut self, doc: &mut Doc) {
        if self.drag.is_some() {
            self.end_draw(doc);
        }
        self.adjust_cancel(doc);
        self.xform_cancel(doc);
    }
    pub(super) fn is_soft(&self, t: Tool) -> bool {
        t.kind() == ToolKind::Brush || (t == Tool::Eraser && self.opts.smooth)
    }
    /// The brush the current tool draws with: the smooth eraser has its own (card 140).
    pub(super) fn tool_brush(&self) -> &crate::gfx::brush::model::Brush {
        self.kit.brush_for(self.tool)
    }
    pub(super) fn tool_brush_mut(&mut self) -> &mut crate::gfx::brush::model::Brush {
        self.kit.brush_for_mut(self.tool)
    }
    /// Smooth shapes are drawn analytically (soft::smooth_shape), so they take the soft brush's size; hard-pixel tools stamp every pixel and stay at MAX_BRUSH.
    pub(super) fn size_cap(&self) -> i32 {
        if (self.tool.kind() == ToolKind::Shape && self.opts.smooth) || self.tool == Tool::Flats {
            MAX_SOFT_BRUSH as i32
        } else {
            MAX_BRUSH
        }
    }
    /// The size and tip the current pixel or shape tool draws with: each keeps its own (`ToolKit`).
    pub(super) fn tool_tip(&self) -> super::tool_kit::Tip {
        self.kit.tip(self.tool)
    }
    pub(super) fn tool_tip_mut(&mut self) -> &mut super::tool_kit::Tip {
        self.kit.tip_mut(self.tool)
    }
    pub(super) fn force(&self) -> f32 {
        if self.pen.pen_pressure { self.shaped_pressure().unwrap_or(1.0) } else { 1.0 }
    }
    /// The pressure for the first dab of a stroke. A pen's press arrives before its first reading: drawing that dab at
    /// full size left a stray dot at the start of the line (QA-0077), so it starts light instead.
    pub(super) fn start_force(&self) -> f32 {
        if self.pen.pen_pressure && self.pen.pen_seen && self.pen.pressure.is_none() { 0.0 } else { self.force() }
    }
    /// After an undo or redo that changed the canvas from `size`: a canvas-wide step changes its size, so the
    /// selection goes and the view fits again.
    pub(super) fn after_history(&mut self, doc: &Doc, size: (i32, i32)) {
        // Words typed after an undo are a new step, not part of the one that is now last.
        self.text.fresh = true;
        if (doc.buf.w, doc.buf.h) != size {
            self.drop_selection();
            self.pick.outline.clear();
            self.view.fit_pending = true;
        }
        // The shape is cut with its box: a shape that no longer fits the box counts as none.
        let on = match self.active_shape() {
            Some(shape) => {
                let shape = shape.clipped(doc.buf.w, doc.buf.h);
                (shape.as_ref().map(|s| s.area), shape)
            }
            None => (self.pick.sel.map(|s| s.clip(doc.buf.w, doc.buf.h)).filter(|s| !s.is_empty()), None),
        };
        if on.0 != self.pick.sel {
            self.rules.aid_check.excuse();
        }
        (self.pick.sel, self.pick.shape) = on;
        // The picked ruler's place may have changed with the layers.
        self.rules.assist_picked = None;
        Self::mark_changed(doc);
    }
    /// True (and says why in the status bar) when `edit` can't go on the current layer: see `Stack::why_not`.
    pub(super) fn refuse(&mut self, doc: &Doc, edit: layers::Edit) -> bool {
        let Some(why) = doc.stack.why_not(edit) else { return false };
        self.status = why.into();
        true
    }
    /// The same for moving only the selected part of a linked layer, which goes as a whole.
    pub(super) fn refuse_part(&mut self, doc: &Doc) -> bool {
        let part = self.pick.sel.is_some() && doc.stack.linked_here().is_some();
        if part {
            self.status = "A linked layer moves as a whole: deselect first".into();
        }
        part
    }
    /// Runs `f` on the current layer, or on the part of it under the selection. A filter never changes the canvas
    /// size: a picture of another size than it was given is not used (Rotate goes through `reshape`).
    pub(super) fn filter(&mut self, doc: &mut Doc, whole: bool, f: impl FnOnce(Img) -> Img) {
        if self.refuse(doc, layers::Edit::Paint) {
            return;
        }
        let full = doc.buf.full();
        // A selection that hangs off the canvas is cut to it, so the piece read is the size written back.
        let r = if whole { full } else { self.pick.sel.map_or(full, |s| s.clip(doc.buf.w, doc.buf.h)) };
        if r.is_empty() {
            self.status = "The selection is outside the canvas".into();
            return;
        }
        doc.buf.guard = if whole { None } else { self.active_shape() };
        let out = f(doc.buf.crop(r));
        if out.w == r.w && out.h == r.h {
            doc.buf.begin();
            doc.buf.write_img(r.x, r.y, &out);
            if doc.buf.end() {
                doc.stack.wrote();
            }
            Self::mark_changed(doc);
        }
        doc.buf.guard = None;
    }
    /// The selection as a shape, a plain rectangle included.
    pub(super) fn base_shape(&self) -> Option<lasso::Shape> {
        self.active_shape().or_else(|| self.pick.sel.and_then(lasso::Shape::from_rect))
    }
    pub(super) fn active_shape(&self) -> Option<lasso::Shape> {
        self.pick.shape.clone().filter(|shape| Some(shape.area) == self.pick.sel)
    }
    pub(super) fn guard_for_tool(&self) -> Option<lasso::Shape> {
        // Tools that move or pick the selection itself are not held inside it.
        if matches!(self.tool.kind(), ToolKind::Select | ToolKind::Move | ToolKind::Text) { None } else { self.active_shape() }
    }
    pub(super) fn copy_sel(&mut self, doc: &Doc) {
        match self.pick.sel {
            Some(s) => self.clip_put(lasso::crop(&doc.buf, s, self.active_shape().as_ref())),
            None => self.status = "Nothing selected".into(),
        }
    }
    /// Ctrl+C: the selection, or with nothing selected the whole current layer (QA-0264).
    pub(super) fn copy_or_layer(&mut self, doc: &Doc) {
        if self.pick.sel.is_some() {
            return self.copy_sel(doc);
        }
        self.clip_put(lasso::crop(&doc.buf, Rect { x: 0, y: 0, w: doc.buf.w, h: doc.buf.h }, None));
        self.note("Copied layer");
    }
    fn clip_put(&mut self, piece: Img) {
        // Also on the system clipboard, so Paste takes the newest copy from here or from another program.
        let _ = crate::platform::clipboard::copy_image(piece.w as usize, piece.h as usize, piece.d.clone());
        // Read back: the clipboard may change the picture's format, so this is what to recognise later.
        self.pick.clip_mark = crate::platform::clipboard::paste_image().map(|(w, h, d)| clip_print(w, h, &d));
        self.pick.clip = Some(piece);
        self.note("Copied");
    }
    pub(super) fn clear_sel(&mut self, doc: &mut Doc) {
        if self.refuse(doc, layers::Edit::Paint) {
            return;
        }
        let keep_alpha = doc.stack.keeps_alpha();
        if let Some(s) = self.pick.sel {
            doc.buf.guard = None;
            doc.buf.begin();
            let [r, g, b] = self.col.c2;
            match self.active_shape() {
                // Keep alpha: the paint stays and takes the second colour, as in Photoshop (audit D28).
                shape if keep_alpha => lasso::recolour(&mut doc.buf, s, shape.as_ref(), [r, g, b, 255]),
                Some(shape) => lasso::clear(&mut doc.buf, s, Some(&shape)),
                None => clear_rect(&mut doc.buf, s),
            }
            if doc.buf.end() {
                doc.stack.wrote();
                Self::mark_changed(doc);
            }
        }
    }
    /// Paste: the newest copy, Paint's own or a picture on the system clipboard (a screenshot, a copy from another
    /// program), as a new layer in the transform box, centred, ready to move and size. It makes a layer of its own, so
    /// a locked or folder layer being picked does not stop it.
    pub(super) fn paste(&mut self, doc: &mut Doc) {
        let outside = crate::platform::clipboard::paste_image().filter(|(w, h, d)| d.len() == w * h * 4);
        let ours_newest = self.pick.clip.is_some() && outside.as_ref().map(|(w, h, d)| clip_print(*w, *h, d)) == self.pick.clip_mark;
        let outside = outside.filter(|_| !ours_newest).map(|(w, h, d)| Img { w: w as i32, h: h as i32, d });
        let Some(img) = outside.or_else(|| self.pick.clip.clone()) else {
            self.status = "Clipboard empty".into();
            return;
        };
        // What is still open belongs to the layer under it, so it is finished before the new layer comes.
        self.settle(doc);
        doc.stack.add(&mut doc.buf, None, Some("Pasted".into()));
        self.place_import(doc, img);
    }
}
