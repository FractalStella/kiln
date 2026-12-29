//! Home, until the real one moves: a plain list of the modules.
use egui::{Frame, ScrollArea, Ui};
use kiln_controls::Button;
use kiln_controls::message::Card;
use kiln_look::Icon;
use kiln_look::colours::ACCENT;
use kiln_look::sizes::gap;
use kiln_window::{Kind, Request, Requests};

/// Draws a button for each module of `kinds`. `can_search`: the search finds something, also when nothing is here.
pub fn show(ui: &mut Ui, kinds: &[&'static Kind], can_search: bool, kiln: &mut Requests) {
    if kinds.is_empty() {
        let card = Card::new(Icon::Flame, ACCENT, "Nothing here yet", "The modules of Kiln come back one after the other.");
        let card = if can_search { card.action_with_icon(Icon::Search, "Search") } else { card };
        if card.show(ui, ui.max_rect()).is_some() {
            kiln.ask(Request::Search);
        }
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
