//! Where a dragged panel goes when it is let go at a point.
use crate::arrange::{Arranged, Target};
use crate::layout::{Place, Side};
use crate::room::Room;
use egui::{Pos2, Rect, Vec2, vec2};
use kiln_look::sizes::{HEADER, gap};

/// How near an edge of the module a panel makes a new column or row there.
const EDGE_REACH: f32 = 28.0;
/// The same over a dock, thin, so that the outer side of the dock can still be reached.
const EDGE_REACH_OVER: f32 = gap::M;
/// The part of a dock, from each side, where a panel goes beside it and not into it.
const SPLIT_SHARE: f32 = 0.25;
/// The size of a dock that begins to float.
pub(crate) const FLOATING_HEIGHT: f32 = 420.0;
/// From the pointer to the corner of a panel dropped where it floats: the pointer is on its header.
const HELD_AT: Vec2 = vec2(60.0, HEADER / 2.0);

/// The place for a panel at `at`. `moving` are the panels that move along with the pointer, which are no place for
/// themselves. On the header of a dock it becomes a tab; near a side of a dock it goes beside it; on a line, between the
/// two docks; near an edge of the module, a new column or row; anywhere else it floats.
pub(crate) fn aim(arranged: &Arranged, at: Pos2, moving: &[String], room: impl Fn(Side) -> Room) -> Place {
    let area = arranged.area;
    let edge = |reach: f32| {
        nearest(area, at)
            .into_iter()
            .filter(|(side, distance)| (0.0..reach).contains(distance) && !arranged.away.contains(side))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(side, _)| Place::Edge(side, room(side).start))
    };
    let itself = |panels: &[String]| panels.iter().all(|panel| moving.contains(panel));
    let is_place = |target: &Target| match target {
        Target::Dock(tabs) => !itself(tabs),
        Target::At(Place::Between(a, b)) => !itself(a) && !itself(b),
        Target::At(_) => true,
    };
    let under = arranged.targets.iter().rev().find(|(rect, target)| rect.contains(at) && is_place(target));
    match under {
        Some((rect, Target::Dock(tabs))) => {
            let with = Place::With(tabs[0].clone());
            if at.y < rect.top() + HEADER {
                return with;
            }
            if let Some(edge) = edge(EDGE_REACH_OVER) {
                return edge;
            }
            let share = |(side, distance): (Side, f32)| (side, distance / if side.is_upright() { rect.width() } else { rect.height() });
            let (side, distance) = nearest(*rect, at).map(share).into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).expect("four sides");
            if distance < SPLIT_SHARE { Place::Beside(tabs.clone(), side) } else { with }
        }
        Some((_, Target::At(place))) => edge(EDGE_REACH_OVER).unwrap_or_else(|| place.clone()),
        None => edge(EDGE_REACH).unwrap_or_else(|| {
            let corner = at - HELD_AT;
            Place::Floating([corner.x, corner.y, room(Side::Left).start, FLOATING_HEIGHT])
        }),
    }
}

/// How far `at` is from each side of `rect`.
fn nearest(rect: Rect, at: Pos2) -> [(Side, f32); 4] {
    [
        (Side::Left, at.x - rect.left()),
        (Side::Right, rect.right() - at.x),
        (Side::Top, at.y - rect.top()),
        (Side::Bottom, rect.bottom() - at.y),
    ]
}
