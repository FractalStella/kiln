//! A folder for each comic panel (QA-0303): what is in it shows only inside that panel. The folder's mask is the panel's
//! shape. It follows the Panels layer by itself and is never an undo step of its own: undoing the panels' change makes
//! the mask again.
use super::*;
use crate::gfx::lettering::panels::Sheet;

/// What a panel folder's mask was last made from.
#[derive(Clone, PartialEq)]
pub(super) struct Made {
    pts: Vec<[f32; 2]>,
    round: f32,
    wobble: f32,
    line: f32,
    size: (i32, i32),
    mask: u32,
}

fn mask_of(sheet: &Sheet, n: usize, w: i32, h: i32) -> Vec<u8> {
    values_to_mask(&sheet.inside(n, w, h))
}

impl Stack {
    /// The Panels layer that folder `k` follows: the nearest one above it, beside it, that has its panel.
    fn sheet_over(&self, k: usize) -> Option<(&Sheet, usize)> {
        let folder = &self.list[k];
        self.list[k + 1..].iter().filter(|l| l.parent == folder.parent).find_map(|l| {
            let sheet = l.text.as_ref()?.sheet.as_ref()?;
            Some((sheet, sheet.panels.iter().position(|p| p.id == folder.panel)?))
        })
    }

    /// The folder of panel `id` of the current Panels layer.
    pub fn panel_folder(&self, id: u32) -> Option<usize> {
        let sheet = &self.list[self.active];
        (0..self.active).rev().find(|&k| self.list[k].folder && self.list[k].panel == id && self.list[k].parent == sheet.parent)
    }

    /// Makes a folder under the current Panels layer for each of its panels numbered in `ids` that has none, the first
    /// panel on top. The Panels layer stays current.
    pub fn add_panel_folders(&mut self, live: &mut PixBuf, ids: &[u32]) {
        let Some(sheet) = self.list[self.active].text.as_ref().and_then(|t| t.sheet.clone()) else { return };
        self.edit_mask(live, false);
        let parent = self.list[self.active].parent;
        let mut folders = vec![];
        for (n, p) in sheet.panels.iter().enumerate().rev() {
            if !ids.contains(&p.id) || self.panel_folder(p.id).is_some() {
                continue;
            }
            self.next += 1;
            let mut folder = Layer::plain(self.next, format!("Panel {}", n + 1));
            (folder.folder, folder.parent, folder.panel) = (true, parent, p.id);
            folder.buf = Some(PixBuf::new(live.w, live.h, vec![0; live.px.len()]));
            folder.give_mask(PixBuf::new(live.w, live.h, mask_of(&sheet, n, live.w, live.h)));
            folders.push(folder);
        }
        let added = folders.len();
        let at = self.active;
        self.list.splice(at..at, folders);
        self.active += added;
        live.dirty = Some(live.full());
        live.version += 1;
    }

    /// Makes the mask of every panel folder whose panel changed (moved, cut, reshaped, the canvas resized, or an undo).
    pub fn clip_panels(&mut self, live: &mut PixBuf) {
        let (w, h) = (live.w, live.h);
        for k in 0..self.list.len() {
            let l = &self.list[k];
            // A mask being painted on waits until it is left.
            if !l.folder || l.panel == 0 || !l.masked() || (k == self.active && self.editing_mask()) {
                continue;
            }
            let Some((sheet, n)) = self.sheet_over(k) else { continue };
            let made = Made {
                pts: sheet.panels[n].pts.clone(),
                round: sheet.round,
                wobble: sheet.wobble,
                line: sheet.line,
                size: (w, h),
                mask: l.mask_id,
            };
            if l.panel_made.as_ref() == Some(&made) {
                continue;
            }
            let px = mask_of(sheet, n, w, h);
            let l = &mut self.list[k];
            let id = l.mask_id;
            if let Some((_, mask)) = l.masks.iter_mut().find(|(m, _)| *m == id) {
                mask.put_tile(Rect::new(0, 0, w, h), &px);
                l.panel_made = Some(made);
                live.dirty = Some(live.full());
                live.version += 1;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/panel_folders/tests.rs"]
mod tests;
