//! Fills a region with a colour, and takes the soft pixels along its edge with it.

use kiln_base::blend::BlendSpace;
use kiln_base::gradient::mix;
use kiln_brushes::blend::{erased, over};
use kiln_layers::{Area, Pixel, Pixels};

use crate::find::Region;

/// How far a pixel on the edge can be from a mix of the two colours it lies between, of 255, and still be a soft edge of both.
const OFF: f32 = 48.0;

/// What a region is filled with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// None takes away what is there.
    pub colour: Option<[u8; 3]>,
    pub space: BlendSpace,
}

/// Fills a region that was found on these pixels. With `soft_edge`, what is half of it along its edge is filled as far as it
/// belongs to it, so that no pale line stays. A region that was found in another picture has no such edge here. `within` is
/// where anything can change.
pub fn fill(pixels: &mut Pixels, region: &Region, at: [i32; 2], paint: Paint, soft_edge: bool, within: Area) {
    let was = pixels.get(at);
    let colour = paint.colour.map_or([0; 4], |[r, g, b]| [r, g, b, u8::MAX]);
    pixels.change_where(
        region.area(),
        |part| part.rows().any(|([x, y], row)| row.zip(x..).any(|(_, x)| region.has([x, y]))),
        |part, square| {
            for ([x, y], row) in part.rows() {
                square[row].iter_mut().zip(x..).filter(|(_, x)| region.has([*x, y])).for_each(|(pixel, _)| *pixel = colour);
            }
        },
    );
    if soft_edge {
        let edge = edge(pixels, region, was, paint, within);
        edge.into_iter().for_each(|(at, pixel)| pixels.set(at, pixel));
    }
    pixels.tidy(region.area().grown(1));
}

/// The soft pixels beside a region that was filled, as they are now. `was` is the colour that it had.
fn edge(pixels: &Pixels, region: &Region, was: Pixel, paint: Paint, within: Area) -> Vec<([i32; 2], Pixel)> {
    let area = region.area().grown(1).meet(&pixels.area()).meet(&within);
    let whole = pixels.area();
    let mut changed = vec![];
    for at in (area.y..area.end()[1]).flat_map(|y| (area.x..area.end()[0]).map(move |x| [x, y])) {
        if region.has(at) {
            continue;
        }
        let beside = || {
            let all = (-1..=1).flat_map(|down| (-1..=1).map(move |across| [at[0] + across, at[1] + down]));
            all.filter(move |to| *to != at && whole.contains(*to))
        };
        if !beside().any(|to| region.has(to)) {
            continue;
        }
        let now = pixels.get(at);
        let apart = |pixel: Pixel| [0, 1, 2, 3].map(|n| f32::from(pixel[n]) - f32::from(was[n]));
        let most = |off: [f32; 4]| off.into_iter().map(f32::abs).fold(0.0, f32::max);
        let own = apart(now);
        if most(own) >= 255.0 {
            continue;
        }
        // The colour on the other side: the one beside it that is least like the filled one.
        let others = beside().filter(|to| !region.has(*to)).map(|to| pixels.get(to));
        let Some(far) = others.max_by(|a, b| most(apart(*a)).total_cmp(&most(apart(*b)))) else { continue };
        let way = apart(far);
        let long: f32 = way.iter().map(|v| v * v).sum();
        let along = own.iter().zip(way).map(|(own, way)| own * way).sum::<f32>();
        let place = if long > 0.0 { (along / long).clamp(0.0, 1.0) } else { 0.0 };
        let share = 1.0 - place;
        if most([0, 1, 2, 3].map(|n| own[n] - way[n] * place)) > OFF || share <= 0.0 {
            continue;
        }
        let pixel = match paint.colour {
            None => erased(now, share),
            // See-through paint lies over the fill, as if that had been there first. Where nothing more solid is beyond it, it
            // is the edge of something else.
            Some(_) if now[3] < u8::MAX && far[3] <= now[3] => continue,
            Some([r, g, b]) if now[3] < u8::MAX => {
                over([r, g, b, u8::MAX], [now[0], now[1], now[2]], f32::from(now[3]) / 255.0, false, paint.space)
            }
            Some([r, g, b]) => mix(now, [r, g, b, u8::MAX], share, 0.0),
        };
        changed.push((at, pixel));
    }
    changed
}
