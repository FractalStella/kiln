//! Copy canvas (QA-0133): the picture as every visible layer shows it goes onto the system clipboard, so it can be
//! pasted into a chat or another program without a screenshot. Ctrl+Shift+C, as "Copy merged" in painting apps.
use super::{Doc, Paint, PixBuf, lasso};
use crate::modules::{Level, notify};

impl Paint {
    /// Copies the selected area of all visible layers, or the whole canvas when nothing is selected.
    pub(super) fn copy_canvas(&mut self, doc: &Doc) {
        let seen = PixBuf::new(doc.buf.w, doc.buf.h, doc.stack.flat(&doc.buf));
        let area = self.pick.sel.unwrap_or(seen.full());
        let picture = lasso::crop(&seen, area, self.active_shape().as_ref());
        match crate::platform::clipboard::copy_image(picture.w as usize, picture.h as usize, picture.d) {
            Ok(()) => notify(
                Level::Success,
                if self.pick.sel.is_some() { "Copied the selected area to the clipboard" } else { "Copied the canvas to the clipboard" },
            ),
            Err(e) => notify(Level::Warn, format!("Could not copy the canvas: {e:#}")),
        }
    }
}
