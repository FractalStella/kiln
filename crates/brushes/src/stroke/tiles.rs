//! Areas on the canvas, as a stroke counts them: in tiles, with the last pixel in.

use kiln_layers::Pixels;

use crate::dab::Dab;
use crate::lifted;
use crate::tips::{ceil, floor_rest};

/// Small enough that a quick stroke of a small brush still has tiles for every core; at 16 big brushes got slower.
pub(super) const TILE: i32 = 32;

/// A rectangle as (x0, y0, x1, y1), inclusive.
pub(super) type Span = (i32, i32, i32, i32);

/// The pixels stamp `d` can reach, `r` from its middle.
pub(super) fn around(r: f32, d: &Dab) -> Span {
    (floor_rest(d.x - r).0, floor_rest(d.y - r).0, ceil(d.x + r), ceil(d.y + r))
}

/// An area of lifted pixels as a span.
pub(super) fn span(a: lifted::Area) -> Span {
    (a.0 as i32, a.1 as i32, a.2 as i32, a.3 as i32)
}

/// The smallest area with both in it.
pub(super) fn union(a: Span, b: Span) -> Span {
    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
}

/// What both have in common. None when they do not touch.
pub(super) fn overlap(a: Span, b: Span) -> Option<Span> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 <= r.2 && r.1 <= r.3).then_some(r)
}

/// `boxes` with those closer than `gap` on both sides joined, so each joined box can be written by itself.
pub(super) fn clusters(boxes: &[Span], gap: i32) -> Vec<Span> {
    let near = |a: Span, b: Span| overlap((a.0 - gap, a.1 - gap, a.2 + gap, a.3 + gap), (b.0 - gap, b.1 - gap, b.2 + gap, b.3 + gap));
    let mut out: Vec<Span> = vec![];
    for &one in boxes {
        let mut one = one;
        // A joined box is bigger, so it may now be near one it was not near before.
        while let Some(k) = out.iter().position(|o| near(*o, one).is_some()) {
            one = union(one, out.swap_remove(k));
        }
        out.push(one);
    }
    out
}

/// The part `area` of `px`, the pixels of `from` in rows of `w`.
pub(super) fn cut_out<T: Copy>(px: &[T], w: usize, from: Span, area: Span) -> Vec<T> {
    let (x, n) = ((area.0 - from.0) as usize, (area.2 - area.0 + 1) as usize);
    (area.1..=area.3).flat_map(|y| px[(y - from.1) as usize * w + x..][..n].iter().copied()).collect()
}

/// How many pixels a canvas has across and down, as a stroke counts them.
pub(super) fn size(c: &Pixels) -> (i32, i32) {
    let [w, h] = c.size().map(|v| v as i32);
    (w, h)
}
