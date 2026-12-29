//! The nodes for sprites of a game: many on one sheet with a list of where each is, a sheet cut into pieces, a sprite that
//! faces the other way, the tiles of ground from three drawn ones, and the normals of a drawn relief.
use super::super::adjust;
use super::super::ops::Img;
use super::Pic;
use crate::gfx::blob_tiles::{self, ACROSS, DOWN, Parts};
use crate::gfx::packing::shelf_pack;
use crate::gfx::scene3d::model::normal_from_height;
use crate::gfx::sprite_sheet::MS;
use std::sync::Arc;

/// The largest side of a sheet, and the most pieces one is cut into.
const MOST: u32 = 16384;
const PIECES: usize = 4096;
/// The largest a tile may be, so that all 47 fit one picture.
const TILE: i32 = 512;
/// Cuts closer together than this, in pixels of the small picture, are not drawn.
const LEAST_CELL: f32 = 4.0;
/// Alpha from which a pixel is more there than not.
const HALF: u8 = 128;
/// How steep a relief from black to white is at 100 %.
const STEEP: f32 = 8.0;

/// The point of a sprite that stands still while its picture changes, in the order the setting lists them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pivot {
    Feet,
    Middle,
    TopLeft,
}
pub(super) const PIVOTS: [Pivot; 3] = [Pivot::Feet, Pivot::Middle, Pivot::TopLeft];

/// Where a sprite is on its sheet, in pixels.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub name: String,
    pub at: [u32; 2],
    pub size: [u32; 2],
    /// What was trimmed off on the left and at the top, and how large the sprite was before. Places of one size are
    /// not trimmed.
    pub off: [u32; 2],
    pub whole: [u32; 2],
    /// From the upper left corner of what is on the sheet.
    pub pivot: [f32; 2],
}

/// What is written beside a sheet.
#[derive(Clone, PartialEq, Debug)]
pub struct Places(pub Vec<Place>);

/// What it says of a sprite besides where it is.
pub const SPRITE_KEYS: [&str; 7] = ["name", "trimmed_left", "trimmed_top", "whole_w", "whole_h", "pivot_x", "pivot_y"];

impl Places {
    /// The list for a sheet saved `times` bigger. Its first words are those of an animated canvas's sheet
    /// (`sprite_sheet::Frames::json`), so what reads that reads this.
    pub fn json(&self, times: u32) -> String {
        let t = times as f32;
        let one = |p: &Place| {
            serde_json::json!({
                "name": p.name,
                "x": p.at[0] * times, "y": p.at[1] * times, "w": p.size[0] * times, "h": p.size[1] * times, "ms": MS,
                "trimmed_left": p.off[0] * times, "trimmed_top": p.off[1] * times,
                "whole_w": p.whole[0] * times, "whole_h": p.whole[1] * times,
                "pivot_x": p.pivot[0] * t, "pivot_y": p.pivot[1] * t,
            })
        };
        let frames: Vec<serde_json::Value> = self.0.iter().map(one).collect();
        serde_json::to_string_pretty(&serde_json::json!({ "frames": frames })).unwrap_or_default()
    }
}

/// How a sheet is laid out.
pub(super) struct Layout {
    pub pivot: Pivot,
    /// Clear edges are left out.
    pub trim: bool,
    /// The free pixels round each sprite.
    pub space: u32,
    /// Every sprite has a place of the same size, in order.
    pub even: bool,
}

/// The box round what can be seen: left, top, width and height. A sprite with nothing on it keeps one pixel.
pub(super) fn seen(p: &Pic) -> [u32; 4] {
    let on = (0..(p.w * p.h) as usize).filter(|i| p.rgba[i * 4 + 3] > 0).map(|i| (i as u32 % p.w, i as u32 / p.w));
    let bounds =
        on.fold(None, |b: Option<[u32; 4]>, (x, y)| Some(b.map_or([x, y, x, y], |b| [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)])));
    bounds.map_or([0, 0, 1, 1], |[x0, y0, x1, y1]| [x0, y0, x1 + 1 - x0, y1 + 1 - y0])
}

