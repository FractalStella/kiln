//! The frames of documents with several canvases, each with its name. One with a single canvas has the name of that.
use super::comments::Typed;
use super::laid::{LaidItem, NAME};
use super::stands::things_of;
use super::view::{BoardView, Frame, adds};
use super::{Desk, actions};
use egui::{CursorIcon, FontId, PointerButton, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use kiln_controls::menu::{self, Item};
use kiln_controls::text::one_line;
use kiln_controls::{by_hand, tip};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, SEPARATOR, TEXT, TEXT_SECONDARY};
use kiln_look::fonts::medium;
use kiln_look::sizes::{BORDER, ROUND, gap, text};
use std::collections::BTreeSet;

/// A frame narrower than this on screen shows no name.
const LEAST: f32 = 48.0;

impl BoardView {
    pub(super) fn show_documents(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for LaidItem { place, at } in frame.laid.documents.iter().filter(|item| item.at.intersects(frame.area)) {
            let id = place.item.id();
            let Some(name) = desk.boards.get(&id).map(|board| board.name.clone()) else { continue };
            let things: BTreeSet<_> = things_of(desk.boards, *place).collect();
            let is_picked = things.iter().all(|thing| self.picked.contains(thing));
            let edge = if is_picked { ACCENT } else { SEPARATOR };
            ui.painter().rect_stroke(*at, ROUND, Stroke::new(BORDER, edge), StrokeKind::Inside);
            if at.width() < LEAST || self.is_typing(Typed::Document(id)) {
                continue;
            }
            let room = at.width() - 2.0 * gap::M;
            let words = one_line(ui.painter(), &name, FontId::new(text::SMALL, medium()), TEXT_SECONDARY, room);
            let strip = Rect::from_min_size(at.min, vec2(words.size().x + 2.0 * gap::M, NAME));
            let hit = by_hand::at(ui, strip, frame.id.with((place, "document")), Sense::click_and_drag(), &format!("Name of {name}"));
            let ink = if hit.hovered() { TEXT } else { TEXT_SECONDARY };
            ui.painter().galley_with_override_text_color(pos2(strip.left() + gap::M, strip.center().y - words.size().y * 0.5), words, ink);
            if !frame.moves_view {
                // It is picked by what is in it, and then moves as a whole.
                let starts = hit.drag_started_by(PointerButton::Primary);
                if (hit.clicked() || starts || hit.secondary_clicked()) && !is_picked {
                    self.in_hand = false;
                    if !adds(ui) {
                        self.picked.clear();
                    }
                    self.picked.extend(things);
                }
                if starts {
                    self.begin_moving(ui, desk, frame);
                }
            }
            if hit.double_clicked() {
                self.start_typing(Typed::Document(id), name.clone());
            }
            menu::right_click(&hit, |ui| {
                if Item::new("Rename").icon(Icon::Rename).keys(actions::keys(ui.ctx(), "rename")).show(ui).clicked() {
                    self.start_typing(Typed::Document(id), name.clone());
                }
                if Item::new("Zoom to selection").icon(Icon::Fit).keys(actions::keys(ui.ctx(), "show_picked")).show(ui).clicked() {
                    self.show_picked();
                }
                ui.separator();
                if Item::new("Delete").icon(Icon::Delete).keys(actions::keys(ui.ctx(), "delete")).removes().show(ui).clicked() {
                    self.delete_picked(ui, desk);
                }
            });
            tip::titled(hit.on_hover_cursor(CursorIcon::Grab), &name, "Drag to move all of it. Double-click to rename it");
        }
    }
}
