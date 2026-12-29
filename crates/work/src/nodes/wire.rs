//! The way of a wire: its curves, the bends of the user, and the way round cards that stand between its ends.
use super::{Layout, Link};
use egui::{Pos2, Rect, Stroke, Ui, Vec2, pos2, vec2};
use kiln_base::geom::segment_distance;
use kiln_look::colours::BAR;

/// Room between a card and a wire that goes round it.
const ROUND_ROOM: f32 = 18.0;
/// The way of a wire is looked at this often, which is less than the height of the smallest card.
const ROUND_STEP: f32 = 12.0;
/// How many more cards in a row a wire may meet on its way round, before it goes straight after all.
const ROUND_TRIES: usize = 6;
/// The straight pieces that a curve is drawn with.
const PIECES: usize = 16;
/// The dot on a bend.
const BEND: f32 = 4.5;

/// A wire that is drawn.
pub(super) struct Wire {
    pub link: Link,
    pub key: String,
    pub a: Pos2,
    pub b: Pos2,
    pub stroke: Stroke,
    /// The bends that take it round the cards in its way. Bends of the user come first.
    pub round: Vec<[f32; 2]>,
}

/// The bends it is drawn with.
fn bends_of<'a>(layout: &'a Layout, wire: &'a Wire) -> &'a [[f32; 2]] {
    layout.bends.get(&wire.key).filter(|b| !b.is_empty()).unwrap_or(&wire.round)
}

/// The curve between two places, which it leaves and enters sideways.
fn curve(a: Pos2, b: Pos2) -> impl Iterator<Item = Pos2> {
    let reach = vec2(((b.x - a.x).abs() * 0.5).max(40.0), 0.0);
    let [p0, p1, p2, p3] = [a, a + reach, b - reach, b].map(Pos2::to_vec2);
    (0..=PIECES).map(move |k| {
        let t = k as f32 / PIECES as f32;
        let u = 1.0 - t;
        (p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)).to_pos2()
    })
}

/// The places a wire goes through, its ends included.
fn stops(a: Pos2, bends: &[[f32; 2]], b: Pos2) -> Vec<Pos2> {
    [a].into_iter().chain(bends.iter().map(|p| pos2(p[0], p[1]))).chain([b]).collect()
}

/// The line that is drawn from `a` through the `bends` to `b`.
pub fn path(a: Pos2, bends: &[[f32; 2]], b: Pos2) -> Vec<Pos2> {
    stops(a, bends, b).windows(2).flat_map(|w| curve(w[0], w[1])).collect()
}

/// Where a wire can be, its curves included.
fn reach(a: Pos2, bends: &[[f32; 2]], b: Pos2) -> Rect {
    let mut all = Rect::from_points(&stops(a, bends, b));
    // A curve leaves and enters sideways, at most this far.
    all = all.expand2(vec2((all.width() * 0.5).max(40.0), 8.0));
    all
}

/// The cards a wire passes behind, as one block.
fn behind(a: Pos2, bends: &[[f32; 2]], b: Pos2, cards: &[Rect]) -> Option<Rect> {
    let way = reach(a, bends, b);
    let near: Vec<Rect> = cards.iter().copied().filter(|c| c.intersects(way)).collect();
    if near.is_empty() {
        return None;
    }
    let mut block: Option<Rect> = None;
    for pair in path(a, bends, b).windows(2) {
        let steps = (pair[0].distance(pair[1]) / ROUND_STEP).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let p = pair[0].lerp(pair[1], k as f32 / steps as f32);
            for card in near.iter().filter(|c| c.contains(p)) {
                block = Some(block.map_or(*card, |b| b.union(*card)));
            }
        }
    }
    block
}

/// The bends that take a wire over or under the `cards` between its ends, whichever is nearer, so it never runs behind
/// one. None when its way is free, or when there is no way round.
pub fn round(a: Pos2, b: Pos2, cards: &[Rect]) -> Vec<[f32; 2]> {
    let Some(first) = behind(a, &[], b, cards) else { return vec![] };
    let middle = (a.y + b.y) * 0.5;
    let way = |over: bool| {
        let mut block = first;
        for _ in 0..ROUND_TRIES {
            let y = if over { block.top() - ROUND_ROOM } else { block.bottom() + ROUND_ROOM };
            let mut bends = vec![[block.left(), y], [block.right(), y]];
            if b.x < a.x {
                bends.reverse();
            }
            let Some(more) = behind(a, &bends, b, cards) else { return Some(((y - middle).abs(), bends)) };
            let all = block.union(more);
            if all == block {
                return None;
            }
            block = all;
        }
        None
    };
    [way(true), way(false)].into_iter().flatten().min_by(|x, y| x.0.total_cmp(&y.0)).map(|w| w.1).unwrap_or_default()
}

/// Draws the wires that are in view, and says how many those are.
pub(super) fn draw(ui: &Ui, layout: &Layout, wires: &[Wire]) -> usize {
    let mut drawn = 0;
    for wire in wires {
        let bends = bends_of(layout, wire);
        if !ui.clip_rect().intersects(reach(wire.a, bends, wire.b)) {
            continue;
        }
        drawn += 1;
        ui.painter().line(path(wire.a, bends, wire.b), wire.stroke);
        for p in layout.bends.get(&wire.key).into_iter().flatten() {
            ui.painter().circle(pos2(p[0], p[1]), BEND, BAR, wire.stroke);
        }
    }
    drawn
}

/// Adds a bend to a wire, as the `at`th. A wire that went round a card by itself keeps that way.
pub(super) fn bend(layout: &mut Layout, wire: &Wire, at: usize, place: Pos2) -> usize {
    let bends = layout.bends.entry(wire.key.clone()).or_default();
    if bends.is_empty() {
        bends.clone_from(&wire.round);
    }
    let at = at.min(bends.len());
    bends.insert(at, on_grid(place));
    at
}

/// A bend stands on whole points.
pub(super) fn on_grid(place: Pos2) -> [f32; 2] {
    place.round().into()
}

/// The wire nearest to `p`: its distance, its place in `wires`, and which stretch between two bends.
pub(super) fn nearest(layout: &Layout, wires: &[Wire], p: Pos2) -> Option<(f32, usize, usize)> {
    let distance = |a: Pos2, b: Pos2| {
        let pieces: Vec<Pos2> = curve(a, b).collect();
        pieces.windows(2).map(|s| segment_distance(p.into(), s[0].into(), s[1].into())).fold(f32::MAX, f32::min)
    };
    let mut best: Option<(f32, usize, usize)> = None;
    for (n, wire) in wires.iter().enumerate() {
        for (stretch, pair) in stops(wire.a, bends_of(layout, wire), wire.b).windows(2).enumerate() {
            let d = distance(pair[0], pair[1]);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, n, stretch));
            }
        }
    }
    best
}

/// A wire that is being pulled out of a socket.
pub(super) fn draw_loose(ui: &Ui, a: Pos2, b: Pos2, stroke: Stroke) {
    ui.painter().line(path(a, &[], b), stroke);
}

/// A square around a place, for what catches the pointer there.
pub(super) fn around(at: Pos2, side: f32) -> Rect {
    Rect::from_center_size(at, Vec2::splat(side))
}