/// The sprites on one sheet; None without any, or when they do not fit the largest one.
pub(super) fn sheet(sprites: &[&Pic], how: &Layout) -> Option<Pic> {
    let sprites: Vec<&Pic> = sprites.iter().copied().filter(|p| p.w > 0 && p.h > 0).collect();
    let first = *sprites.first()?;
    // What of each goes on the sheet.
    let boxes: Vec<[u32; 4]> = sprites.iter().map(|p| if how.trim { seen(p) } else { [0, 0, p.w, p.h] }).collect();
    let pad = how.space;
    // Where the pivot is, from the corner of the whole sprite.
    let pivot = |p: &Pic| match how.pivot {
        Pivot::Feet => {
            let [x, y, w, h] = seen(p);
            [x as f32 + w as f32 / 2.0, (y + h) as f32]
        }
        Pivot::Middle => [p.w as f32 / 2.0, p.h as f32 / 2.0],
        Pivot::TopLeft => [0.0; 2],
    };
    let pivots: Vec<[f32; 2]> = sprites.iter().map(|p| pivot(p)).collect();
    let mut taken: Vec<String> = vec![];
    for p in &sprites {
        let name = crate::util::text::numbered_name(&p.name, " ", |n| taken.iter().any(|t| t == n));
        taken.push(name);
    }
    let mut places: Vec<Place> = vec![];
    let (wide, high) = if how.even {
        // The pivots of all are at the same point of their places, so that they play as an animation.
        let (mut before, mut after) = ([0.0f32; 2], [0.0f32; 2]);
        for (at, b) in pivots.iter().zip(&boxes) {
            for k in 0..2 {
                before[k] = before[k].max((at[k] - b[k] as f32).ceil());
                after[k] = after[k].max(((b[k] + b[k + 2]) as f32 - at[k]).ceil());
            }
        }
        let cell = [0, 1].map(|k| (before[k] + after[k]).max(1.0) as u32);
        let across = (sprites.len() as f32).sqrt().ceil() as u32;
        for (n, name) in taken.into_iter().enumerate() {
            let n = n as u32;
            let at = [n % across, n / across];
            let at = [0, 1].map(|k| at[k] * (cell[k] + pad * 2) + pad);
            places.push(Place { name, at, size: cell, off: [0; 2], whole: cell, pivot: before });
        }
        let rows = (sprites.len() as u32).div_ceil(across);
        (across * (cell[0] + pad * 2), rows * (cell[1] + pad * 2))
    } else {
        // By number, as two sprites may have one name.
        let sizes: Vec<(String, u32, u32)> = (0..sprites.len()).map(|n| (format!("{n:06}"), boxes[n][2], boxes[n][3])).collect();
        let area: u64 = sizes.iter().map(|(_, w, h)| u64::from(w + pad * 2) * u64::from(h + pad * 2)).sum();
        let longest = sizes.iter().map(|(_, w, h)| w.max(h) + pad * 2).max()?;
        let mut page = longest.max((area as f64).sqrt() as u32).next_power_of_two();
        let packed = loop {
            if page > MOST {
                return None;
            }
            match shelf_pack(&sizes, page, pad) {
                Ok(p) if p.iter().all(|p| p.page == 0) => break p,
                _ => page *= 2,
            }
        };
        let mut packed: Vec<_> = packed.into_iter().filter_map(|p| Some((p.name.parse::<usize>().ok()?, p))).collect();
        packed.sort_by_key(|(n, _)| *n);
        for ((n, at), name) in packed.iter().zip(taken) {
            let ([x, y, w, h], mid) = (boxes[*n], pivots[*n]);
            let pivot = [mid[0] - x as f32, mid[1] - y as f32];
            places.push(Place { name, at: [at.x, at.y], size: [w, h], off: [x, y], whole: [sprites[*n].w, sprites[*n].h], pivot });
        }
        (page, packed.iter().map(|(_, p)| p.y + p.h + pad).max()?)
    };
    if wide > MOST || high > MOST {
        return None;
    }
    let mut out = Img::new(wide as i32, high as i32);
    for (((p, b), mid), place) in sprites.iter().zip(&boxes).zip(&pivots).zip(&places) {
        // It goes where its pivot says.
        let to = [0, 1].map(|k| (place.at[k] as f32 + place.pivot[k] - mid[k] + b[k] as f32).round().max(0.0) as u32);
        for y in 0..b[3] {
            let from = ((b[1] + y) * p.w + b[0]) as usize * 4;
            let at = ((to[1] + y) * wide + to[0]) as usize * 4;
            let row = b[2] as usize * 4;
            out.d[at..at + row].copy_from_slice(&p.rgba[from..from + row]);
        }
    }
    Some(Pic { places: Some(Arc::new(Places(places))), ..first.made(out) })
}

