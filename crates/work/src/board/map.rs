//! The small map of the whole board in its corner. It is there only when something is out of sight.
use super::Thing;
use super::view::{BoardView, Frame};
use egui::{PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use kiln_controls::{by_hand, tip};
use kiln_look::colours::{ACCENT, BAR, SEPARATOR, TEXT_MUTED, TEXT_SECONDARY, faded};
use kiln_look::sizes::{BORDER, ROUND, gap};

/// Its size on screen.
const SIZE: Vec2 = vec2(176.0, 78.0);
/// A board fewer maps wide or high than this has no room for one.
const LEAST: f32 = 3.0;

impl BoardView {
    /// Where the map stands. None when everything is in sight, and where there is no room.
    pub(super) fn map_place(&self, frame: &Frame) -> Option<Rect> {
        let screen = frame.view.rect;
        let all = frame.laid.bounds()?;
        if self.focus.is_some() || screen.contains_rect(all) || screen.width() < SIZE.x * LEAST || screen.height() < SIZE.y * LEAST {
            return None;
        }
        let corner = screen.max - Vec2::splat(gap::L);
        Some(Rect::from_min_max(corner - SIZE, corner))
    }

    /// Draws everything, what is picked in orange, and the part in view. Gives the place on the board that a click or a drag
    /// asks for.
    pub(super) fn show_map(&self, ui: &Ui, frame: &Frame, place: Rect) -> Option<Pos2> {
        let all = frame.laid.bounds()?;
        let inner = place.shrink(gap::S);
        let small = (inner.size() / all.size().max(Vec2::splat(1.0))).min_elem();
        let on_map = |part: Rect| {
            let at = |p: Pos2| inner.center() + (p - all.center()) * small;
            Rect::from_min_max(at(part.min), at(part.max))
        };
        let hit = by_hand::at(ui, place, frame.id.with("map"), Sense::click_and_drag(), "Map of the board");
        let p = ui.painter().with_clip_rect(place);
        p.rect(place, ROUND, BAR, Stroke::new(BORDER, SEPARATOR), StrokeKind::Inside);
        let laid = &frame.laid;
        for group in &laid.groups {
            let is_picked = self.picked.contains(&Thing::Group(group.document, group.id));
            p.rect_filled(on_map(group.at), 0.0, if is_picked { ACCENT } else { faded(TEXT_MUTED, 60) });
        }
        let items = laid.canvases.iter().chain(&laid.comments).map(|item| (item.place, item.at));
        for (thing, at) in items.chain(laid.nodes.iter().map(|node| (node.place, node.at))) {
            p.rect_filled(on_map(at), BORDER, if self.picked.contains(&Thing::Item(thing)) { ACCENT } else { TEXT_MUTED });
        }
        let seen = on_map(frame.view.rect).intersect(place.shrink(2.0 * BORDER));
        if seen.is_positive() {
            p.rect_stroke(seen, BORDER, Stroke::new(BORDER, TEXT_SECONDARY), StrokeKind::Inside);
        }
        let asked = hit.clicked() || hit.dragged_by(PointerButton::Primary);
        let at = hit.interact_pointer_pos().filter(|_| asked);
        tip::titled(hit, "Map of the board", "Click or drag to move over it");
        at.map(|at| frame.view.to_picture(all.center() + (at - inner.center()) / small))
    }
}
