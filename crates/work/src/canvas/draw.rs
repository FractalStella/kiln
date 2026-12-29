//! Rulers and grids on a canvas.
use super::View;
use egui::{Color32, FontId, Painter, Rect, Stroke, Vec2, pos2};
use kiln_look::colours::{BAR, TEXT_MUTED};
use kiln_look::sizes::{BORDER, gap, text};

/// The least room between two numbers of a ruler, on screen.
const NUMBER_ROOM: f32 = 64.0;
/// Lines nearer to each other than this on screen would be one grey surface.
const LINE_ROOM: f32 = 3.0;

/// How far apart the numbers of a ruler are, in the measure of the picture: 1, 2, 5, 10, 20 and so on, far enough apart
/// to be read when one unit takes `zoom` points on screen.
pub fn step_for(zoom: f32) -> f32 {
    round_step(NUMBER_ROOM / zoom.max(1e-4)).max(1.0)
}

/// The first of 1, 2 or 5 times a power of ten that is not less than `least`.
pub(crate) fn round_step(least: f32) -> f32 {
    let least = least.max(1e-6);
    let tens = 10f32.powf(least.log10().floor());
    // A little less, as the power of ten is not exact.
    [1.0, 2.0, 5.0].map(|n| n * tens).into_iter().find(|step| *step >= least * 0.9999).unwrap_or(10.0 * tens)
}

/// The marks of a ruler between `low` and `high` on screen: where each stands, and its number. The picture begins at
/// `origin` on screen and one unit takes `zoom` points; less than 0 for a mirrored picture, whose numbers grow to the
/// left.
pub fn ticks(low: f32, high: f32, origin: f32, zoom: f32) -> Vec<(f32, i64)> {
    if zoom == 0.0 || !zoom.is_finite() || high <= low {
        return vec![];
    }
    let step = step_for(zoom.abs());
    let [a, b] = [low, high].map(|at| (at - origin) / zoom / step);
    (a.min(b).ceil() as i64..=a.max(b).floor() as i64).map(|n| n as f32 * step).map(|value| (origin + value * zoom, value as i64)).collect()
}

/// Which side of the canvas a ruler stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ruler {
    Top,
    Left,
}

impl Ruler {
    /// Draws it in `strip`. `origin` and `zoom` are those of [`ticks`].
    pub fn draw(self, p: &Painter, strip: Rect, origin: f32, zoom: f32) {
        let p = p.with_clip_rect(strip.intersect(p.clip_rect()));
        p.rect_filled(strip, 0.0, BAR);
        let line = Stroke::new(BORDER, TEXT_MUTED);
        let (low, high) = match self {
            Ruler::Top => (strip.left(), strip.right()),
            Ruler::Left => (strip.top(), strip.bottom()),
        };
        for (at, number) in ticks(low, high, origin, zoom) {
            let words = match self {
                Ruler::Top => {
                    p.vline(at, strip.bottom() - gap::S..=strip.bottom(), line);
                    pos2(at + gap::XS, strip.top() + BORDER)
                }
                Ruler::Left => {
                    p.hline(strip.right() - gap::S..=strip.right(), at, line);
                    pos2(strip.left() + BORDER, at + BORDER)
                }
            };
            let number = p.layout_no_wrap(number.to_string(), FontId::monospace(text::SMALL), TEXT_MUTED);
            // Half a number at the end would be read as another one.
            let end = words + number.size();
            if (if self == Ruler::Top { end.x } else { end.y }) <= high {
                p.galley(words, number, TEXT_MUTED);
            }
        }
    }
}

/// Lines between the cells of `part` of the picture, each `cell` large. Only what is in view is drawn, and nothing when
/// the lines would run together.
pub fn grid(p: &Painter, view: &View, part: Rect, cell: Vec2, colour: Color32) {
    let line = Stroke::new(BORDER, colour);
    let whole = view.part_to_screen(part);
    let seen = whole.intersect(view.rect);
    if !seen.is_positive() || (cell * view.zoom).min_elem() < LINE_ROOM {
        return;
    }
    let lines = |low: f32, high: f32, start: f32, step: f32| {
        let first = ((low - start) / step).ceil() as i64;
        let last = ((high - start) / step + 1e-3).floor() as i64;
        (first..=last).map(move |n| start + n as f32 * step)
    };
    for x in lines(seen.left(), seen.right(), whole.left(), cell.x * view.zoom) {
        p.vline(x, seen.y_range(), line);
    }
    for y in lines(seen.top(), seen.bottom(), whole.top(), cell.y * view.zoom) {
        p.hline(seen.x_range(), y, line);
    }
}
