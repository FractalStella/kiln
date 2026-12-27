//! The drawing of one character, a square of ink (how much covers each dot), and what changes it.
use super::*;
use std::sync::OnceLock;

/// One character's ink, `CELL` by `CELL`. The document, its undo steps and a font being built share it (`Arc`), and it
/// keeps itself packed for the project file once it was saved.
pub struct Drawing {
    ink: Vec<u8>,
    packed: OnceLock<Vec<u8>>,
}
/// The box around the ink: left, top, right and bottom, the last two still inked.
pub(super) type Ink = (usize, usize, usize, usize);
pub(super) type Drawings = HashMap<char, Arc<Drawing>>;

impl Drawing {
    pub(super) fn new(ink: Vec<u8>) -> Arc<Drawing> {
        Arc::new(Drawing { ink, packed: OnceLock::new() })
    }
    /// One read from a project; None when it is not a picture.
    pub(super) fn unpack(png: &[u8]) -> Option<Arc<Drawing>> {
        let side = CELL as u32;
        let read = crate::imgfmt::load(png).ok()?.to_luma8();
        if read.dimensions() == (side, side) {
            return Some(Arc::new(Drawing { ink: read.into_raw(), packed: OnceLock::from(png.to_vec()) }));
        }
        Some(Drawing::new(image::imageops::resize(&read, side, side, image::imageops::FilterType::Triangle).into_raw()))
    }
    /// The ink as a PNG.
    pub(super) fn packed(&self) -> &[u8] {
        let side = CELL as u32;
        // Packing into memory fails only for a wrong size, which `ink` never has.
        self.packed.get_or_init(|| crate::imgfmt::png(side, side, &self.ink, image::ExtendedColorType::L8).unwrap_or_default())
    }
    /// The ink of `drawing` to change; whoever shares it keeps what it had.
    pub(super) fn ink_mut(drawing: &mut Arc<Drawing>) -> &mut [u8] {
        let own = Arc::make_mut(drawing);
        own.packed = OnceLock::new();
        &mut own.ink
    }
    pub(super) fn is_blank(&self) -> bool {
        self.ink.iter().all(|v| *v == 0)
    }
}
/// Only made to be changed, so without the packed copy.
impl Clone for Drawing {
    fn clone(&self) -> Drawing {
        Drawing { ink: self.ink.clone(), packed: OnceLock::new() }
    }
}
impl PartialEq for Drawing {
    fn eq(&self, other: &Drawing) -> bool {
        self.ink == other.ink
    }
}
impl Eq for Drawing {}
impl std::ops::Deref for Drawing {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.ink
    }
}
impl std::fmt::Debug for Drawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Drawing")
    }
}

