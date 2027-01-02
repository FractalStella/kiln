//! The sprites of a game: many on one sheet, and a sheet cut into its pieces.

use crate::pack::pack;
use crate::picture::{Picture, Pixel, light};

/// The longest side of a sheet.
const MOST: u32 = 16384;
/// The most pieces that a sheet is cut into.
const PIECES: usize = 4096;
/// Cuts closer together than this, in pixels of the picture that they are drawn on, are not drawn: nothing else could be seen.
const LEAST_CELL: f32 = 4.0;
/// Opacity from which a pixel is more there than not.
const HALF: u8 = 128;

/// The point of a sprite that stands still while its picture changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pivot {
    /// Below the middle of what can be seen.
    Feet,
    Middle,
    TopLeft,
}

/// How a sheet is laid out.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub pivot: Pivot,
    /// Clear edges are left out.
    pub trim: bool,
    /// The free pixels round each sprite.
    pub space: u32,
    /// Every sprite has a place of the same size, in order.
    pub is_even: bool,
}

/// Where a sprite is on its sheet, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: [u32; 2],
    pub size: [u32; 2],
    /// What was trimmed off on the left and at the top, and how large the sprite was before. Spots of one size are not trimmed.
    pub trimmed: [u32; 2],
    pub whole: [u32; 2],
    /// From the upper left corner of what is on the sheet.
    pub pivot: [f32; 2],
}

/// A sheet, with the spot of each sprite in their order.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub picture: Picture,
    pub spots: Vec<Spot>,
}

/// The box round what can be seen: its corner and its size. A sprite with nothing on it keeps one pixel.
fn seen(sprite: &Picture) -> [[u32; 2]; 2] {
    let w = sprite.size[0];
    let on = (0..sprite.pixels.len()).filter(|n| sprite.pixels[*n][3] > 0).map(|n| [n % w, n / w].map(|at| at as u32));
    let ends = on.fold(None, |ends: Option<[[u32; 2]; 2]>, at| {
        let [low, high] = ends.unwrap_or([at, at]);
        Some([[low[0].min(at[0]), low[1].min(at[1])], [high[0].max(at[0]), high[1].max(at[1])]])
    });
    ends.map_or([[0; 2], [1; 2]], |[low, high]| [low, [0, 1].map(|k| high[k] + 1 - low[k])])
}

/// Where the pivot is, from the corner of the whole sprite.
fn pivot_of(sprite: &Picture, pivot: Pivot) -> [f32; 2] {
    match pivot {
        Pivot::Feet => {
            let [[x, y], [w, h]] = seen(sprite);
            [x as f32 + w as f32 / 2.0, (y + h) as f32]
        }
        Pivot::Middle => sprite.size.map(|side| side as f32 / 2.0),
        Pivot::TopLeft => [0.0; 2],
    }
}

/// Puts sprites on one sheet, in their order. None without any, or when they do not fit the largest one.
pub fn sheet(sprites: &[&Picture], layout: &Layout) -> Option<Sheet> {
    let sprites: Vec<&Picture> = sprites.iter().copied().filter(|sprite| !sprite.pixels.is_empty()).collect();
    let boxes = sprites.iter().map(|sprite| if layout.trim { seen(sprite) } else { [[0; 2], sprite.size.map(|side| side as u32)] });
    let boxes: Vec<[[u32; 2]; 2]> = boxes.collect();
    let pivots: Vec<[f32; 2]> = sprites.iter().map(|sprite| pivot_of(sprite, layout.pivot)).collect();
    let ([wide, high], spots) = match layout.is_even {
        true => evenly(&boxes, &pivots, layout.space)?,
        false => closely(&sprites, &boxes, &pivots, layout.space)?,
    };
    if wide > MOST || high > MOST {
        return None;
    }
    let mut picture = Picture::clear([wide as usize, high as usize]);
    for (((sprite, [from, size]), pivot), spot) in sprites.iter().zip(&boxes).zip(&pivots).zip(&spots) {
        // It goes where its pivot says.
        let to = [0, 1].map(|k| (spot.at[k] as f32 + spot.pivot[k] - pivot[k] + from[k] as f32).round().max(0.0) as usize);
        let ([x, y], [w, h]) = (from.map(|at| at as usize), size.map(|side| side as usize));
        for row in 0..h {
            let (from, to) = ((y + row) * sprite.size[0] + x, (to[1] + row) * wide as usize + to[0]);
            picture.pixels[to..to + w].copy_from_slice(&sprite.pixels[from..from + w]);
        }
    }
    Some(Sheet { picture, spots })
}

