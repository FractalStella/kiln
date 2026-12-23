//! The Export card: the shared one, short. Everything else about the font is in the Font panel.
use super::*;

impl FontTab {
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui) {
        use crate::ui::export_card::{self, ExportCard, Format};
        let drawn = self.masks.len();
        let card = ExportCard::new("font", "A font file that installs like any other and works in games and on the web");
        let pressed = card.nothing_when(drawn == 0, "Draw a character first").show(ui, |ui, end| {
            export_card::name_row(ui, &mut self.doc.name, "Font name");
            let filled = if self.doc.fallback { ", the rest from the fallback font" } else { "" };
            let about = crate::util::text::pl(format!("Works everywhere. {drawn} character(s) drawn{filled}"));
            export_card::formats(ui, &mut (), &[Format::new((), "TrueType font (.ttf)", &about)]);
            end.main("Export .ttf…");
        });
        if pressed {
            self.todo.push("ttf");
        }
    }
}