/// The characters whose drawing is not the same in both. Pure.
pub(super) fn changed(a: &Drawings, b: &Drawings) -> Vec<char> {
    let mut all: Vec<char> = a.keys().chain(b.keys()).copied().filter(|c| a.get(c) != b.get(c)).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// A copied picture as ink: what is dark and solid, or in a see-through picture what is solid. It is made to fit and
/// stands in the middle.
pub(super) fn from_picture(picture: &egui::ColorImage) -> Vec<u8> {
    let [w, h] = picture.size;
    let mut out = vec![0u8; CELL * CELL];
    let (Ok(wide), Ok(high)) = (u32::try_from(w), u32::try_from(h)) else { return out };
    let see_through = picture.pixels.iter().any(|c| c.a() < 128);
    let ink = picture.pixels.iter().map(|c| {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        let light = if see_through { 0.0 } else { (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0 };
        (a as f32 * (1.0 - light)) as u8
    });
    let Some(ink) = image::GrayImage::from_raw(wide, high, ink.collect()).filter(|i| !i.is_empty()) else { return out };
    let k = (CELL as f32 / w.max(h) as f32).min(1.0);
    let size = |v: usize| ((v as f32 * k).round() as u32).clamp(1, CELL as u32);
    let small = if k < 1.0 { image::imageops::resize(&ink, size(w), size(h), image::imageops::FilterType::Triangle) } else { ink };
    let (left, top) = ((CELL - small.width() as usize) / 2, (CELL - small.height() as usize) / 2);
    for (x, y, dot) in small.enumerate_pixels() {
        out[(top + y as usize) * CELL + left + x as usize] = dot.0[0];
    }
    out
}

pub(super) fn ink_box(m: &[u8]) -> Option<Ink> {
    let (mut x0, mut y0, mut x1, mut y1) = (CELL, CELL, 0usize, 0usize);
    for y in 0..CELL {
        let row = &m[y * CELL..(y + 1) * CELL];
        if let Some(a) = row.iter().position(|v| *v > 127) {
            let b = row.iter().rposition(|v| *v > 127).unwrap_or(a);
            x0 = x0.min(a);
            x1 = x1.max(b);
            y0 = y0.min(y);
            y1 = y;
        }
    }
    (x0 <= x1).then_some((x0, y0, x1, y1))
}
pub(super) fn stamp(m: &mut [u8], cx: f32, cy: f32, rx: f32, ry: f32, ang: f32, erase: bool) {
    let (rx, ry) = (rx.max(0.5), ry.max(0.5));
    let r = rx.max(ry) + 1.5;
    let lim = CELL as i32 - 1;
    let (x0, x1, y0, y1) = (
        ((cx - r).floor() as i32).max(0),
        ((cx + r).ceil() as i32).min(lim),
        ((cy - r).floor() as i32).max(0),
        ((cy + r).ceil() as i32).min(lim),
    );
    let (s, c) = ang.sin_cos();
    let small = rx.min(ry);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let (u, v) = ((dx * c + dy * s) / rx, (dy * c - dx * s) / ry);
            let cov = ((1.0 - (u * u + v * v).sqrt()) * small + 0.5).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let a = (cov * 255.0) as u8;
            let p = &mut m[y as usize * CELL + x as usize];
            *p = if erase { (*p).min(255 - a) } else { (*p).max(a) };
        }
    }
}
pub(super) fn flood(m: &mut [u8], x: usize, y: usize, erase: bool) -> bool {
    let inside = |v: u8| (v > 127) == erase;
    if !inside(m[y * CELL + x]) {
        return true;
    }
    let mut seen = vec![false; CELL * CELL];
    let mut stack = vec![(x, y)];
    let mut found = vec![];
    seen[y * CELL + x] = true;
    while let Some((x, y)) = stack.pop() {
        if !erase && (x == 0 || y == 0 || x == CELL - 1 || y == CELL - 1) {
            return false;
        }
        found.push(y * CELL + x);
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= CELL as i32 || ny >= CELL as i32 {
                continue;
            }
            let k = ny as usize * CELL + nx as usize;
            if !seen[k] && inside(m[k]) {
                seen[k] = true;
                stack.push((nx as usize, ny as usize));
            }
        }
    }
    for k in found {
        m[k] = if erase { 0 } else { 255 };
    }
    if erase {
        for _ in 0..2 {
            let old = m.to_vec();
            for y in 1..CELL - 1 {
                for x in 1..CELL - 1 {
                    let k = y * CELL + x;
                    if old[k] > 0 && old[k] <= 127 && seen.get(k).is_some() && [k - 1, k + 1, k - CELL, k + CELL].iter().any(|n| seen[*n]) {
                        m[k] = 0;
                        seen[k] = true;
                    }
                }
            }
        }
    }
    true
}
pub(super) fn shift(m: &[u8], dx: i32, dy: i32) -> Vec<u8> {
    let mut out = vec![0u8; CELL * CELL];
    let n = CELL as i32;
    for y in 0..n {
        let sy = y - dy;
        if sy < 0 || sy >= n {
            continue;
        }
        for x in 0..n {
            let sx = x - dx;
            if sx >= 0 && sx < n {
                out[(y * n + x) as usize] = m[(sy * n + sx) as usize];
            }
        }
    }
    out
}
pub(super) fn strip_dot(m: &mut [u8]) {
    let Some((_, y0, _, y1)) = ink_box(m) else { return };
    let empty = |y: usize| m[y * CELL..(y + 1) * CELL].iter().all(|v| *v <= 127);
    if let Some(gap) = (y0..y1).rev().find(|y| empty(*y)) {
        for v in &mut m[..gap * CELL] {
            *v = 0;
        }
    }
}
pub(super) fn compose(base: &[u8], mark: &[u8], place: chars::Place) -> Option<Vec<u8>> {
    let (bx0, by0, bx1, _) = ink_box(base)?;
    let (mx0, my0, mx1, my1) = ink_box(mark)?;
    let (mw, mh) = ((mx1 - mx0 + 1) as i32, (my1 - my0 + 1) as i32);
    let mid = (bx0 + bx1 + 1) as i32 / 2;
    let gap = 18;
    let (tx, ty) = match place {
        chars::Place::Above => (mid - mw / 2, by0 as i32 - gap - mh),
        chars::Place::AboveLeft => (bx0 as i32 - mw * 3 / 4, by0 as i32),
        chars::Place::Below => (mid - mw / 2, BASE as i32 - 6),
        // A caron on a tall letter stands beside its top as an apostrophe.
        chars::Place::Right => (bx1 as i32 + 1 + gap / 2, by0 as i32),
        chars::Place::BelowRight => (bx1 as i32 + 1 - mw, BASE as i32 - 6),
    };
    let (tx, ty) = (tx.clamp(0, (CELL as i32 - mw).max(0)), ty.clamp(0, (CELL as i32 - mh).max(0)));
    let mut out = base.to_vec();
    for y in 0..mh {
        for x in 0..mw {
            let (sx, sy, dx, dy) = (mx0 as i32 + x, my0 as i32 + y, tx + x, ty + y);
            if dx < CELL as i32 && dy < CELL as i32 {
                let d = &mut out[dy as usize * CELL + dx as usize];
                *d = (*d).max(mark[sy as usize * CELL + sx as usize]);
            }
        }
    }
    Some(out)
}
pub(super) fn thumb_image(m: &[u8]) -> egui::ColorImage {
    let k = CELL / THUMB;
    let mut px = Vec::with_capacity(THUMB * THUMB);
    for y in 0..THUMB {
        for x in 0..THUMB {
            let mut s = 0u32;
            for yy in 0..k {
                for xx in 0..k {
                    s += m[(y * k + yy) * CELL + x * k + xx] as u32;
                }
            }
            let a = (s / (k * k) as u32) as u8;
            px.push(Color32::from_rgba_premultiplied(a, a, a, a));
        }
    }
    egui::ColorImage::new([THUMB, THUMB], px)
}
pub(super) fn full_image(m: Option<&[u8]>) -> egui::ColorImage {
    match m {
        Some(m) => egui::ColorImage::new([CELL, CELL], m.iter().map(|a| Color32::from_rgba_premultiplied(*a, *a, *a, *a)).collect()),
        None => egui::ColorImage::filled([CELL, CELL], Color32::TRANSPARENT),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/ink/tests.rs"]
mod tests;
