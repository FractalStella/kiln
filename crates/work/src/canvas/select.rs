//! The box dragged over things to select them.
use super::View;
use egui::{Key, Modifiers, Painter, Pos2, Rect, Stroke, StrokeKind, Ui};
use kiln_look::colours::{ACCENT, faded};
use kiln_look::sizes::BORDER;

/// A box that is being dragged, or none. It is kept in the measure of the picture, so zooming on the way does no harm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelectBox {
    from: Option<Pos2>,
    adds: bool,
}

impl SelectBox {
    /// A drag begins at this place of the picture. With Shift or Ctrl held it `adds` to what is selected.
    pub fn start(&mut self, from: Pos2, adds: bool) {
        (self.from, self.adds) = (Some(from), adds);
    }
    /// Whether one is being dragged.
    pub fn is_open(&self) -> bool {
        self.from.is_some()
    }
    /// Draws the box to where the pointer is. When it is let go, gives the part of the picture it covers and whether it
    /// adds. Esc drops it.
    pub fn show(&mut self, ui: &Ui, painter: &Painter, view: &View) -> Option<(Rect, bool)> {
        let to = view.to_picture(ui.input(|i| i.pointer.latest_pos())?);
        match self.step(ui, to)? {
            Dragged::Open(covered) => {
                draw(painter, view.part_to_screen(covered), BORDER);
                None
            }
            Dragged::Done(covered, adds) => Some((covered, adds)),
        }
    }
    /// One frame of the drag, with the pointer at `to` in the picture.
    pub(crate) fn step(&mut self, ui: &Ui, to: Pos2) -> Option<Dragged> {
        let from = self.from?;
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.from = None;
            return None;
        }
        let covered = Rect::from_two_pos(from, to);
        if ui.input(|i| i.pointer.primary_down()) {
            return Some(Dragged::Open(covered));
        }
        self.from = None;
        Some(Dragged::Done(covered, self.adds))
    }
}

/// What a box covers, while it is dragged and once it is let go.
pub(crate) enum Dragged {
    Open(Rect),
    /// With whether it adds to the selection.
    Done(Rect, bool),
}

/// How the box looks; `line` is the width of its edge.
pub(crate) fn draw(p: &Painter, rect: Rect, line: f32) {
    p.rect(rect, 0.0, faded(ACCENT, 28), Stroke::new(line, ACCENT), StrokeKind::Inside);
}
