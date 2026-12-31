//! The sheet in Paint: it opens there with its layers, and what is painted there comes back as steps of the scene.
use super::Modelling;
use crate::modules::{
    mailbox,
    model::doc::Id,
    sheet_link::{FromPaint, SheetLink, ToPaint},
};

impl Modelling {
    pub(super) fn open_in_paint(&mut self) {
        self.give_up();
        let Some(sheet) = self.sheet() else { return self.refused = Some("Make a sheet first: New sheet, under Sheets") };
        self.view.paintings.follow(self.work.doc());
        let name = self.work.doc().sheet(sheet).map(|s| s.name.clone()).unwrap_or_default();
        let Some(painting) = self.view.paintings.get(sheet) else { return };
        let layers = painting.stack.copied(&painting.live, self.texture.shares.entry(sheet).or_default());
        mailbox::send(ToPaint { from: SheetLink { model: self.link, sheet }, name, layers });
        crate::modules::request_tab("paint");
    }
    /// Takes what was painted in Paint, also while this screen does not show, so that a save has it.
    pub(in super::super) fn take_painted(&mut self) {
        let link = self.link;
        let came = mailbox::receive_if(|m: &FromPaint| m.to.model == link);
        for FromPaint { to, layers } in came {
            let sheet: Id = to.sheet;
            if self.work.doc().sheet(sheet).is_none() {
                continue;
            }
            self.give_up();
            self.view.paintings.follow(self.work.doc());
            let Some(painting) = self.view.paintings.get_mut(sheet) else { continue };
            if !painting.take_over(layers, self.texture.shares.entry(sheet).or_default()) {
                self.refused = Some("The canvas in Paint has another size now, so the sheet no longer follows it");
                continue;
            }
            painting.touch();
            painting.stack.track(true);
            self.note_painted(sheet, "Paint in Paint");
        }
    }
}
