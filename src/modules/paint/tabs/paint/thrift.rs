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
        ids.sort_by_key(|id| (Some(*id) == self.canvases.cur, self.canvases.used_at(*id), *id));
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

    /// Those of the canvases `beside` the current one that are shown as one flat picture, as their layers do not fit on the
    /// graphics card with those of canvases used later. One just left keeps its layers, for coming back.
    pub(super) fn flat_on_board(&mut self, beside: &[u32]) -> Vec<u32> {
        match crate::platform::memory::total() {
            Some(memory) if self.opts.gpu_drawing => self.flat_on_board_in(beside, memory / LAYERS_PART),
            _ => vec![],
        }
    }
    pub(super) fn flat_on_board_in(&mut self, beside: &[u32], share: usize) -> Vec<u32> {
        let mut ids = self.by_use();
        ids.retain(|id| beside.contains(id));
        let docs = &mut self.canvases.docs;
        let takes = |id: &u32| docs.get_mut(id).map_or(0, |d| gpu_stack::needed_bytes(&mut d.stack, &mut d.buf) as usize);
        let takes: Vec<usize> = ids.iter().map(takes).collect();
        let now = crate::util::time::unix_now();
        let left = |id: &u32| now - self.canvases.used_at(*id) > GPU_STACK_IDLE.as_secs() as i64;
        let kept = shares(&takes, share);
        ids.into_iter().zip(takes).zip(kept).filter(|((id, takes), kept)| kept < takes && left(id)).map(|((id, _), _)| id).collect()
    }
}

impl Doc {
    /// The canvas as one flat picture, its layers off the graphics card, composed no longer than `until` a frame. Until a
    /// change is composed whole the last picture stays; None when there is none yet (`show` draws it until then), and for
    /// a canvas whose shown picture is not the one it gives away.
    pub(super) fn show_flat(&mut self, gpu: &Gpu, until: Instant) -> Option<eframe::wgpu::TextureView> {
        self.stack.same_size(self.buf.w, self.buf.h);
        if self.stack.simple() || self.stack.shows_mask() || self.stack.has_guides() {
            return None;
        }
        let whole = self.refresh_view_until(until);
        let kept = !self.shown_on_gpu && self.shown_at.is_some() && (self.gpu.w, self.gpu.h) == (self.buf.w, self.buf.h);
        if !whole {
            crate::ui::files::repaint();
            if !kept {
                return None;
            }
        } else {
            let view = self.view.as_mut()?;
            if !kept {
                // The texture missed what the GPU drew.
                view.dirty = Some(view.full());
            }
            self.gpu.sync(&gpu.device, &gpu.queue, view);
        }
        self.shown_on_gpu = false;
        self.layers_gpu = None;
        self.shown_at = Some(Instant::now());
        Some(self.gpu.view.clone())
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/thrift/tests.rs"]
mod tests;
