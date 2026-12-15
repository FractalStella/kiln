//! Layer masks (QA-0194): a grey picture per layer or folder that hides the layer where it is dark, as in Photoshop,
//! Clip Studio and Krita. Painting on a mask swaps it into the live buffer, so every paint tool, filter and undo
//! works on it unchanged; the layer's own pixels wait in `buf` meanwhile.
use super::super::buf::PixBuf;
use super::{Layer, Merge, Stack};

/// How much a mask pixel shows its layer, 0 (hidden) to 255 (shown): its lightness times its alpha, so the eraser
/// hides like black paint (Krita).
pub fn mask_value(p: &[u8]) -> u8 {
    // Rec. 601 luma weights, in thousandths, as `tinted`.
    let light = (299 * p[0] as u32 + 587 * p[1] as u32 + 114 * p[2] as u32) / 1000;
    (light * p[3] as u32 / 255) as u8
}

/// A mask's pixels made from one value per pixel (opaque grey).
pub fn values_to_mask(values: &[u8]) -> Vec<u8> {
    values.iter().flat_map(|&v| [v, v, v, 255]).collect()
}

/// Two per-pixel coverages multiplied; either may be missing.
pub(super) fn times(a: Option<Vec<u8>>, b: Option<Vec<u8>>) -> Option<Vec<u8>> {
    match (a, b) {
        (Some(mut a), Some(b)) => {
            for (x, y) in a.iter_mut().zip(b) {
                *x = ((*x as u32 * y as u32) / 255) as u8;
            }
            Some(a)
        }
        (a, b) => a.or(b),
    }
}

impl Layer {
    /// Moves the mask between kept and put away so it matches `masked` (after undo or redo changed `masked`); a mask
    /// that comes back with nothing kept is all white.
    pub(super) fn settle_mask(&mut self, w: i32, h: i32) {
        if self.masked && self.mask.is_none() {
            let white = || PixBuf::new(w, h, vec![255; (w * h * 4) as usize]);
            self.mask = Some(self.mask_away.take().unwrap_or_else(white));
        } else if !self.masked && self.mask.is_some() {
            self.mask_away = self.mask.take();
        }
    }
}

impl Stack {
    /// True while the current layer's mask is what the tools paint on.
    pub fn editing_mask(&self) -> bool {
        self.mask_edit
    }
    /// Paint tools leave the current target alone: locked pixels, or a fill or text layer's pixels (its mask takes paint).
    pub fn refuses_paint(&self) -> bool {
        let l = &self.list[self.active];
        l.lock_pixels || ((l.fill.is_some() || l.text.is_some()) && !self.mask_edit)
    }
    /// The mask of layer `k`, wherever it is now.
    pub fn mask_px<'a>(&'a self, k: usize, live: &'a PixBuf) -> Option<&'a PixBuf> {
        if !self.list[k].masked {
            return None;
        }
        if k == self.active && self.mask_edit { Some(live) } else { self.list[k].mask.as_ref() }
    }
    /// The mask of layer `k` at byte offset `i`, when it has one that is on.
    pub(super) fn mask_seen(&self, k: usize, live: &PixBuf, i: usize) -> Option<u8> {
        if !self.list[k].mask_on {
            return None;
        }
        self.mask_px(k, live)?.px.get(i..i + 4).map(mask_value)
    }
    /// The values of layer `k`'s mask, one per pixel, when it has one that is on.
    pub fn mask_values(&self, k: usize, live: &PixBuf) -> Option<Vec<u8>> {
        if !self.list[k].mask_on {
            return None;
        }
        Some(self.mask_px(k, live)?.px.chunks_exact(4).map(mask_value).collect())
    }
    /// A new buffer with layer `k`'s mask (for copies of the layer).
    pub(super) fn mask_copy(&self, k: usize, live: &PixBuf) -> Option<PixBuf> {
        self.mask_px(k, live).map(|b| PixBuf::new(b.w, b.h, b.px.clone()))
    }
    /// Every buffer stored in the list (pixels, masks, put-away masks), not the live one: for whole-canvas changes
    /// such as resize and crop.
    pub fn stored_bufs(&mut self) -> impl Iterator<Item = &mut PixBuf> {
        self.list.iter_mut().flat_map(|l| [l.buf.as_mut(), l.mask.as_mut(), l.mask_away.as_mut()]).flatten()
    }
    /// Paints on the current layer's mask (`on`) or on its pixels. False when it has no mask to paint on.
    pub fn edit_mask(&mut self, live: &mut PixBuf, on: bool) -> bool {
        if on == self.mask_edit {
            return true;
        }
        let a = self.active;
        let incoming = if on {
            if !self.list[a].masked {
                return false;
            }
            self.list[a].mask.take()
        } else {
            self.list[a].buf.take()
        };
        let Some(mut incoming) = incoming else { return false };
        live.end();
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        incoming.version = live.version + 1;
        let outgoing = std::mem::replace(live, incoming);
        if on {
            self.list[a].buf = Some(outgoing);
        } else {
            self.list[a].mask = Some(outgoing);
            self.mask_view = false;
        }
        self.mask_edit = on;
        true
    }
    /// Gives the current layer a mask (`values`, one per pixel; None shows everything) and paints on it next, as
    /// Photoshop does. A layer that has one keeps it.
    pub fn add_mask(&mut self, live: &mut PixBuf, values: Option<Vec<u8>>) {
        self.edit_mask(live, false);
        let n = (live.w * live.h) as usize;
        let values = values.filter(|v| v.len() == n).unwrap_or_else(|| vec![255; n]);
        let l = &mut self.list[self.active];
        if l.masked {
            return;
        }
        l.masked = true;
        l.mask_on = true;
        l.mask = Some(PixBuf::new(live.w, live.h, values_to_mask(&values)));
        l.mask_away = None;
        self.edit_mask(live, true);
    }
    /// Takes the current layer's mask away (undo brings it back).
    pub fn delete_mask(&mut self, live: &mut PixBuf) {
        self.edit_mask(live, false);
        let l = &mut self.list[self.active];
        l.masked = false;
        l.mask_away = l.mask.take();
    }
    /// Bakes layer `low`'s mask (when on) into `out`, its pixels, and puts the mask away; the layer's uid when it had
    /// one. `low` must be the current layer, not on its mask.
    pub(super) fn bake_mask_into(&mut self, low: usize, out: &mut [u8]) -> Option<u32> {
        if !self.list[low].masked {
            return None;
        }
        let l = &mut self.list[low];
        if l.mask_on
            && let Some(m) = &l.mask
        {
            for (p, q) in out.chunks_exact_mut(4).zip(m.px.chunks_exact(4)) {
                p[3] = ((p[3] as u32 * mask_value(q) as u32) / 255) as u8;
            }
        }
        l.masked = false;
        l.mask_away = l.mask.take();
        Some(l.uid)
    }
    /// Apply mask: the current layer keeps only what its mask shows and the mask goes, as one undo step. A folder has
    /// no pixels to bake it into, so its mask just goes.
    pub fn apply_mask(&mut self, live: &mut PixBuf) {
        self.edit_mask(live, false);
        let a = self.active;
        if !self.list[a].masked {
            return;
        }
        if self.list[a].folder {
            self.delete_mask(live);
            return;
        }
        self.track(true);
        let mut out = live.px.clone();
        let low_mask = self.bake_mask_into(a, &mut out);
        live.replace_all(live.w, live.h, out);
        self.wrote();
        self.merges.push(Merge { pos: self.history.len() - 1, uids: vec![], low_mask, low_fx: None });
        self.resync();
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/mask/tests.rs"]
mod tests;
