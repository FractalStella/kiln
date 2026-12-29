//! The small map of the whole graph in the corner of its canvas.
use super::cards::Placed;
use super::view::Frame;
use egui::{PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};
use kiln_controls::{by_hand, tip};
use kiln_look::colours::{ACCENT, BAR, SEPARATOR, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BORDER, ROUND, gap};
use std::collections::BTreeSet;

/// Its size on screen.
const SIZE: Vec2 = vec2(176.0, 78.0);
/// A canvas fewer maps wide or high than this has no room for one.
const LEAST: f32 = 3.0;

/// Where the map stands, in the measure of the graph; `None` where there is no room.
pub(super) fn place(frame: &Frame) -> Option<Rect> {
    let screen = frame.view.rect.size();
    if screen.x < SIZE.x * LEAST || screen.y < SIZE.y * LEAST {
        return None;
    }
    let corner = frame.seen.max - Vec2::splat(frame.points(gap::L));
    Some(Rect::from_min_max(corner - SIZE / frame.view.zoom, corner))
}

/// Draws every card, the selected ones in orange, and the part in view. Gives the place that a click or a drag asks for.
pub(super) fn show(ui: &Ui, frame: &Frame, place: Rect, cards: &[Placed], picked: &BTreeSet<u32>) -> Option<Pos2> {
    let all = cards.iter().fold(Rect::NOTHING, |all, c| all.union(c.rect));
    let one = frame.points(BORDER);
    let inner = place.shrink(frame.points(gap::S));
    let small = (inner.size() / all.size()).min_elem();
    let on_map = |part: Rect| {
        let at = |p: Pos2| inner.center() + (p - all.center()) * small;
        Rect::from_min_max(at(part.min), at(part.max))
    };
    let hit = by_hand::at(ui, place, frame.id.with("map"), Sense::click_and_drag(), "Map of the nodes");
    let p = ui.painter().with_clip_rect(place.intersect(frame.seen));
    p.rect(place, frame.points(ROUND), BAR, Stroke::new(one, SEPARATOR), StrokeKind::Inside);
    for card in cards {
        p.rect_filled(on_map(card.rect), one, if picked.contains(&card.id) { ACCENT } else { TEXT_MUTED });
    }
    let seen = on_map(frame.seen).intersect(place.shrink(2.0 * one));
    if seen.is_positive() {
        p.rect_stroke(seen, one, Stroke::new(one, TEXT_SECONDARY), StrokeKind::Inside);
    }
    let asked = hit.clicked() || hit.dragged_by(PointerButton::Primary);
    let at = hit.interact_pointer_pos().filter(|_| asked);
    tip::titled(hit, "Map of the nodes", "Click or drag to move over the graph");
    Some(all.center() + (at? - inner.center()) / small)
}
