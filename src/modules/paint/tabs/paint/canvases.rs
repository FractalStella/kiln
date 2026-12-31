//! Canvas bookkeeping: loading, switching, duplicating and publishing the canvases of a Paint tab.
use super::*;

impl Paint {
    pub(super) fn load_doc(&mut self, cx: &TabCtx, id: u32) -> Option<Doc> {
        let t = cx.shared.texture(id)?;
        let (w, h) = (t.w as i32, t.h as i32);
        let kept = self.canvases.kept.get(&id);
        let loaded = kept.and_then(|kept| {
            let (stack, buf) = layers::Stack::load(&kept.0, &kept.1, &t.rgba, w, h)?;
            self.remember_pngs(&stack, &buf, kept);
            Some((stack, buf))
        });
        let news = match &loaded {
            // Kept layers that no longer make the picture (it was changed elsewhere) are dropped: say so.
            None => kept.map(|_| format!("{} was changed outside Paint: its layers were replaced by the new picture", t.name)),
            Some((stack, _)) => Some(stack.unread()).filter(|lost| !lost.is_empty()).map(|lost| {
                format!(
                    "Could not read these layers of {}: {}. They are blank, and their saved data is kept until you draw on them",
                    t.name,
                    lost.join(", ")
                )
            }),
        };
        let (mut stack, buf) = loaded.unwrap_or_else(|| {
            let (mut stack, buf) = (layers::Stack::default(), PixBuf::new(w, h, t.rgba.to_vec()));
            // Kept layers that no longer make the picture go, but ruler layers add nothing to it: they stay.
            for r in kept.map(|kept| layers::Stack::saved_rulers(&kept.0)).unwrap_or_default() {
                stack.add_ruler_layer(&buf, r);
            }
            (stack, buf)
        });
        // Drawing rulers saved before ruler layers become one ruler layer (card 229), before the stack's first
        // `track`, so the move is not an undo step.
        if let Some(rulers) = self.rules.old_rulers.remove(&id).filter(|r| !r.is_empty()) {
            stack.add_ruler_layer(&buf, layers::RulerLayer { rulers, ..Default::default() });
        }
        if let Some(news) = news {
            self.status = news;
        }
        Some(self.doc_from(id, t.rev, stack, buf))
    }
    pub(super) fn doc_from(&self, id: u32, rev: u32, stack: layers::Stack, buf: PixBuf) -> Doc {
        let (w, h) = (buf.w, buf.h);
        Doc {
            id,
            buf,
            gpu: GpuDoc::new(&self.gpu.device, w, h),
            rev: Cell::new(rev),
            push_at: Cell::new(None),
            stack,
            view: None,
            stale: None,
            layers_gpu: None,
            shown_on_gpu: false,
            peek: None,
            shown_at: None,
            mark: Cell::new(None),
        }
    }
    /// Puts the open canvas back with the others at the end of a frame, or as soon as another one opens in it, so its
    /// layers and unpublished strokes are kept (dropping it lost them). A canvas that is left takes its selection along.
    pub(super) fn park(&mut self, doc: &mut Option<Doc>) {
        if let Some(mut d) = doc.take() {
            if self.canvases.cur != Some(d.id) {
                self.leave_doc(&mut d);
                // A drag or transform the switch finished files its selection on the canvas it was made on.
                self.flush_aids(&mut d);
            }
            self.canvases.docs.insert(d.id, d);
        }
    }
    /// `Stack::save` with each picture's PNG kept from the last save while its pixels have not changed (B9).
    pub(super) fn save_stack(pngs: &packing::Pngs, stack: &layers::Stack, live: &PixBuf) -> Result<Option<Arc<layers::Kept>>, String> {
        let mut pngs = packing::lock(pngs);
        let made = stack.save_with(live, &mut |b| {
            let key = packing::key(b);
            if let Some(p) = pngs.get(&key) {
                return Ok(p.to_vec());
            }
            let p = layers::png_of(b)?;
            pngs.insert(key, Arc::new(p.clone()));
            Ok(p)
        })?;
        Ok(made.map(Arc::new))
    }
    pub(super) fn publish(doc: &mut Doc, cx: &mut TabCtx) {
        if doc.stack.shows_mask() || doc.stack.has_guides() {
            let flat = doc.stack.flat(&doc.buf);
            doc.share(cx, flat);
            return;
        }
        let composed = doc.refresh_view();
        let picture = doc.view.as_ref().filter(|_| composed).unwrap_or(&doc.buf);
        cx.shared.copy_to_texture(doc.id, doc.buf.w as u32, doc.buf.h as u32, &picture.px);
        doc.shared_now(cx);
    }
    pub(super) fn sync(&mut self, cx: &mut TabCtx) -> Option<Doc> {
        if cx.shared.put_by.len() != self.canvases.trash.len() || !self.canvases.trash.keys().all(|id| cx.shared.put_by.contains(id)) {
            cx.shared.put_by = self.canvases.trash.keys().copied().collect();
        }
        let ids: Vec<u32> = cx.shared.textures.iter().map(|t| t.id).filter(|id| self.canvases.own.contains(id)).collect();
        let mut lost = vec![];
        for (id, d) in &self.canvases.docs {
            if cx.shared.texture(*id).is_some_and(|t| t.rev != d.rev.get()) && d.push_at.get().is_none() {
                match Self::save_stack(&self.canvases.pngs, &d.stack, &d.buf) {
                    Ok(Some(made)) => {
                        self.canvases.kept.insert(*id, made);
                    }
                    Ok(None) => {
                        self.canvases.kept.remove(id);
                    }
                    Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("Paint could not keep the layers: {e}")),
                }
                if d.stack.has_history() {
                    lost.push(*id);
                }
            }
        }
        // Another module changed the picture: Paint shows the new one and says what went with the old one.
        if let Some(name) = lost.first().and_then(|id| cx.shared.texture(*id)).map(|t| t.name.clone()) {
            self.status = format!("{name} was changed outside Paint: its undo history is gone");
        }
        self.canvases.docs.retain(|id, d| {
            ids.contains(id) && (d.push_at.get().is_some() || cx.shared.texture(*id).is_some_and(|t| t.rev == d.rev.get()))
        });
        self.canvases.anims.retain(|id, _| ids.contains(id));
        self.canvases.main = self.canvases.main.filter(|id| ids.contains(id));
        if self.canvases.cur.is_none_or(|c| !ids.contains(&c)) {
            // The checker of a new model or level is no canvas anyone made: Paint starts empty instead of on it.
            // One with a tab first, so that a deleted canvas does not open one that was put away.
            let mut there = cx
                .shared
                .textures
                .iter()
                .filter(|t| ids.contains(&t.id) && !crate::gfx::scene3d::is_starter_texture(t))
                .map(|t| t.id)
                .peekable();
            let first = there.peek().copied();
            self.canvases.cur = there.find(|id| self.canvases.open.contains(id)).or(first);
            self.reset_view_state();
        }
        self.tidy_tabs(&ids);
        self.joined.sync(&ids);
        let id = self.canvases.cur?;
        if !self.canvases.docs.contains_key(&id) {
            let d = self.load_doc(cx, id)?;
            self.canvases.kept.remove(&id);
            self.canvases.docs.insert(id, d);
            self.view.fit_pending = !(self.board.board_on && self.board.view_set);
        }
        self.load_open(cx);
        let dragging = self.drag.is_some();
        // An open adjustment's preview is not the picture yet: its canvas waits for Apply or Cancel (QA F15).
        let previewing = self.live.as_ref().map(|l| l.doc);
        let until = Instant::now() + PUBLISH_SLICE;
        for d in self.canvases.docs.values_mut() {
            if let Some(t) = d.push_at.get() {
                if dragging || previewing == Some(d.id) {
                    continue;
                }
                // Composing every layer of a big canvas is too much for one frame.
                if t.elapsed() >= PUBLISH_DELAY && d.refresh_view_until(until) {
                    Self::publish(d, cx);
                } else {
                    // Also for a canvas that is not the one shown.
                    crate::ui::files::repaint();
                }
            }
        }
        self.feed_wires(cx);
        self.canvases.docs.remove(&id)
    }
    pub(super) fn consume_shared_events(&mut self, cx: &mut TabCtx) {
        for ev in cx.shared.poll(&mut self.ev_cursor) {
            match ev {
                SharedEvent::Removed(id) => {
                    self.canvases.docs.remove(&id);
                    self.pick.sels.remove(&id);
                    if self.pick.sel_of == Some(id) {
                        self.pick.sel_of = None;
                    }
                    self.canvases.kept.remove(&id);
                    self.canvases.anims.remove(&id);
                    self.canvases.thumbs.remove(&id);
                    self.canvases.refs.remove(&id);
                    self.rules.guides.remove(&id);
                    self.rules.old_rulers.remove(&id);
                    self.board.board_pos.remove(&id);
                    if !self.canvases.trash.contains_key(&id) {
                        self.canvases.used.remove(&id);
                        self.canvases.was_at.remove(&id);
                    }
                    self.canvases.looked.borrow_mut().remove(&id);
                    self.joined.forget_canvas(id);
                    self.lapse.timelapse.remove(&id);
                    if self.lapse.replay.as_ref().is_some_and(|r| r.id == id) {
                        self.lapse.replay = None;
                    }
                    if self.canvases.cur == Some(id) {
                        self.canvases.cur = None;
                        self.reset_view_state();
                    }
                    if matches!(self.dialog, Some(Dialog::Rename { id: i, .. } | Dialog::Delete { id: i }) if i == id) {
                        self.dialog = None;
                    }
                }
                SharedEvent::Reset => self.forget_project(),
                SharedEvent::Renamed(_) | SharedEvent::Added(_) | SharedEvent::Updated(_) => {}
            }
        }
        if let Some(id) = cx.shared.take_focus() {
            if cx.shared.texture(id).is_some() {
                self.select_tex(id);
            }
        }
    }
    /// Drops everything kept for the project's canvases, when another project opens or this one is emptied. Canvas
    /// numbers can repeat between projects, so nothing kept by number may stay.
    pub(super) fn forget_project(&mut self) {
        self.canvases.docs.clear();
        self.canvases.kept.clear();
        self.canvases.anims.clear();
        self.canvases.thumbs.clear();
        self.canvases.refs.clear();
        self.canvases.open.clear();
        self.canvases.fresh.clear();
        self.canvases.own.clear();
        self.canvases.closed.clear();
        self.canvases.looked.borrow_mut().clear();
        self.canvases.closed_tabs.clear();
        self.canvases.was_at.clear();
        self.canvases.used.clear();
        self.canvases.trash.clear();
        self.canvases.undo_delete.clear();
        self.canvases.gallery = Default::default();
        self.canvases.main = None;
        self.canvases.linked = None;
        self.canvases.export_name = None;
        self.canvases.loads.drop_layers();
        self.lapse.timelapse.clear();
        self.lapse.replay = None;
        self.lapse.timelapse_clear_armed = None;
        self.board.board_pos.clear();
        self.joined = Default::default();
        self.preview.open = false;
        self.board.view_set = false;
        self.rules.guides.clear();
        self.rules.old_rulers.clear();
        self.rules.aid_edits.clear();
        self.rules.aid_check.forget();
        self.rules.guide_drag = None;
        self.rules.assist_drag = None;
        self.rules.assist_picked = None;
        self.rules.sym_drag = None;
        self.rules.sym_arm = false;
        self.layer_list.layer_thumbs.clear();
        self.layer_list.layer_marks.clear();
        self.layer_list.layer_marks_doc = None;
        self.layer_list.layer_drag = None;
        self.layer_list.fx_drag = None;
        self.text.drop_pick();
        self.frames = Default::default();
        self.docks.effects_for = None;
        self.game.forget();
        self.nav_tex = None;
        self.damp = Default::default();
        self.clone_src = None;
        self.clone_off = None;
        self.line_from = None;
        self.live = None;
        self.pick.xform = None;
        self.pick.crop = None;
        self.pick.sels.clear();
        if matches!(self.dialog, Some(Dialog::Rename { .. } | Dialog::Delete { .. } | Dialog::Forget { .. })) {
            self.dialog = None;
        }
        self.canvases.cur = None;
        self.reset_view_state();
    }
    /// Another canvas was picked while `d` was open: the stroke, shape or transform under way on it finishes there
    /// as its own undo step, and nothing of it carries over to the next canvas.
    pub(super) fn leave_doc(&mut self, d: &mut Doc) {
        if self.drag.is_some() {
            self.end_draw(d);
        }
        if self.pick.xform.as_ref().is_some_and(|x| x.doc == d.id) {
            self.xform_commit(d);
        }
        self.adjust_cancel(d);
        d.buf.guard = None;
        d.buf.lock_alpha = false;
        self.pick.outline.clear();
        self.pick.sel_base = None;
        self.pick.float = None;
        // The switch waited for this canvas's stroke or transform: its selection, as they left it, is kept for it.
        if self.pick.sel_of == Some(d.id) {
            if let Some(sel) = self.pick.sel {
                self.pick.sels.insert(d.id, (sel, self.pick.shape.clone()));
            }
            self.restore_sel();
        }
    }
    /// The selection the canvas now shown had when it was left, or none (C12). A lasso being clicked out and a
    /// floating piece belong to the canvas that was left, so they go.
    pub(super) fn restore_sel(&mut self) {
        self.pick.outline.clear();
        self.pick.sel_base = None;
        self.pick.float = None;
        (self.pick.sel, self.pick.shape) = match self.canvases.cur.and_then(|c| self.pick.sels.remove(&c)) {
            Some((sel, shape)) => (Some(sel), shape),
            None => (None, None),
        };
        self.pick.sel_of = self.canvases.cur;
    }
    /// The current canvas changed with nothing to finish on the one before (it is gone).
    pub(super) fn reset_view_state(&mut self) {
        self.restore_sel();
        self.drag = None;
        self.view.fit_pending = true;
    }
    pub(super) fn select_tex(&mut self, id: u32) {
        // Also how a picture another module sends here ("Paint on it") becomes a canvas of this file.
        self.canvases.own.insert(id);
        if self.canvases.cur != Some(id) {
            self.line_from = None;
            self.rules.sym_arm = false;
            // The turned board pivots about the current canvas, so keep the new one where the turn has it.
            let turned_at = self.board_turned_centre(id);
            self.canvases.cur = Some(id);
            if let Some(at) = turned_at {
                self.board_keep_centre(id, at);
            }
            // While the selection's canvas is out drawing this frame, a drag, transform or selection under way
            // finishes on it at the end of the frame (`leave_doc`), which then files its selection and puts back
            // this canvas's own (C12). Otherwise the swap happens now.
            self.view.fit_pending = true;
            if self.pick.sel_of.is_none() || self.pick.sel_of != self.pick.doc_open {
                if let (Some(of), Some(sel)) = (self.pick.sel_of, self.pick.sel) {
                    self.pick.sels.insert(of, (sel, self.pick.shape.clone()));
                }
                self.restore_sel();
            }
            if self.board.board_on && self.board.view_set {
                self.view.fit_pending = false;
                self.board_reveal(id);
            }
        }
        self.open_tab(id);
    }
    pub(super) fn add_tex(&mut self, cx: &mut TabCtx, name: &str, w: i32, h: i32, px: Vec<u8>) -> u32 {
        let id = self.new_tex(cx, name, w as u32, h as u32, px);
        self.select_tex(id);
        id
    }
    /// Every canvas Paint makes goes through here, so what a new canvas starts with is set in one place.
    pub(super) fn new_tex(&mut self, cx: &mut TabCtx, name: &str, w: u32, h: u32, px: Vec<u8>) -> u32 {
        let id = cx.shared.add_texture(name, w, h, px);
        self.canvases.own.insert(id);
        self.timelapse_new(id);
        id
    }
    /// A new canvas with the layers of `d`: its flat picture is the texture and the layers are kept beside it. Duplicate
    /// used to flatten them into one layer.
    pub(super) fn duplicate_canvas(&mut self, cx: &mut TabCtx, d: &Doc, name: &str) {
        // An open adjustment's preview is not the picture yet, so the copy is made without it.
        let held = self.unpreviewed(d);
        let buf = held.as_ref().unwrap_or(&d.buf);
        let made = match d.stack.save(buf) {
            Ok(made) => made,
            Err(e) => {
                self.status = format!("Could not copy the layers: {e}");
                return;
            }
        };
        let tags = cx.shared.texture(d.id).map(|t| t.tags);
        let id = self.add_tex(cx, name, buf.w, buf.h, d.stack.flat(buf));
        // The copy keeps the print size and linear-data mark (QA F6).
        if let Some(tags) = tags {
            cx.shared.set_texture_tags(id, tags);
        }
        if let Some(made) = made {
            self.keep_layers(cx, id, made);
        }
    }
    /// Keeps the layers of canvas `id`, whose flat picture is the shared texture as it is now.
    pub(super) fn keep_layers(&mut self, cx: &TabCtx, id: u32, mut made: layers::Kept) {
        if let Some(t) = cx.shared.texture(id) {
            layers::put_mark(&mut made.0, layers::picture_mark(&t.rgba));
        }
        self.canvases.kept.insert(id, made.into());
    }
    pub(super) fn mark_changed(doc: &Doc) {
        doc.push_at.set(Some(Instant::now()));
    }

    pub(super) fn thumbs(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        self.canvases.thumbs.retain(|id, _| cx.shared.texture(*id).is_some());
        for t in &cx.shared.textures {
            if self.canvases.thumbs.get(&t.id).is_some_and(|(r, _)| *r == t.rev) {
                continue;
            }
            self.canvases.thumbs.insert(t.id, (t.rev, thumb_of(ctx, t.id, t.w as usize, t.h as usize, &t.rgba)));
        }
    }

    /// Changes the whole canvas, every layer and mask (Resize, Crop, Rotate, Flip), as one undo step named `label`
    /// (icon, words). An open adjustment is cancelled and a transform kept first, so no stroke is open.
    pub(super) fn reshape_canvas(
        &mut self,
        doc: &mut Doc,
        label: (&'static str, &'static str),
        place: layers::Remap,
        f: impl Fn(&Img) -> Img,
    ) {
        self.settle(doc);
        doc.stack.reshape(&mut doc.buf, label, place, f);
        self.move_guides(doc, &place);
        self.drop_selection();
        self.pick.outline.clear();
        self.view.fit_pending = true;
        Self::mark_changed(doc);
    }
    /// Finishes what is open on the canvas (an adjustment, a transform, a stroke) before a step that changes all of it.
    pub(super) fn settle(&mut self, doc: &mut Doc) {
        self.adjust_cancel(doc);
        if self.pick.xform.as_ref().is_some_and(|x| x.doc == doc.id) {
            self.xform_commit(doc);
        }
        if self.drag.is_some() {
            self.end_draw(doc);
        }
        self.scribbles_settle(doc);
        doc.buf.guard = None;
        doc.buf.lock_alpha = false;
        // A selection or guide changed in this frame came before the step: filed after it, one undo would only take that back.
        self.flush_aids(doc);
    }
}

/// The longest side of a canvas's small picture.
const THUMB: usize = 84;

/// The small picture of a canvas, for its tab and the list.
pub(super) fn thumb_of(ctx: &egui::Context, id: u32, w: usize, h: usize, px: &[u8]) -> egui::TextureHandle {
    let (tw, th, px) = ops::thumb(w, h, px, THUMB);
    let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
    // Pixel art stays sharp; a tab shows it smaller than it is.
    let look = egui::TextureOptions { minification: egui::TextureFilter::Linear, ..egui::TextureOptions::NEAREST };
    ctx.load_texture(format!("paint_thumb_{id}"), img, look)
}
