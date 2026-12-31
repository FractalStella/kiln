//! Canvases that are the sheet of a model: they open with its layers, and it follows what is painted here.
use super::*;
use crate::gfx::picture::layers::Shares;
use crate::modules::{
    mailbox,
    sheet_link::{self, SheetLink, ToPaint},
};

pub(super) struct Sheet {
    of: SheetLink,
    shares: Shares,
}
impl Sheet {
    pub(super) fn send(&self, d: &Doc) {
        sheet_link::send_back(self.of, d.stack.copied(&d.buf, &self.shares));
    }
}

impl Paint {
    /// Opens the sheets that a model sent, or brings the open ones up to date.
    pub(super) fn take_sheets(&mut self, cx: &mut TabCtx) {
        for sent in mailbox::receive() {
            self.open_sheet(cx, sent);
        }
    }
    fn open_sheet(&mut self, cx: &mut TabCtx, ToPaint { from, name, layers }: ToPaint) {
        let open = self.canvases.sheets.iter().find(|(_, s)| s.of == from).map(|(id, _)| *id);
        if let Some(id) = open
            && let (Some(d), Some(s)) = (self.canvases.docs.get_mut(&id), self.canvases.sheets.get_mut(&id))
            && (d.buf.w, d.buf.h) == layers.size()
        {
            d.stack.track(true);
            d.stack.take_over(&mut d.buf, layers, &mut s.shares);
            d.stack.track(true);
            d.push_at.set(Some(Instant::now()));
            return self.select_tex(id);
        }
        // One that has another size now is a canvas of its own from here on.
        self.canvases.sheets.retain(|_, s| s.of != from);
        let (stack, buf, shares) = layers.open();
        let id = self.add_tex(cx, &name, buf.w, buf.h, stack.flat(&buf));
        let rev = cx.shared.texture(id).map_or(0, |t| t.rev);
        let doc = self.doc_from(id, rev, stack, buf);
        self.canvases.docs.insert(id, doc);
        self.canvases.sheets.insert(id, Sheet { of: from, shares });
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/sheets/tests.rs"]
mod tests;