/// Spots of one size, in rows that make about a square. The pivots of all are at the same point of their spots, so that they
/// play as an animation.
fn evenly(boxes: &[[[u32; 2]; 2]], pivots: &[[f32; 2]], space: u32) -> Option<([u32; 2], Vec<Spot>)> {
    let (mut before, mut after) = ([0.0_f32; 2], [0.0_f32; 2]);
    for (pivot, [from, size]) in pivots.iter().zip(boxes) {
        for k in 0..2 {
            before[k] = before[k].max((pivot[k] - from[k] as f32).ceil());
            after[k] = after[k].max(((from[k] + size[k]) as f32 - pivot[k]).ceil());
        }
    }
    let size = [0, 1].map(|k| (before[k] + after[k]).max(1.0) as u32);
    let step = size.map(|side| side + space * 2);
    let count = boxes.len() as u32;
    let across = (count as f32).sqrt().ceil() as u32;
    let spot = |n: u32| {
        let cell = [n % across, n / across];
        Spot { at: [0, 1].map(|k| cell[k] * step[k] + space), size, trimmed: [0; 2], whole: size, pivot: before }
    };
    (count > 0).then(|| ([across * step[0], count.div_ceil(across) * step[1]], (0..count).map(spot).collect()))
}

/// Spots as large as what is on them, as close as they fit on a page whose width is a power of two.
fn closely(sprites: &[&Picture], boxes: &[[[u32; 2]; 2]], pivots: &[[f32; 2]], space: u32) -> Option<([u32; 2], Vec<Spot>)> {
    let sizes: Vec<[u32; 2]> = boxes.iter().map(|[_, size]| *size).collect();
    let area: u64 = sizes.iter().map(|size| size.iter().map(|side| u64::from(side + space * 2)).product::<u64>()).sum();
    let longest = sizes.iter().flatten().max()? + space * 2;
    let least = longest.max((area as f64).sqrt() as u32).next_power_of_two();
    let pages = std::iter::successors(Some(least), |page| Some(page * 2)).take_while(|page| *page <= MOST);
    let (page, corners) = pages.filter_map(|page| Some((page, pack(&sizes, page, space)?))).next()?;
    let spot = |n: usize| {
        let ([from, size], pivot) = (boxes[n], pivots[n]);
        let pivot = [0, 1].map(|k| pivot[k] - from[k] as f32);
        Spot { at: corners[n], size, trimmed: from, whole: sprites[n].size.map(|side| side as u32), pivot }
    };
    let spots: Vec<Spot> = (0..sizes.len()).map(spot).collect();
    let high = spots.iter().map(|spot| spot.at[1] + spot.size[1] + space).max()?;
    Some(([page, high], spots))
}

/// Cuts a sheet into pieces of one size, row by row, without those that are clear.
pub fn slice(sheet: &Picture, piece: [usize; 2]) -> Vec<Picture> {
    let [w, h] = piece.map(|side| side.max(1));
    let corners = (0..sheet.size[1] / h).flat_map(|y| (0..sheet.size[0] / w).map(move |x| [x * w, y * h]));
    let cut = |[x, y]: [usize; 2]| {
        let rows = (y..y + h).flat_map(|y| &sheet.pixels[y * sheet.size[0] + x..][..w]);
        let pixels: Vec<Pixel> = rows.copied().collect();
        pixels.iter().any(|pixel| pixel[3] > 0).then_some(Picture { size: [w, h], pixels, at: [0; 2], whole: None })
    };
    corners.filter_map(cut).take(PIECES).collect()
}

/// Draws lines where a sheet of this size is cut, on `small`, a smaller copy of it.
pub fn draw_cuts(small: &mut Picture, sheet: [usize; 2], piece: [usize; 2]) {
    let scale = [0, 1].map(|k| small.size[k] as f32 / sheet[k].max(1) as f32);
    let piece = piece.map(|side| side.max(1) as f32);
    let is_cut = |at: i32, k: usize| {
        let cell = |at: i32| (at as f32 / scale[k] / piece[k]).floor();
        piece[k] * scale[k] > LEAST_CELL && at > 0 && cell(at) != cell(at - 1)
    };
    small.each(|[x, y], pixel| {
        if is_cut(x, 0) || is_cut(y, 1) {
            // Dark on light and light on dark shows on anything.
            let grey = if light(*pixel) > 0.5 && pixel[3] >= HALF { 0 } else { u8::MAX };
            *pixel = [grey, grey, grey, u8::MAX];
        }
    });
}