/// The pieces of a sheet with cells `w` by `h`, row by row, without those that are clear.
pub(super) fn slice(sheet: &Pic, [w, h]: [u32; 2]) -> Vec<Pic> {
    let (w, h) = (w.max(1), h.max(1));
    let cells = (0..sheet.h / h).flat_map(|y| (0..sheet.w / w).map(move |x| (x * w, y * h)));
    let piece = |(x, y): (u32, u32)| {
        let row = |n: u32| {
            let from = ((y + n) * sheet.w + x) as usize * 4;
            &sheet.rgba[from..from + w as usize * 4]
        };
        let shows = (0..h).any(|n| row(n).chunks_exact(4).any(|p| p[3] > 0));
        shows.then(|| Img { w: w as i32, h: h as i32, d: (0..h).flat_map(row).copied().collect() })
    };
    let all = cells.filter_map(piece).take(PIECES).enumerate();
    all.map(|(n, img)| Pic { name: format!("{} {}", sheet.name, n + 1), ..sheet.made(img) }).collect()
}

/// `small`, a small copy of `sheet`, with lines where it is cut.
pub(super) fn cuts(sheet: &Pic, mut small: Img, cell: [u32; 2]) -> Img {
    let scale = [small.w as f32 / sheet.w.max(1) as f32, small.h as f32 / sheet.h.max(1) as f32];
    let on = |v: i32, k: usize| {
        let of = |v: i32| (v as f32 / scale[k] / cell[k].max(1) as f32).floor();
        // Not where the lines would be all there is to see.
        cell[k] as f32 * scale[k] > LEAST_CELL && v > 0 && of(v) != of(v - 1)
    };
    for y in 0..small.h {
        for x in 0..small.w {
            if on(x, 0) || on(y, 1) {
                let i = ((y * small.w + x) * 4) as usize;
                // The other way round shows on anything.
                let p = &mut small.d[i..i + 4];
                let on_light = adjust::luma(&p[..3]) > 0.5 && p[3] >= HALF;
                let light = if on_light { 0 } else { u8::MAX };
                p.copy_from_slice(&[light, light, light, u8::MAX]);
            }
        }
    }
    small
}

/// The 47 tiles of ground, as large as its middle is wide.
pub(super) fn tileset(middle: &Pic, edge: &Pic, corner: Option<&Pic>) -> Img {
    let side = (middle.w.min(middle.h) as i32).min(TILE).max(1);
    let square = |p: &Pic| {
        let mut img = Img::new(side, side);
        for (i, to) in img.d.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % side as u32 * p.w / side as u32, i as u32 / side as u32 * p.h / side as u32);
            let from = (y * p.w + x) as usize * 4;
            to.copy_from_slice(&p.rgba[from..from + 4]);
        }
        img.d
    };
    let (middle, edge, corner) = (square(middle), square(edge), corner.map(square));
    let d = blob_tiles::draw(&Parts { middle: &middle, edge: &edge, corner: corner.as_deref() }, side as usize);
    Img { w: side * ACROSS as i32, h: side * DOWN as i32, d }
}

/// The normals of a picture whose light parts are high, `depth` from 0 to 1, as clear as it is.
pub(super) fn normals(p: &Pic, depth: f32) -> Img {
    let mut d = normal_from_height(p.w, p.h, &p.rgba, depth * STEEP);
    d.chunks_exact_mut(4).zip(p.rgba.chunks_exact(4)).for_each(|(to, from)| to[3] = from[3]);
    Img { w: p.w as i32, h: p.h as i32, d }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/sprites/tests.rs"]
mod tests;
