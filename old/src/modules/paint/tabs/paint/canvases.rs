//! Canvas bookkeeping: loading, switching, duplicating and publishing the canvases of a Paint tab.
use super::*;

impl Paint {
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
}

/// The longest side of a canvas's small picture.
const THUMB: usize = 84;

