//! The mouse in the text: placing carets, selecting, and dragging what is selected to another place.
use egui::{CursorIcon, Pos2, Stroke};
use kiln_look::colours::ACCENT;

use super::{Editor, Page, Seen};
use crate::letters::{Place, length, word_at};
use crate::text::{Caret, Text};

/// What the pressed mouse button does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Holding {
    #[default]
    Nothing,
    Selecting,
    /// It was pressed on what is selected, here; a move from there drags it.
    Selected(Pos2),
    Dragging,
}

/// How far the pointer goes before a press becomes a drag.
const DRAG: f32 = 4.0;

impl Editor {
    pub(super) fn mouse(&mut self, page: &Page, text: &mut Text, seen: &mut Seen) {
        let ui = page.ui;
        let resp = seen.response.clone();
        let Some(point) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let (pressed, down, held) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers));
        let at = self.place_at(page, text, point);
        if resp.hovered() {
            ui.set_cursor_icon(CursorIcon::Text);
            seen.hover = self.on_screen_letter(page, text, at, point);
        }
        if resp.is_pointer_button_down_on() && pressed {
            resp.request_focus();
            self.active = ui.input(|i| i.time);
            self.holding = self.press(text, at, point, held);
        }
        let on_name = seen.hover.filter(|at| held.command && text.language().is_code() && name_at(text, *at).is_some());
        if on_name.is_some() {
            ui.set_cursor_icon(CursorIcon::PointingHand);
            seen.definition = on_name.filter(|_| resp.clicked());
        }
        match self.holding {
            Holding::Selecting if down => {
                let mut all = text.carets().to_vec();
                let main = text.main_index();
                if all[main].to != at {
                    all[main] = Caret::over(all[main].from, at);
                    text.set_carets(all, main);
                }
                self.pull(page, point);
            }
            Holding::Selected(from) if down && from.distance(point) > DRAG && !self.read_only => self.holding = Holding::Dragging,
            Holding::Selected(_) if !down => text.set_caret(Caret::at(at)),
            Holding::Dragging if down => {
                ui.set_cursor_icon(CursorIcon::Grabbing);
                self.pull(page, point);
            }
            Holding::Dragging => _ = text.move_selected(at),
            _ => {}
        }
        if !down {
            self.holding = Holding::Nothing;
        }
        if resp.triple_clicked() {
            text.set_caret(Caret::over(Place::new(at.line, 0), Place::new(at.line, length(text.line(at.line)))));
        } else if resp.double_clicked()
            && let Some((from, to)) = word_at(text.line(at.line), at.column)
        {
            text.set_caret(Caret::over(Place::new(at.line, from), Place::new(at.line, to)));
        }
        if resp.secondary_clicked() {
            resp.request_focus();
            let in_selection = text.carets().iter().any(|c| !c.is_empty() && at >= c.first() && at <= c.last());
            if !in_selection {
                text.set_caret(Caret::at(at));
            }
        }
    }

    /// The button went down: Shift selects up to there, Alt adds a caret.
    fn press(&mut self, text: &mut Text, at: Place, point: Pos2, held: egui::Modifiers) -> Holding {
        let main = text.main();
        if held.alt {
            let mut all = text.carets().to_vec();
            all.push(Caret::at(at));
            let last = all.len() - 1;
            text.set_carets(all, last);
        } else if held.shift {
            text.set_caret(Caret::over(main.from, at));
        } else if text.carets().len() == 1 && at > main.first() && at < main.last() {
            return Holding::Selected(point);
        } else {
            text.set_caret(Caret::at(at));
        }
        Holding::Selecting
    }

    /// The letter under the pointer, when it is on one.
    fn on_screen_letter(&self, page: &Page, text: &Text, near: Place, point: Pos2) -> Option<Place> {
        let last = length(text.line(near.line));
        let column = if self.on_screen(page, text, near).left() > point.x { near.column.checked_sub(1)? } else { near.column };
        let right = self.on_screen(page, text, Place::new(near.line, (column + 1).min(last)));
        let on_line = point.y < right.bottom() && point.y >= right.top() - page.row * 64.0;
        (column < last && on_line).then_some(Place::new(near.line, column))
    }

    /// Scrolls while something is dragged past the edge.
    fn pull(&mut self, page: &Page, point: Pos2) {
        let past = |least: f32, most: f32, at: f32| (at - most).max(0.0) - (least - at).max(0.0);
        let y = past(page.area.top(), page.area.bottom(), point.y);
        let x = if page.look.wrap { 0.0 } else { past(page.area.left(), page.area.right(), point.x) };
        if x != 0.0 || y != 0.0 {
            // As fast as the pointer is far, whatever the number of frames in a second.
            let time = page.ui.input(|i| i.stable_dt).min(0.1);
            self.set_y(page, self.y(page.row) + y * 8.0 * time);
            self.left = (self.left + x * 8.0 * time).max(0.0);
            page.ui.ctx().request_repaint();
        }
    }

    /// Where dragged text would land.
    pub(super) fn paint_drop(&self, page: &Page, text: &Text) {
        if self.holding == Holding::Dragging
            && let Some(point) = page.ui.input(|i| i.pointer.latest_pos())
        {
            let at = self.on_screen(page, text, self.place_at(page, text, point));
            let painter = page.ui.painter().with_clip_rect(page.area);
            painter.line_segment([at.left_top(), at.left_bottom()], Stroke::new(2.0, ACCENT));
        }
    }
}

/// The columns of the name at a place; a number is none.
pub(super) fn name_at(text: &Text, at: Place) -> Option<(usize, usize)> {
    let line = text.line(at.line);
    let (from, to) = word_at(line, at.column)?;
    let is_name = !line.chars().nth(from)?.is_ascii_digit() && at.column < to;
    is_name.then_some((from, to))
}
