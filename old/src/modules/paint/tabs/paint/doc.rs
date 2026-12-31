//! What one open canvas does for itself: refresh, dirty marks, GPU stack and pixel reads.
use super::*;

/// A picture shown with something in the current layer that is not part of it.
pub(super) struct Peek {
    /// What it was made from: the same again needs no new picture.
    key: u64,
    /// Where it differs from the layers' own picture.
    area: Option<Rect>,
}

impl Doc {
    /// Puts `flat`, this canvas's picture, in the shared texture. `rev` follows, so `sync` knows the change as Paint's
    /// own and keeps the canvas with its undo history.
    pub(super) fn share(&self, cx: &mut TabCtx, flat: Vec<u8>) {
        cx.shared.update_texture(self.id, self.buf.w as u32, self.buf.h as u32, flat);
        self.shared_now(cx);
    }
    /// The shared texture holds this canvas's picture as it is now.
    pub(super) fn shared_now(&self, cx: &TabCtx) {
        if let Some(t) = cx.shared.texture(self.id) {
            self.rev.set(t.rev);
        }
        self.push_at.set(None);
    }
    /// The mark saved with this canvas's layers for `t`, its shared texture; None once another module changed that. Kept
    /// until the texture changes, as reading a big picture at every save takes time.
    pub(super) fn picture_mark(&self, t: &crate::modules::SharedTex) -> Option<u64> {
        if t.rev != self.rev.get() {
            return None;
        }
        let mark = match self.mark.get() {
            Some((rev, mark)) if rev == t.rev => mark,
            _ => layers::picture_mark(&t.rgba),
        };
        self.mark.set(Some((t.rev, mark)));
        Some(mark)
    }
    /// `picture_mark` for a save that reads the mark on another thread.
    pub(super) fn mark_later(&self, t: &crate::modules::SharedTex) -> Option<packing::Mark> {
        match self.mark.get() {
            _ if t.rev != self.rev.get() => None,
            Some((rev, mark)) if rev == t.rev => Some(packing::Mark::Known(mark)),
            _ => Some(packing::Mark::Of(t.rgba.clone())),
        }
    }
    /// Brings the all-layers picture up to date where the live layer changed, so the canvas and publishing read it
    /// instead of composing every layer of a big canvas again (QA-0122). False when one plain layer is the picture.
    pub(super) fn refresh_view(&mut self) -> bool {
        if !self.ready_view() {
            return false;
        }
        if let Some(view) = &mut self.view
            && let Some(area) = self.stale.take()
        {
            self.stack.show_into(&self.buf, &mut view.px, area);
            view.mark(area);
        }
        true
    }
    /// `refresh_view` a few rows at a time until `until`, and at least once. False while there is more to compose: the
    /// rest stays in `stale` for the next frame.
    pub(super) fn refresh_view_until(&mut self, until: Instant) -> bool {
        /// Rows composed between two looks at the clock.
        const ROWS: i32 = 64;
        if self.stack.shows_mask() || self.stack.has_guides() || !self.ready_view() {
            return true;
        }
        while let Some(area) = self.stale.map(|r| r.clip(self.buf.w, self.buf.h)).filter(|r| !r.is_empty()) {
            let Some(view) = &mut self.view else { return true };
            let rows = Rect { h: area.h.min(ROWS), ..area };
            self.stack.compose_part(&self.buf, &mut view.px, rows, area);
            view.mark(rows);
            self.stale = Some(Rect::new(area.x, area.y + rows.h, area.w, area.h - rows.h));
            if Instant::now() >= until {
                break;
            }
        }
        self.stale = self.stale.map(|r| r.clip(self.buf.w, self.buf.h)).filter(|r| !r.is_empty());
        self.stale.is_none()
    }
    /// Makes `view` the canvas's size and moves what changed into `stale`. False when one plain layer is the picture.
    fn ready_view(&mut self) -> bool {
        self.stack.same_size(self.buf.w, self.buf.h);
        if self.stack.simple() {
            self.stale = None;
            if self.view.take().is_some() {
                self.buf.dirty = Some(self.buf.full());
            }
            return false;
        }
        if self.view.as_ref().is_none_or(|v| (v.w, v.h) != (self.buf.w, self.buf.h)) {
            self.view = Some(PixBuf::new(self.buf.w, self.buf.h, vec![0; self.buf.px.len()]));
            self.stale = Some(self.buf.full());
        }
        self.take_dirty();
        true
    }
    /// The next picture is the layers' own again where the last one had a peek.
    fn end_peek(&mut self) {
        if let Some(r) = self.peek.take().and_then(|p| p.area).map(|r| r.clip(self.buf.w, self.buf.h)).filter(|r| !r.is_empty()) {
            self.buf.dirty = Some(self.buf.dirty.map_or(r, |d| d.union(&r)));
        }
    }
    /// `show` with what `paint` puts into the current layer, for this picture only: the layer keeps its pixels and its
    /// version, so nothing reads, saves or counts it as changed. The same `key` again on the same layers gives the last
    /// picture, without painting: a loop as big as the canvas would cost that much every frame.
    pub(super) fn show_peek(
        &mut self,
        gpu: &Gpu,
        on_gpu: bool,
        key: u64,
        paint: impl FnOnce(&mut Doc),
    ) -> (eframe::wgpu::TextureView, bool) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (key, on_gpu).hash(&mut h);
        self.stack.revision(&self.buf, &mut h);
        let key = h.finish();
        if self.buf.dirty.is_none() && !self.buf.resized && self.peek.as_ref().is_some_and(|p| p.key == key) {
            let on_gpu = self.shown_on_gpu.then(|| self.layers_gpu.as_ref().and_then(|l| l.view().cloned()));
            if let Some(view) = on_gpu.unwrap_or_else(|| Some(self.gpu.view.clone())) {
                self.shown_at = Some(Instant::now());
                return (view, self.shown_on_gpu);
            }
        }
        self.end_peek();
        let was = self.buf.peek();
        paint(self);
        let shown = self.show(gpu, on_gpu);
        let area = self.buf.unpeek(was);
        self.peek = Some(Peek { key, area });
        shown
    }
    /// Moves the live layer's changed area into `stale`.
    pub(super) fn take_dirty(&mut self) {
        self.end_peek();
        if let Some(area) = self.buf.dirty.take() {
            self.buf.resized = false;
            // The current layer's outline, shadow and glow change past where it was painted.
            let area = self.stack.fx_area(area);
            self.stale = Some(self.stale.map_or(area, |s| s.union(&area)));
        }
    }
    /// Brings the canvas picture up to date and gives the texture to draw, and whether it is premultiplied by alpha.
    /// With `on_gpu` (GPU drawing) and several layers the GPU stack composes it and `view` waits; otherwise, or when
    /// the GPU stack cannot draw this stack, the CPU composes the changed area and `gpu` uploads it.
    pub(super) fn show(&mut self, gpu: &Gpu, on_gpu: bool) -> (eframe::wgpu::TextureView, bool) {
        self.end_peek();
        self.stack.same_size(self.buf.w, self.buf.h);
        self.stack.fit_undo(&mut self.buf, buf::CANVAS_UNDO_BUDGET);
        self.shown_at = Some(Instant::now());
        if !on_gpu || self.stack.simple() {
            self.layers_gpu = None;
        } else {
            let layers = self.layers_gpu.get_or_insert_with(|| gpu_stack::GpuStack::new(gpu));
            if layers.sync(&mut self.stack, &mut self.buf)
                && let Some(view) = layers.view().cloned()
            {
                self.take_dirty();
                self.shown_on_gpu = true;
                return (view, true);
            }
        }
        if std::mem::take(&mut self.shown_on_gpu) {
            self.buf.dirty = Some(self.buf.full());
            if let Some(view) = &mut self.view {
                view.dirty = Some(view.full());
            }
        }
        if self.refresh_view() {
            if let Some(view) = &mut self.view {
                self.gpu.sync(&gpu.device, &gpu.queue, view);
            }
        } else {
            self.gpu.sync(&gpu.device, &gpu.queue, &mut self.buf);
        }
        (self.gpu.view.clone(), false)
    }
    /// Lets go of the GPU layer stack when the canvas has not been drawn for `GPU_STACK_IDLE`.
    pub(super) fn drop_idle_gpu(&mut self, now: Instant) {
        if self.shown_at.is_none_or(|t| now.duration_since(t) > GPU_STACK_IDLE) {
            self.layers_gpu = None;
        }
    }
    /// The pixel at (x, y), inside the canvas, as every shown layer makes it: read from the kept all-layers picture,
    /// or composed alone where that is behind. The status bar asks every frame, so it must not bring the whole picture
    /// up to date: with GPU drawing nothing else needs it while painting.
    pub(super) fn seen(&mut self, x: i32, y: i32) -> [u8; 4] {
        self.stack.same_size(self.buf.w, self.buf.h);
        if self.stack.simple() {
            return self.buf.get(x, y);
        }
        // A peek stays on show: only this pixel is read without it.
        let peek = self.peek.take();
        self.take_dirty();
        let peeked = peek.as_ref().and_then(|p| p.area).is_some_and(|r| self.stack.fx_area(r).contains(x, y));
        self.peek = peek;
        if peeked {
            return self.stack.shown_at(&self.buf, x, y, self.buf.full());
        }
        let view = self.view.as_ref().filter(|v| (v.w, v.h) == (self.buf.w, self.buf.h));
        match (view, self.stale) {
            (Some(view), None) => view.get(x, y),
            (Some(view), Some(s)) if !s.contains(x, y) => view.get(x, y),
            (Some(_), Some(s)) => self.stack.shown_at(&self.buf, x, y, s),
            (None, _) => self.stack.shown_at(&self.buf, x, y, self.buf.full()),
        }
    }
    /// The picture as every shown layer makes it, also while the canvas shows a mask.
    pub(super) fn flat(&mut self) -> Vec<u8> {
        if self.stack.shows_mask() || self.stack.has_guides() {
            return self.stack.flat(&self.buf);
        }
        if self.refresh_view()
            && let Some(view) = &self.view
        {
            return view.px.clone();
        }
        self.buf.px.clone()
    }

    /// The picture a selection by colour reads (the wand, Colour range; QA-0259): the reference layer when one is
    /// set, else what `from` names. `picked` are the layer panel's picked layers (uids); with none, the current layer.
    /// A folder has no pixels of its own: on one, `Layer` reads the whole picture, as the wand always has.
    pub(super) fn sampled(&mut self, from: Sample, picked: &[u32]) -> std::borrow::Cow<'_, [u8]> {
        use std::borrow::Cow;
        // Decided first and read after, so the borrow of what is returned never meets `refresh_view`'s.
        enum Src {
            Reference(usize),
            Picture,
            Layers(Vec<usize>),
            Layer,
        }
        let s = &self.stack;
        let current = &s.list[s.active];
        let on_folder = current.folder && !s.editing_mask();
        let src = match (s.reference_at().filter(|k| s.list[*k].buf.is_some()), from) {
            (Some(k), _) => Src::Reference(k),
            (None, Sample::Layer) if on_folder => Src::Picture,
            (None, Sample::Layer) => Src::Layer,
            (None, Sample::Picture) => Src::Picture,
            (None, Sample::Folder) => {
                let folder = if on_folder { Some(s.active) } else { s.list.iter().position(|l| l.folder && l.uid == current.parent) };
                // At the top level the folder is the whole picture.
                folder.map_or(Src::Picture, |f| Src::Layers(vec![f]))
            }
            (None, Sample::Picked) => {
                let at: Vec<usize> = (0..s.list.len()).filter(|k| picked.contains(&s.list[*k].uid)).collect();
                if at.is_empty() { Src::Layers(vec![s.active]) } else { Src::Layers(at) }
            }
        };
        match src {
            Src::Reference(k) => Cow::Borrowed(self.stack.list[k].buf.as_ref().map_or(&self.buf.px[..], |b| &b.px[..])),
            Src::Picture => {
                if self.refresh_view()
                    && let Some(v) = &self.view
                {
                    Cow::Borrowed(&v.px[..])
                } else {
                    Cow::Borrowed(&self.buf.px[..])
                }
            }
            Src::Layers(at) => Cow::Owned(self.stack.picture_of(&self.buf, &at)),
            Src::Layer => Cow::Borrowed(&self.buf.px[..]),
        }
    }
}
