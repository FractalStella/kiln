//! The sheet in Paint: it opens there with its layers, and what is painted there comes back as steps of the scene.
use super::Modelling;
use crate::modules::{
    mailbox,
    model::doc::Id,
    sheet_link::{self, ToPaint},
};

impl Modelling {
    pub(super) fn open_in_paint(&mut self) {
        self.give_up();
        let Some(sheet) = self.sheet() else { return self.refused = Some("Make a sheet first: New sheet, under Sheets") };
        self.view.paintings.follow(self.work.doc());
        let name = self.work.doc().sheet(sheet).map(|s| s.name.clone()).unwrap_or_default();
        let Some((painting, lent)) = self.view.paintings.lent(sheet) else { return };
        let layers = painting.stack.copied(&painting.live, &mut lent.shares, true);
        mailbox::send(ToPaint { from: lent.link(), name, layers });
        crate::modules::request_tab("paint");
    }
    /// Takes what was painted in Paint, also while this screen does not show, so that a save has it.
    pub(in super::super) fn take_painted(&mut self) {
        let sheets: Vec<Id> = self.work.doc().sheets().iter().map(|s| s.id).collect();
        for sheet in sheets {
            let came = self.view.paintings.lent(sheet).and_then(|(_, lent)| sheet_link::came_back(&lent.link()));
            let Some(layers) = came else { continue };
            self.give_up();
            self.view.paintings.follow(self.work.doc());
            let Some((painting, lent)) = self.view.paintings.lent(sheet) else { continue };
            if layers.size() != painting.size() {
                self.refused = Some("The canvas in Paint has another size now, so the sheet no longer follows it");
                continue;
            }
            let Some(taken) = painting.take_over(layers, &mut lent.shares) else { continue };
            self.note_painted(sheet, "Paint in Paint");
            if taken.is_clash {
                self.refused = Some("A layer was painted in Paint and here: Paint's shows now, Undo brings back yours");
            }
        }
    }
}
