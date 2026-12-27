//! The flood fill's region: what a click reaches, with the options of painting apps (QA gap review 29): fill by
//! the picture as seen (all layers), close small gaps in the lines, and grow the fill under the lines.
use super::buf::Rect;
use super::ops::flood_spans;

/// The most a gap can be closed or a fill grown, in pixels.
pub const MAX_REACH: i32 = 12;

fn mask_of(spans: &[(i32, i32, i32)], w: i32, h: i32) -> Vec<bool> {
    let mut m = vec![false; (w * h) as usize];
    for &(y, a, z) in spans {
        m[(y * w + a) as usize..=(y * w + z) as usize].fill(true);
    }
    m
}

fn spans_of(m: &[bool], w: i32, h: i32) -> Vec<(i32, i32, i32)> {
    let mut out = vec![];
    for y in 0..h {
        let row = &m[(y * w) as usize..((y + 1) * w) as usize];
        let mut x = 0;
        while x < w {
            if !row[x as usize] {
                x += 1;
                continue;
            }
            let a = x;
            while x < w && row[x as usize] {
                x += 1;
            }
            out.push((y, a, x - 1));
        }
    }
    out
}

/// Every pixel within `r` of a set pixel (a square reach): dilation. Erosion is this applied to the unset pixels.
fn spread(m: &[bool], w: i32, h: i32, r: i32) -> Vec<bool> {
    let on = |v: bool| v;
    let mut a = vec![false; m.len()];
    for y in 0..h {
        let mut last: i64 = i64::MIN / 2;
        let row = (y * w) as usize;
        let mut next = vec![i64::MAX / 2; w as usize];
        let mut n = i64::MAX / 2;
        for x in (0..w).rev() {
            if on(m[row + x as usize]) {
                n = x as i64;
            }
            next[x as usize] = n;
        }
        for x in 0..w {
            if on(m[row + x as usize]) {
                last = x as i64;
            }
            a[row + x as usize] = (x as i64 - last) <= r as i64 || next[x as usize] - x as i64 <= r as i64;
        }
    }
    let mut b = vec![false; m.len()];
    for x in 0..w {
        let mut last: i64 = i64::MIN / 2;
        let mut next = vec![i64::MAX / 2; h as usize];
        let mut n = i64::MAX / 2;
        for y in (0..h).rev() {
            if a[(y * w + x) as usize] {
                n = y as i64;
            }
            next[y as usize] = n;
        }
        for y in 0..h {
            if a[(y * w + x) as usize] {
                last = y as i64;
            }
            b[(y * w + x) as usize] = (y as i64 - last) <= r as i64 || next[y as usize] - y as i64 <= r as i64;
        }
    }
    b
}

/// The pixels connected to (x0, y0) inside `m`.
fn connected(m: &[bool], w: i32, h: i32, x0: i32, y0: i32) -> Vec<bool> {
    let mut seen = vec![false; m.len()];
    let mut st = vec![(x0, y0)];
    while let Some((x, y)) = st.pop() {
        let i = (y * w + x) as usize;
        if seen[i] || !m[i] {
            continue;
        }
        let (mut xl, mut xr) = (x, x);
        while xl > 0 && m[(y * w + xl - 1) as usize] && !seen[(y * w + xl - 1) as usize] {
            xl -= 1;
        }
        while xr < w - 1 && m[(y * w + xr + 1) as usize] && !seen[(y * w + xr + 1) as usize] {
            xr += 1;
        }
        for i in xl..=xr {
            seen[(y * w + i) as usize] = true;
            if y > 0 && m[((y - 1) * w + i) as usize] && !seen[((y - 1) * w + i) as usize] {
                st.push((i, y - 1));
            }
            if y < h - 1 && m[((y + 1) * w + i) as usize] && !seen[((y + 1) * w + i) as usize] {
                st.push((i, y + 1));
            }
        }
    }
    seen
}

/// The pixel of `core` nearest (x, y), within `reach` each way: a click close to a line still finds the part of the
/// region on its side of the line.
fn nearest_core(core: &[bool], w: i32, h: i32, x: i32, y: i32, reach: i32) -> Option<(i32, i32)> {
    if core[(y * w + x) as usize] {
        return Some((x, y));
    }
    let mut best: Option<(i32, (i32, i32))> = None;
    for ny in (y - reach).max(0)..=(y + reach).min(h - 1) {
        for nx in (x - reach).max(0)..=(x + reach).min(w - 1) {
            let d = (nx - x).pow(2) + (ny - y).pow(2);
            if core[(ny * w + nx) as usize] && best.is_none_or(|b| d < b.0) {
                best = Some((d, (nx, ny)));
            }
        }
    }
    best.map(|b| b.1)
}

/// The runs a flood fill from (x, y) covers in `px` (RGBA, w by h). `gap` closes openings in the lines up to that
/// many pixels wide on each side (the region is eroded, the part the click reaches kept, and grown back inside the
/// original region); `grow` then spreads the fill that many pixels further, under the lines.
#[allow(clippy::too_many_arguments)]
pub fn region(px: &[u8], w: i32, h: i32, x: i32, y: i32, tol: f32, sel: Option<Rect>, gap: i32, grow: i32) -> Vec<(i32, i32, i32)> {
    let spans = flood_spans(px, w, h, x, y, tol, sel);
    if spans.is_empty() || (gap <= 0 && grow <= 0) {
        return spans;
    }
    let gap = gap.clamp(0, MAX_REACH);
    let grow = grow.clamp(0, MAX_REACH);
    // The work stays inside the region's box widened by the reach (B5): nothing farther can change.
    let reach = gap.max(grow);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for &(sy, a, z) in &spans {
        (x0, y0, x1, y1) = (x0.min(a), y0.min(sy), x1.max(z), y1.max(sy));
    }
    let (x0, y0) = ((x0 - reach).max(0), (y0 - reach).max(0));
    let (cw, ch) = ((x1 + reach).min(w - 1) - x0 + 1, (y1 + reach).min(h - 1) - y0 + 1);
    let local: Vec<(i32, i32, i32)> = spans.iter().map(|&(sy, a, z)| (sy - y0, a - x0, z - x0)).collect();
    let (x, y) = (x - x0, y - y0);
    let mut m = mask_of(&local, cw, ch);
    if gap > 0 {
        // Eroding: a pixel stays only if nothing unset is within reach (outside the canvas is not unset; past the
        // box's other edges nothing is within reach of the region).
        let unset: Vec<bool> = m.iter().map(|v| !v).collect();
        let near_wall = spread(&unset, cw, ch, gap);
        let core: Vec<bool> = m.iter().zip(&near_wall).map(|(a, wall)| *a && !*wall).collect();
        if let Some((sx, sy)) = nearest_core(&core, cw, ch, x, y, 2 * gap + 1) {
            let reached = connected(&core, cw, ch, sx, sy);
            let back = spread(&reached, cw, ch, gap);
            m = m.iter().zip(&back).map(|(a, b)| *a && *b).collect();
        }
    }
    if grow > 0 {
        let wide = spread(&m, cw, ch, grow);
        m = match sel {
            Some(s) => (0..m.len()).map(|i| wide[i] && s.contains(i as i32 % cw + x0, i as i32 / cw + y0)).collect(),
            None => wide,
        };
    }
    spans_of(&m, cw, ch).into_iter().map(|(sy, a, z)| (sy + y0, a + x0, z + x0)).collect()
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/fill/tests.rs"]
mod tests;
