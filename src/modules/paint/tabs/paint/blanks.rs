//! Canvases with nothing on them. One made in Paint and never drawn on goes when its tab is closed, with an Undo on the
//! message; the others are only offered, under Blank in the canvas list (gallery.rs).
use super::links::{CANVAS, End};
use super::trash::Gone;
use super::{Paint, layers, timelapse};
use crate::modules::{SharedTex, TabCtx};
use std::hash::{Hash, Hasher};

impl Paint {
    /// A canvas with a step in its history, or that a module which can use it has been shown, is never removed unasked.
    pub(super) fn forget_used(&mut self, cx: &TabCtx) {
        let docs = &self.canvases.docs;
        self.canvases.fresh.retain(|id| {
            !cx.shared.seen_elsewhere(*id) && cx.shared.texture(*id).is_some() && docs.get(id).is_none_or(|d| !d.stack.touched())
        });
    }

    /// Nothing is on the canvas and nothing in Paint hangs on it.
    pub(super) fn is_blank(&self, cx: &TabCtx, id: u32) -> bool {
        let Some(t) = cx.shared.texture(id) else { return false };
        let links = &self.joined.links;
        let end = End::Canvas(id);
        let joined = links.arrows.iter().any(|a| a.from == end || a.to == end)
            || links.roles.contains_key(&id)
            || links.groups.iter().any(|g| g.members.contains(&(id | CANVAS)));
        let aided = self.canvases.refs.get(&id).is_some_and(|r| !r.is_empty())
            || self.rules.guides.get(&id).is_some_and(|g| !g.is_empty())
            || self.rules.old_rulers.get(&id).is_some_and(|r| !r.is_empty());
        let moving = self.canvases.anims.contains_key(&id)
            || self.lapse.timelapse.get(&id).is_some_and(|r| (r.on && !r.auto) || r.frames.len() >= timelapse::MIN_FRAMES)
            || self.live.as_ref().is_some_and(|l| l.doc == id);
        !(joined || aided || moving || self.canvases.linked == Some(id)) && self.nothing_drawn(t)
    }

    /// Every pixel of every layer is empty or paper. Kept until a layer changes, as the list asks in every frame.
    fn nothing_drawn(&self, t: &SharedTex) -> bool {
        let (doc, kept) = (self.canvases.docs.get(&t.id), self.canvases.kept.get(&t.id));
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (t.rev, kept.is_some()).hash(&mut h);
        if let Some(d) = doc {
            d.stack.revision(&d.buf, &mut h);
        }
        let now = h.finish();
        let mut looked = self.canvases.looked.borrow_mut();
        if let Some((_, blank)) = looked.get(&t.id).filter(|(at, _)| *at == now) {
            return *blank;
        }
        // The shared picture first: it settles most canvases without reading their layers.
        let blank = layers::one_colour(&t.rgba)
            && match (doc, kept) {
                (Some(d), _) => d.stack.blank(&d.buf),
                (None, Some(kept)) => {
                    layers::Stack::load(&kept.0, &kept.1, &t.rgba, t.w as i32, t.h as i32).is_some_and(|(stack, buf)| stack.blank(&buf))
                }
                (None, None) => true,
            };
        looked.insert(t.id, (now, blank));
        blank
    }

    /// Removes the canvases closed in the last frame that never had anything on them. Every canvas is back in `docs`
    /// by then.
    pub(super) fn drop_closed_blanks(&mut self, cx: &mut TabCtx) {
        let gone: Vec<Gone> = std::mem::take(&mut self.canvases.closed)
            .into_iter()
            .map(|(id, tab)| Gone { id, tab: Some(tab) })
            .filter(|c| {
                !self.canvases.open.contains(&c.id)
                    && self.canvases.fresh.contains(&c.id)
                    && self.canvases.main != Some(c.id)
                    && self.is_blank(cx, c.id)
            })
            .collect();
        self.take_out(cx, gone, true);
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/blanks/tests.rs"]
pub(super) mod tests;
