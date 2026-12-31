//! Layer masks (QA-0194): a grey picture per layer or folder that hides the layer where it is dark.
//! Painting on a mask swaps it into the live buffer, so every paint tool, filter and undo
//! works on it unchanged; the layer's own pixels wait in `buf` meanwhile.
use super::super::buf::PixBuf;
use super::{Layer, Merge, Stack};

/// How much a mask pixel shows its layer, 0 (hidden) to 255 (shown): its lightness times its alpha, so the eraser
/// hides like black paint.
pub fn mask_value(p: &[u8]) -> u8 {
    // Rec. 601 luma weights, in thousandths, as `tinted`.
    let light = (299 * p[0] as u32 + 587 * p[1] as u32 + 114 * p[2] as u32) / 1000;
    (light * p[3] as u32 / 255) as u8
}

/// A mask's pixels made from one value per pixel (opaque grey).
pub fn values_to_mask(values: &[u8]) -> Vec<u8> {
    values.iter().flat_map(|&v| [v, v, v, 255]).collect()
}

impl Layer {
    /// Whether the layer has a mask, on or off.
    pub fn masked(&self) -> bool {
        self.mask_id != 0
    }
    /// The pixels of mask number `id` where this layer keeps them (not while it is painted on).
    pub(super) fn kept_mask(&self, id: u32) -> Option<&PixBuf> {
        self.masks.iter().find(|(n, _)| *n == id).map(|(_, b)| b)
    }
    /// Gives the layer `mask` as a new mask; the one it had is kept for undo.
    pub(super) fn give_mask(&mut self, mask: PixBuf) {
        self.mask_last += 1;
        self.mask_id = self.mask_last;
        self.masks.push((self.mask_id, mask));
    }
    /// Gives this copy of a layer its own copy of the mask, or none.
    pub(super) fn copy_mask(&mut self, mask: Option<PixBuf>) {
        self.mask_id = 0;
        self.masks.clear();
        if let Some(m) = mask {
            self.give_mask(m);
        }
    }
    /// Makes mask number `id` the one in use again, 0 none (undo and redo); a mask with nothing kept is all white.
    pub(super) fn use_mask(&mut self, id: u32, w: i32, h: i32) {
        self.mask_id = id;
        if id != 0 && self.kept_mask(id).is_none() {
            self.masks.push((id, PixBuf::new(w, h, vec![255; (w * h * 4) as usize])));
        }
    }
}

