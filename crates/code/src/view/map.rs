//! The small map at the right: the whole file as thin lines, with its names and mistakes.
use std::ops::Range;

use egui::{Id, Rect, Sense, pos2, vec2};
use kiln_controls::by_hand;
use kiln_look::colours::{SHADOW, TEXT, faded};

use super::Page;
use crate::letters::length;
use crate::marks::Mistake;
use crate::text::Text;

/// How wide the map is.
pub(super) const MAP: f32 = 72.0;
/// How wide a letter is on it.
const LETTER: f32 = 0.6;

/// Draws it. A click or a drag gives the line to go to.
pub(super) fn show(page: &Page, text: &Text, rect: Rect, id: Id, shown: &Range<usize>) -> Option<usize> {
    let resp = by_hand::at(page.ui, rect, id.with("map"), Sense::click_and_drag(), "Map of the file");
    let p = page.ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 0.0, faded(SHADOW, 40));
    let count = text.lines().len();
    let height = (rect.height() / count as f32).min(2.0);
    let top = |line: usize| rect.top() + line as f32 * height;
    // Not more lines than there are points on the screen.
    let step = ((1.0 / height).ceil() as usize).max(1);
    for line in (0..count).step_by(step) {
        let words = text.line(line);
        let (from, to) = (length(words) - length(words.trim_start()), length(words.trim_end()));
        if to > from {
            let left = rect.left() + 4.0 + from as f32 * LETTER;
            let right = (rect.left() + 4.0 + to as f32 * LETTER).clamp(left + 1.0, (rect.right() - 2.0).max(left + 1.0));
            p.rect_filled(Rect::from_min_max(pos2(left, top(line)), pos2(right, top(line) + height.max(1.0))), 0.0, faded(TEXT, 46));
        }
    }
    for name in page.marks.names {
        let long = (length(&name.name) as f32 * 2.4).clamp(10.0, MAP - 6.0);
        let bar = Rect::from_min_size(pos2(rect.left() + 3.0, top(name.line)), vec2(long, height.max(2.0)));
        p.rect_filled(bar, 0.0, name.colour.gamma_multiply(0.85));
    }
    // Each one, as a line that was left out above could hold it. The worst last, so that it is on top.
    let mut mistakes: Vec<&Mistake> = page.marks.mistakes.iter().filter(|m| m.severity > crate::marks::Severity::Unused).collect();
    mistakes.sort_by_key(|m| m.severity);
    for mistake in mistakes {
        let bar = Rect::from_min_size(pos2(rect.left() + 4.0, top(mistake.from.line)), vec2(MAP - 8.0, height.max(2.0)));
        p.rect_filled(bar, 0.0, mistake.colour());
    }
    let view = Rect::from_min_max(pos2(rect.left(), top(shown.start)), pos2(rect.right(), top(shown.end).max(top(shown.start) + 6.0)));
    p.rect_filled(view, 2.0, faded(TEXT, 18));
    if !(resp.clicked() || resp.dragged()) {
        return None;
    }
    let point = resp.interact_pointer_pos()?;
    Some((((point.y - rect.top()) / height).max(0.0) as usize).min(count - 1))
}
