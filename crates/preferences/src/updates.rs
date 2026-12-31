//! The page "Updates": which versions of Kiln the user hears of. The program looks for them and shows what it finds.
use crate::interface::{Preferences, say};
use egui::Ui;
use kiln_controls::choice::{self, Choice};
use kiln_controls::{Property, section};
use kiln_look::Icon;
use kiln_window::Requests;

/// Draws the page.
pub(crate) fn page(ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
    let ctx = ui.ctx().clone();
    let mut betas = preferences.hears_of_betas();
    section::heading(ui, "New versions");
    let about = format!("You have {}. A button at the top of Kiln says when there is a newer one", preferences.about.version);
    Property::new("Versions to get").about(&about).show(ui, |ui| {
        let list = [
            Choice::new(false, "Finished").with_icon(Icon::Check).tip("Only finished versions"),
            Choice::new(true, "Betas too")
                .with_icon(Icon::Star)
                .tip("Also versions that are still tried out. They come sooner, and can have more faults"),
        ];
        if choice::even_row(ui, &mut betas, &list) {
            say(preferences.hear_of_betas(&ctx, betas), kiln);
        }
    });
}
