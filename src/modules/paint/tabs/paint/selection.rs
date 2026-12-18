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
    /// Each change of the selection is one undo step, in order with the paint steps, so Ctrl+Z takes back a lasso or
    /// marquee. Seen once a frame. While a tool, transform or adjustment is open the "before" is kept; a change that
    /// arrives with another step (a move of the pixels, a transform) rides on that step and makes none of its own.
    pub(super) fn track_selection(&mut self, d: &mut Doc) {
        if self.sel_of != Some(d.id) {
            self.sel_seen = None;
            return;
        }
        if self.drag.is_some() || self.xform.is_some() || self.live.is_some() || self.fx_drag.is_some() {
            return;
        }
        let now: SelState = (self.sel, self.shape.clone());
        if let Some((id, was_sel, was_shape, pushes)) = self.sel_seen.take()
            && id == d.id
            && pushes == d.stack.pushes
            && (was_sel != now.0 || !same_shape(&was_shape, &now.1))
        {
            d.stack.push_aid(super::aids::Aid::Selection((was_sel, was_shape)), super::aids::Aid::Selection(now.clone()));
        }
        self.sel_seen = Some((d.id, now.0, now.1, d.stack.pushes));
    }
    /// After an undo or redo: an aid step puts its state back, and the selection tracker takes the result as seen.
    fn apply_selection_step(&mut self, d: &mut Doc) {
        if let Some(aid) = d.stack.applied.take() {
            self.put_aid(d, aid);
        }
        self.sel_seen = Some((d.id, self.sel, self.shape.clone(), d.stack.pushes));
    }

    pub(super) fn inside_selection(&self, x: i32, y: i32) -> bool {
        self.sel.is_some_and(|s| s.contains(x, y)) && self.active_shape().is_none_or(|shape| shape.holds(x, y))
    }
    /// A Select or Lasso press inside the selection: it moves the outline (what it returns: where the outline was),
    /// or with Ctrl a copy of the pixels (put in `mv`), which a locked layer does not allow.
    pub(super) fn carry_outline(&self, doc: &Doc, ctrl: bool, pinned: bool, mv: &mut Option<Mv>) -> Option<(Rect, Option<lasso::Shape>)> {
        if ctrl && !pinned {
            *mv = Some(self.carry(doc, true));
            return None;
        }
        self.sel.map(|r| (r, self.active_shape()))
    }
    /// The piece a Select, Lasso or Move drag carries: the one still floating from the last drag, or the selection
    /// (the whole layer when nothing is selected) lifted now.
    pub(super) fn carry(&self, doc: &Doc, copy: bool) -> Mv {
        let sel = self.sel;
        if let (Some(f), Some(at)) = (&self.float, sel) {
            if f.doc == doc.id && f.layer == doc.stack.active && f.version == doc.buf.version && f.at == at && !self.opts.wrap {
                return Mv { sx: at.x, sy: at.y, ..f.mv.clone() };
            }
        }
        Mv::lift(&doc.buf, sel.unwrap_or(doc.buf.full()), self.active_shape(), copy)
    }
    /// The one way to clear a selection, for every selection tool: a click away, Esc, Ctrl+D (as in painting apps; the
    /// module-scope rule in docs/design.md) and Edit > Deselect.
    pub(super) fn deselect(&mut self) {
        self.sel = None;
        self.shape = None;
        self.float = None;
    }
    /// Select all: the whole canvas, dropping any shape the old selection had.
    pub(super) fn select_all(&mut self, doc: &Doc) {
        self.deselect();
        self.sel = Some(doc.buf.full());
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
        self.push_recent(c);
    }

    pub(super) fn undo(&mut self, doc: &mut Doc) {
        // Mid-stroke the stroke is not a step yet: undoing under it would tear the history. Same for a guide or ruler drag.
        if self.drag.is_some() || self.fx_drag.is_some() || self.guide_drag.is_some() || self.assist_drag.is_some() {
            return;
        }
        if self.live.is_some() {
            return self.adjust_cancel(doc);
        }
        if self.xform.is_some() {
            return self.xform_undo(doc);
        }
        let size = (doc.buf.w, doc.buf.h);
        if doc.stack.undo(&mut doc.buf) {
            self.after_history(doc, size);
            self.apply_selection_step(doc);
        }
    }
    pub(super) fn redo(&mut self, doc: &mut Doc) {
        if self.drag.is_some() || self.guide_drag.is_some() || self.assist_drag.is_some() {
            return;
        }
        if self.xform.is_some() {
            return self.xform_redo();
        }
        if self.live.is_some() {
            return;
        }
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
        if self.tool == Tool::Eraser { &self.opts.eraser_brush } else { &self.opts.brush }
    }
    pub(super) fn tool_brush_mut(&mut self) -> &mut crate::gfx::brush::model::Brush {
        if self.tool == Tool::Eraser { &mut self.opts.eraser_brush } else { &mut self.opts.brush }
    }
    /// Smooth shapes are drawn analytically (soft::smooth_shape), so they take the soft brush's size; hard-pixel tools stamp every pixel and stay at MAX_BRUSH.
    pub(super) fn size_cap(&self) -> i32 {
        if self.tool.kind() == ToolKind::Shape && self.opts.smooth { MAX_SOFT_BRUSH as i32 } else { MAX_BRUSH }
    }
    /// The size the current tool draws at: the pixel eraser keeps its own (card 140).
    pub(super) fn tool_size_mut(&mut self) -> &mut i32 {
        match self.tool {
            Tool::Eraser => &mut self.opts.eraser_size,
            _ => &mut self.opts.size,
        }
    }
    pub(super) fn force(&self) -> f32 {
        if self.pen_pressure { self.shaped_pressure().unwrap_or(1.0) } else { 1.0 }
    }
    /// The pressure for the first dab of a stroke. A pen's press arrives before its first reading: drawing that dab at
    /// full size left a stray dot at the start of the line (QA-0077), so it starts light instead.
    pub(super) fn start_force(&self) -> f32 {
        if self.pen_pressure && self.pen_seen && self.pressure.is_none() { 0.0 } else { self.force() }
    }
    /// After an undo or redo that changed the canvas from `size`: a canvas-wide step changes its size, so the
    /// selection goes and the view fits again.
    pub(super) fn after_history(&mut self, doc: &Doc, size: (i32, i32)) {
        if (doc.buf.w, doc.buf.h) != size {
            self.deselect();
            self.outline.clear();
            self.fit_pending = true;
        }
        self.sel = self.sel.map(|s| s.clip(doc.buf.w, doc.buf.h)).filter(|s| !s.is_empty());
        Self::mark_changed(doc);
    }
    /// True (and says why in the status bar) when the current layer can't take paint because it is a folder or in a
    /// hidden folder (QA-0149): its pixels would never show.
    pub(super) fn refuse_locked(&mut self, doc: &Doc) -> bool {
        if doc.stack.refuses_paint() {
            self.status = "This layer can't take paint: unlock or rasterize it".into();
            return true;
        }
        false
    }
    pub(super) fn refuse_folder(&mut self, doc: &Doc) -> bool {
        let k = doc.stack.active;
        // A folder's mask can be painted on (QA-0194); its own pixels can't.
        if doc.stack.list[k].folder && !doc.stack.editing_mask() {
            self.status = "This is a folder: pick a layer in it to paint on".into();
            return true;
        }
        if doc.stack.hidden_by_folder(k) {
            self.status = "This layer's folder is hidden: show the folder to paint on the layer".into();
            return true;
        }
        false
    }
    /// Runs `f` on the current layer, or on the part of it under the selection. A filter never changes the canvas
    /// size: a picture of another size than it was given is not used (Rotate goes through `reshape`).
    pub(super) fn filter(&mut self, doc: &mut Doc, whole: bool, f: impl FnOnce(Img) -> Img) {
        if self.refuse_folder(doc) {
            return;
        }
        if self.refuse_locked(doc) {
            return;
        }
        let full = doc.buf.full();
        // A selection that hangs off the canvas is cut to it, so the piece read is the size written back.
        let r = if whole { full } else { self.sel.map_or(full, |s| s.clip(doc.buf.w, doc.buf.h)) };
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
        self.active_shape().or_else(|| self.sel.and_then(lasso::Shape::from_rect))
    }
    pub(super) fn active_shape(&self) -> Option<lasso::Shape> {
        self.shape.clone().filter(|shape| Some(shape.area) == self.sel)
    }
    pub(super) fn guard_for_tool(&self) -> Option<lasso::Shape> {
        // Tools that move or pick the selection itself are not held inside it.
        if matches!(self.tool.kind(), ToolKind::Select | ToolKind::Move | ToolKind::Text) { None } else { self.active_shape() }
    }
    pub(super) fn copy_sel(&mut self, doc: &Doc) {
        match self.sel {
            Some(s) => {
                let piece = lasso::crop(&doc.buf, s, self.active_shape().as_ref());
                // Also on the system clipboard, so Paste takes the newest copy from here or from another program.
                let _ = crate::platform::clipboard::copy_image(piece.w as usize, piece.h as usize, piece.d.clone());
                // Read back: the clipboard may change the picture's format, so this is what to recognise later.
                self.clip_mark = crate::platform::clipboard::paste_image().map(|(w, h, d)| clip_print(w, h, &d));
                self.clip = Some(piece);
                self.note("Copied");
            }
            None => self.status = "Nothing selected".into(),
        }
    }
    pub(super) fn clear_sel(&mut self, doc: &mut Doc) {
        if self.refuse_folder(doc) {
            return;
        }
        if self.refuse_locked(doc) {
            return;
        }
        let keep_alpha = doc.stack.list[doc.stack.active].keep_alpha && !doc.stack.editing_mask();
        if let Some(s) = self.sel {
            doc.buf.guard = None;
            doc.buf.begin();
            match self.active_shape() {
                // Keep alpha: the paint stays and takes the second colour, as in Photoshop (audit D28).
                shape if keep_alpha => lasso::recolour(&mut doc.buf, s, shape.as_ref(), self.c2),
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
        let ours_newest = self.clip.is_some() && outside.as_ref().map(|(w, h, d)| clip_print(*w, *h, d)) == self.clip_mark;
        let outside = outside.filter(|_| !ours_newest).map(|(w, h, d)| Img { w: w as i32, h: h as i32, d });
        let Some(img) = outside.or_else(|| self.clip.clone()) else {
            self.status = "Clipboard empty".into();
            return;
        };
        // A box still open belongs to the layer under it, so it is applied before the new layer comes.
        self.xform_commit(doc);
        doc.stack.add(&mut doc.buf, None, Some("Pasted".into()));
        self.place_import(doc, img);
    }
}
