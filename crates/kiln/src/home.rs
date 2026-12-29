//! Home, until the real one moves: a plain list of the modules.
use egui::{Frame, ScrollArea, Ui};
use kiln_controls::{Button, message};
use kiln_look::Icon;
use kiln_look::sizes::gap;
use kiln_window::{Kind, Request, Requests};

/// Draws a button for each module.
pub fn show(ui: &mut Ui, kinds: &[&'static Kind], kiln: &mut Requests) {
    if kinds.is_empty() {
        let about = "Kiln is being rebuilt piece by piece, and its modules come back one after the other. The search finds what is there.";
        message::empty_note(ui, Icon::Flame, "No module has moved here yet", about);
        return;
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        Frame::NONE.inner_margin(gap::XL).show(ui, |ui| {
            for kind in kinds {
                if Button::new(kind.name).with_icon(kind.icon).tip(kind.about).show(ui).clicked() {
                    kiln.ask(Request::Show(kind.id));
                }
            }
        });
    });
}
