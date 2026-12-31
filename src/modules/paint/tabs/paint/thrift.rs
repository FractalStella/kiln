//! Many open canvases on a small computer (QA-0294): what they keep in memory together has a limit that goes with the
//! computer's memory. Past it the system writes the coldest part to disk, which is the old undo steps, and Ctrl+Z waits
//! for the disk.
use super::*;

/// The part of the computer's memory that the undo steps of all canvases together may take.
const UNDO_PART: usize = 4;
/// The part that the layers of the canvases beside the current one may take on the graphics card. A small computer's
/// graphics share its memory; what a card has of its own is not known.
const LAYERS_PART: usize = 8;

/// What each of `held` may keep so that together they fit `share`: the first ones give up theirs first.
pub(super) fn shares(held: &[usize], share: usize) -> Vec<usize> {
    let mut over = held.iter().sum::<usize>().saturating_sub(share);
    let keep = |h: &usize| {
        let gives = over.min(*h);
        over -= gives;
        h - gives
    };
    held.iter().map(keep).collect()
}

impl Paint {
    /// The open canvases, the one not looked at for the longest first and the current one last.
    fn by_use(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self.canvases.docs.keys().copied().collect();
        let used = |id: &u32| self.canvases.used.get(id).copied().unwrap_or(0);
        ids.sort_by_key(|id| (Some(*id) == self.canvases.cur, used(id), *id));
        ids
    }

    /// Drops the oldest undo steps of the canvases not looked at for the longest until all fit the computer.
    pub(super) fn fit_undo(&mut self) {
        let Some(memory) = crate::platform::memory::total() else { return };
        self.fit_undo_in(memory / UNDO_PART);
    }
    pub(super) fn fit_undo_in(&mut self, share: usize) {
        let ids = self.by_use();
        let docs = &mut self.canvases.docs;
        let held: Vec<usize> = ids.iter().map(|id| docs.get_mut(id).map_or(0, |d| d.stack.undo_bytes(&mut d.buf))).collect();
        for ((id, had), keep) in ids.iter().zip(&held).zip(shares(&held, share)) {
            if keep < *had
                && let Some(d) = docs.get_mut(id)
            {
                d.stack.fit_undo(&mut d.buf, keep);
                d.stack.forget_lost(&d.buf);
            }
        }
    }

    /// The canvases beside the current one that are shown as one flat picture, as their layers do not fit on the graphics
    /// card with those of canvases used later. One just left keeps its layers, for coming back.
    pub(super) fn flat_on_board(&self) -> Vec<u32> {
        crate::platform::memory::total().map_or(vec![], |memory| self.flat_on_board_in(memory / LAYERS_PART))
    }
    pub(super) fn flat_on_board_in(&self, share: usize) -> Vec<u32> {
        let mut ids = self.by_use();
        ids.retain(|id| Some(*id) != self.canvases.cur);
        let takes: Vec<usize> = ids.iter().map(|id| self.canvases.docs.get(id).map_or(0, Doc::layers_bytes)).collect();
        let now = crate::util::time::unix_now();
        let left = |id: &u32| now - self.canvases.used.get(id).copied().unwrap_or(0) > GPU_STACK_IDLE.as_secs() as i64;
        let kept = shares(&takes, share);
        ids.into_iter().zip(takes).zip(kept).filter(|((id, takes), kept)| kept < takes && left(id)).map(|((id, _), _)| id).collect()
    }
}

impl Doc {
    /// What the layers take on the graphics card (`gpu_stack`), about.
    fn layers_bytes(&self) -> usize {
        let (w, h) = (self.buf.w.max(0) as usize, self.buf.h.max(0) as usize);
        w * h * 4 * self.stack.list.len() + gpu_stack::targets_bytes(w as u64, h as u64, 0) as usize
    }

    /// The canvas as one flat picture, its layers off the graphics card. None while that picture is not ready (`show`
    /// draws it until then), and for a canvas whose shown picture is not the one it gives away.
    pub(super) fn show_flat(&mut self, gpu: &Gpu) -> Option<eframe::wgpu::TextureView> {
        self.stack.same_size(self.buf.w, self.buf.h);
        if self.stack.simple() || self.stack.shows_mask() || self.stack.has_guides() {
            return None;
        }
        let whole = self.refresh_view_until(Instant::now() + PUBLISH_SLICE);
        if self.shown_on_gpu || self.shown_at.is_none() {
            if !whole {
                return None;
            }
            // The texture missed what the GPU drew.
            if let Some(view) = &mut self.view {
                view.dirty = Some(view.full());
            }
            self.shown_on_gpu = false;
        }
        self.layers_gpu = None;
        self.shown_at = Some(Instant::now());
        self.gpu.sync(&gpu.device, &gpu.queue, self.view.as_mut()?);
        Some(self.gpu.view.clone())
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/thrift/tests.rs"]
mod tests;
