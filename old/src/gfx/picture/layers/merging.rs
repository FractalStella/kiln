//! Merging layers into one, and its undo and redo: the layers that go wait in "Bring back", tied to the step by `Merge`.
use super::super::buf::PixBuf;
use super::settings::Meta;
use super::{Dropped, Layer, Look, Merge, Only, Stack};

impl Stack {
    /// The layer a clipped layer `k` is clipped to: the nearest unclipped entry under it in its folder, None when every one is
    /// clipped, and then nothing of `k` shows.
    pub fn clip_base_of(&self, k: usize) -> Option<usize> {
        let parent = self.list[k].parent;
        (0..k).rev().find(|&j| self.list[j].parent == parent && !self.list[j].clipped)
    }
    pub(super) fn look_of(&self, k: usize) -> Look {
        let l = &self.list[k];
        Look { at: k, parent: l.parent, shown: l.shown, opacity: l.opacity, mode: l.mode, tint_on: l.tint_on, clipped: l.clipped }
    }
    /// Gives layer `uid` the place and settings of `look`; the current layer stays current.
    fn put_look(&mut self, uid: u32, look: Look) {
        let Some(k) = self.index_of(uid) else { return };
        let current = self.list[self.active].uid;
        let mut l = self.list.remove(k);
        (l.parent, l.shown, l.opacity, l.mode, l.tint_on, l.clipped) =
            (look.parent, look.shown, look.opacity, look.mode, look.tint_on, look.clipped);
        self.list.insert(look.at.min(self.list.len()), l);
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
    }
    /// Why layer `k` can't merge into the one below, None when it can: that takes a layer right under it, in the same
    /// folder, whose pixels are not locked.
    pub fn merge_down_why_not(&self, k: usize) -> Option<&'static str> {
        let Some(layer) = self.list.get(k) else { return Some("there is no layer") };
        if layer.folder {
            return Some("a folder becomes one layer with Convert to layer");
        }
        if layer.guide {
            return Some("this layer is only a guide");
        }
        if !layer.merges() {
            return Some("this layer has no paint");
        }
        match k.checked_sub(1).map(|b| &self.list[b]).filter(|b| b.parent == layer.parent) {
            None => Some("nothing is below it in this folder"),
            Some(below) if below.folder => Some("a folder is below it, not a layer"),
            Some(below) if below.guide => Some("the layer below is only a guide"),
            Some(below) if !below.has_pixels() => Some("the layer below has no paint"),
            Some(below) if below.lock_pixels => Some("the layer below has its pixels locked"),
            Some(_) => None,
        }
    }
    /// The layers `at` (indices, bottom first) from the lowest with pixels on: that one takes the picture, and a correction
    /// under it has nothing of theirs to change.
    fn from_pixels(&self, mut at: Vec<usize>) -> Vec<usize> {
        let low = at.iter().position(|&k| self.list[k].has_pixels()).unwrap_or(at.len());
        at.split_off(low)
    }
    /// The indices of the layers `uids` that a merge takes, bottom first.
    fn mergeable(&self, uids: &[u32]) -> Vec<usize> {
        self.from_pixels((0..self.list.len()).filter(|&k| uids.contains(&self.list[k].uid) && self.list[k].merges()).collect())
    }
    /// Why the picked layers `uids` can't merge into one, None when they can.
    pub fn merge_picks_why_not(&self, uids: &[u32]) -> Option<&'static str> {
        let at = self.mergeable(uids);
        match at.first() {
            Some(&low) if at.len() > 1 && self.list[low].lock_pixels => Some("the lowest picked layer has its pixels locked"),
            Some(_) if at.len() > 1 => None,
            _ => Some("pick two or more layers with paint (folders become one with Convert to layer)"),
        }
    }
    /// Merges the picked layers `uids` into the lowest of them.
    pub fn merge_picks(&mut self, live: &mut PixBuf, uids: &[u32]) {
        self.merge_many(live, &self.mergeable(uids));
    }
    pub fn merge_down(&mut self, live: &mut PixBuf) {
        if self.merge_down_why_not(self.active).is_some() {
            return;
        }
        self.merge_many(live, &[self.active - 1, self.active]);
    }
    /// What a picture of the layers `at` takes: them and the folders between them and their deepest common folder,
    /// which comes with it (merges, and the picked layers Colour range reads).
    pub(super) fn only(&self, at: &[usize]) -> (u32, Only) {
        let lca = self.common_folder(at);
        let mut keep = vec![false; self.list.len()];
        for &k in at {
            keep[k] = true;
            let mut p = self.list[k].parent;
            while p != lca
                && let Some(f) = self.index_of(p)
            {
                keep[f] = true;
                p = self.list[f].parent;
            }
        }
        (lca, Only { keep, open_base: None })
    }
    /// Merges the layers at `at` (QA-0151) into the lowest of them, which then holds exactly what they showed
    /// together: their masks, colours, effects, corrections, clipping and the settings of the folders they are in baked in, as a
    /// Normal layer at full opacity in the deepest folder holding them all (a clipped lowest layer stays clipped to
    /// its base). The others, and folders left empty, are removed; Undo gives them all back, and so does "Bring
    /// back". Layers in between that are not listed keep their place. Nothing merges into a layer with locked pixels.
    pub fn merge_many(&mut self, live: &mut PixBuf, at: &[usize]) {
        let mut at: Vec<usize> = at.iter().copied().filter(|k| self.list.get(*k).is_some_and(Layer::merges)).collect();
        at.sort_unstable();
        at.dedup();
        let at = self.from_pixels(at);
        let Some(&low) = at.first() else { return };
        if at.len() < 2 || self.list[low].lock_pixels {
            return;
        }
        self.track(true);
        self.edit_mask(live, false);
        let (lca, mut only) = self.only(&at);
        // A clipped lowest layer stays clipped when every merged layer is clipped to the same base beside it.
        let base = self.clip_base_of(low);
        let keep_clip = at.iter().all(|&k| self.list[k].clipped && self.list[k].parent == lca && self.clip_base_of(k) == base);
        only.open_base = if keep_clip { base } else { None };
        let out = self.composed(live, &self.level_nodes(lca), Some(&only));
        // The folders between the lowest layer and `lca`, innermost first: it leaves them.
        let mut wrappers = vec![];
        let mut p = self.list[low].parent;
        while p != lca
            && let Some(f) = self.index_of(p)
        {
            wrappers.push(p);
            p = self.list[f].parent;
        }
        self.switch(live, low);
        let before = self.look_of(low);
        // The lowest layer takes the picture's pixels, so its settings no longer describe them.
        let low_set = self.drop_settings(low);
        let low_mask = self.bake_mask_into(low, &mut []);
        let low_fx = self.fx_off(low);
        live.replace_all(live.w, live.h, out);
        self.wrote();
        // Folders whose every entry is merged (or is such a folder) go with the merged layers.
        let mut gone = vec![false; self.list.len()];
        for &k in &at[1..] {
            gone[k] = true;
        }
        for f in 0..self.list.len() {
            if self.list[f].folder && only.keep[f] && self.block(f).all(|j| j == f || j == low || gone[j]) {
                gone[f] = true;
            }
        }
        let mut groups = vec![];
        for k in (0..self.list.len()).rev() {
            if gone[k] {
                groups.push((k, vec![self.list.remove(k)]));
            }
        }
        groups.reverse();
        let away = groups.iter().map(|(k, l)| (*k, Meta::of(&l[0]))).collect();
        self.keep_removed(groups);
        // Out of the folders it baked: just under the outermost one that is left, or where it is when none is.
        let to = wrappers.iter().rev().find_map(|&uid| self.index_of(uid)).map_or(low, |f| self.block(f).start);
        let uid = self.list[low].uid;
        let after = Look { at: to, parent: lca, shown: true, opacity: 1.0, mode: 0, tint_on: false, clipped: keep_clip };
        self.put_look(uid, after);
        self.merges.push(Merge { pos: self.history.len() - 1, gone: away, low_mask, low_fx, low_set, look: Some((uid, before, after)) });
        self.resync();
        live.dirty = Some(live.full());
        live.version += 1;
    }
    /// Merge visible (QA-0151): every shown layer, outside hidden folders, into the lowest shown one.
    pub fn merge_visible(&mut self, live: &mut PixBuf) {
        let mut shown: Vec<usize> =
            (0..self.list.len()).filter(|k| self.list[*k].shown && self.list[*k].merges() && !self.hidden_by_folder(*k)).collect();
        // With frames, only this frame's: the layers behind every frame would leave the others.
        if let Some(f) = self.frame_at() {
            let uid = self.list[f].uid;
            shown.retain(|k| self.is_inside(*k, uid));
        }
        self.merge_many(live, &shown);
    }
    /// Turns layer `k` into an ordinary layer (its pixels no longer match its fill, text, wire or flats settings); the uid
    /// and the settings it had, for undo. None when it had none.
    pub(super) fn drop_settings(&mut self, k: usize) -> Option<Dropped> {
        let l = &mut self.list[k];
        let had = (l.uid, l.fill.take(), l.text.take(), l.linked.take(), l.flats.take(), l.decal.take());
        (had.1.is_some() || had.2.is_some() || had.3.is_some() || had.4.is_some() || had.5.is_some()).then_some(had)
    }
    /// Undo of a merge: its layers come back from "Bring back", or from `limbo` when an undo of Bring back put them
    /// there.
    pub(super) fn unmerge(&mut self, live: &PixBuf, pos: usize) {
        let Some(m) = self.merges.iter().find(|m| m.pos == pos) else { return };
        if let Some((uid, mask)) = m.low_mask
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.use_mask(mask, live.w, live.h);
        }
        if let Some((uid, fx)) = m.low_fx
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.effects = fx;
        }
        if let Some((uid, fill, text, linked, flats, decal)) = m.low_set.clone()
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.fill = fill;
            l.text = text;
            l.linked = linked;
            l.flats = flats;
            l.decal = decal;
        }
        let (look, gone) = (m.look, m.gone.clone());
        if let Some((uid, before, _)) = look {
            self.put_look(uid, before);
        }
        if gone.is_empty() {
            return;
        }
        let current = self.list[self.active].uid;
        for (at, settings) in gone {
            if let Some(mut l) = self.take_away(settings.uid) {
                settings.put(&mut l);
                self.list.insert(at.min(self.list.len()), l);
            }
        }
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
        self.tidy();
    }
    /// Redo of a merge: the layers go out again.
    pub(super) fn remerge(&mut self, live: &PixBuf, pos: usize) {
        let Some(m) = self.merges.iter().find(|m| m.pos == pos) else { return };
        if let Some((uid, _)) = m.low_mask
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            l.use_mask(0, live.w, live.h);
        }
        if let Some((uid, _)) = m.low_fx
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            (l.effects.outline.on, l.effects.shadow.on, l.effects.glow.on) = (false, false, false);
        }
        if let Some((uid, ..)) = m.low_set
            && let Some(l) = self.list.iter_mut().find(|l| l.uid == uid)
        {
            (l.fill, l.text, l.linked, l.flats, l.decal) = (None, None, None, None, None);
        }
        let look = m.look;
        let out: Vec<usize> = (0..self.list.len()).rev().filter(|k| m.took(self.list[*k].uid)).collect();
        let current = self.list[self.active].uid;
        let mut groups: Vec<(usize, Vec<Layer>)> = out.into_iter().map(|k| (k, vec![self.list.remove(k)])).collect();
        groups.reverse();
        if !groups.is_empty() {
            self.keep_removed(groups);
        }
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
        if let Some((uid, _, after)) = look {
            self.put_look(uid, after);
        }
    }
}