impl Stack {
    /// True while the current layer's mask is what the tools paint on.
    pub fn editing_mask(&self) -> bool {
        self.mask_edit
    }
    /// The number of the mask the tools paint on, 0 while they paint on the layer.
    pub(super) fn edited_mask(&self) -> u32 {
        if self.mask_edit { self.list[self.active].mask_id } else { 0 }
    }
    /// Lets go of the masks taken away that no step, and no change still to be made one, can bring back.
    pub(super) fn prune_masks(&mut self) {
        let away = |l: &Layer| l.masks.iter().any(|(id, _)| *id != l.mask_id);
        if !self.every_layer().any(|l| away(l)) {
            return;
        }
        let steps = self.history.iter().chain(&self.undone).flat_map(|(s, _)| s.masks());
        let merges = self.merges.iter().flat_map(Merge::masks);
        let last = self.last.iter().flatten().map(|m| (m.uid, m.mask_id));
        let needed: std::collections::HashSet<(u32, u32)> = steps.chain(merges).chain(last).collect();
        for l in self.every_layer() {
            let (uid, used) = (l.uid, l.mask_id);
            l.masks.retain(|(id, _)| *id == used || needed.contains(&(uid, *id)));
        }
    }
    /// The mask of layer `k`, wherever it is now.
    pub fn mask_px<'a>(&'a self, k: usize, live: &'a PixBuf) -> Option<&'a PixBuf> {
        if !self.list[k].masked() {
            return None;
        }
        if k == self.active && self.mask_edit { Some(live) } else { self.list[k].kept_mask(self.list[k].mask_id) }
    }
    /// The mask of layer `k` at byte offset `i`, when it has one that is on.
    pub(super) fn mask_seen(&self, k: usize, live: &PixBuf, i: usize) -> Option<u8> {
        if !self.list[k].mask_on {
            return None;
        }
        self.mask_px(k, live)?.px.get(i..i + 4).map(mask_value)
    }
    /// Whether the mask of layer `k` or of a folder it is in hides the pixel at byte offset `i` whole.
    pub(super) fn masked_out(&self, k: usize, live: &PixBuf, i: usize) -> bool {
        let mut at = Some(k);
        // A bound on the walk, in case a broken file loops.
        for _ in 0..self.list.len() {
            let Some(k) = at else { return false };
            if self.mask_seen(k, live, i) == Some(0) {
                return true;
            }
            at = self.index_of(self.list[k].parent);
        }
        false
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
        self.list.iter_mut().flat_map(|l| l.buf.as_mut().into_iter().chain(l.masks.iter_mut().map(|(_, b)| b)))
    }
    /// Paints on the current layer's mask (`on`) or on its pixels. False when it has no mask to paint on.
    pub fn edit_mask(&mut self, live: &mut PixBuf, on: bool) -> bool {
        if on == self.mask_edit {
            return true;
        }
        let a = self.active;
        if on && self.panel_mask(a) {
            return false;
        }
        let incoming = if on {
            let l = &mut self.list[a];
            let at = l.masks.iter().position(|(id, _)| *id == l.mask_id);
            at.map(|at| l.masks.remove(at).1)
        } else {
            self.list[a].buf.take()
        };
        let Some(mut incoming) = incoming else { return false };
        live.end();
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        let outgoing = std::mem::replace(live, incoming);
        if on {
            self.list[a].buf = Some(outgoing);
        } else {
            let l = &mut self.list[a];
            l.masks.push((l.mask_id, outgoing));
            self.mask_view = false;
        }
        self.mask_edit = on;
        self.lend_colours(live);
        true
    }
    /// Gives the current layer a mask (`values`, one per pixel; None shows everything) and paints on it next.
    /// A layer that has one keeps it.
    pub fn add_mask(&mut self, live: &mut PixBuf, values: Option<Vec<u8>>) {
        self.edit_mask(live, false);
        let n = (live.w * live.h) as usize;
        let values = values.filter(|v| v.len() == n).unwrap_or_else(|| vec![255; n]);
        let l = &mut self.list[self.active];
        if l.masked() {
            return;
        }
        l.mask_on = true;
        l.give_mask(PixBuf::new(live.w, live.h, values_to_mask(&values)));
        self.edit_mask(live, true);
    }
    /// Takes the current layer's mask away (undo brings it back).
    pub fn delete_mask(&mut self, live: &mut PixBuf) {
        if self.panel_mask(self.active) {
            return;
        }
        self.edit_mask(live, false);
        self.list[self.active].mask_id = 0;
    }
    /// Bakes layer `low`'s mask (when on) into `out`, its pixels, and puts the mask away; the layer's uid and the
    /// mask's number when it had one. `low` must be the current layer, not on its mask.
    pub(super) fn bake_mask_into(&mut self, low: usize, out: &mut [u8]) -> Option<(u32, u32)> {
        if !self.list[low].masked() {
            return None;
        }
        let l = &mut self.list[low];
        if l.mask_on
            && let Some(m) = l.kept_mask(l.mask_id)
        {
            for (p, q) in out.chunks_exact_mut(4).zip(m.px.chunks_exact(4)) {
                p[3] = ((p[3] as u32 * mask_value(q) as u32) / 255) as u8;
            }
        }
        Some((l.uid, std::mem::take(&mut l.mask_id)))
    }
    /// Apply mask: the current layer keeps only what its mask shows and the mask goes, as one undo step. A folder has
    /// no pixels to bake it into, so its mask just goes; a correction layer keeps its mask, which says where it works.
    pub fn apply_mask(&mut self, live: &mut PixBuf) {
        self.edit_mask(live, false);
        let a = self.active;
        if !self.list[a].masked() || self.list[a].correction.is_some() {
            return;
        }
        if self.list[a].folder {
            self.delete_mask(live);
            return;
        }
        self.track(true);
        // The pixels no longer match a fill, text, linked or flats layer's settings: made again from them, they would lose the mask.
        let low_set = self.drop_settings(a);
        let mut out = live.px.clone();
        let low_mask = self.bake_mask_into(a, &mut out);
        live.replace_all(live.w, live.h, out);
        self.wrote();
        self.merges.push(Merge { pos: self.history.len() - 1, gone: vec![], low_mask, low_fx: None, low_set, look: None });
        self.resync();
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/mask/tests.rs"]
mod tests;
