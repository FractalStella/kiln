//! The printable template: pages of boxes with guide lines, one box per character, plus four corner squares and a page code so a
//! scan or photo of a filled-in page can be lined up again and every box read back as a glyph.
use super::{chars, CELL};
use ab_glyph::{Font, ScaleFont};
use serde::{Deserialize, Serialize};

/// Paper sizes at 300 dpi.
pub const PAPERS: [(&str, u32, u32); 2] = [("A4", 2480, 3508), ("US Letter", 2550, 3300)];
/// Box sizes in pixels at 300 dpi.
pub const BOXES: [(&str, u32); 3] = [("Small boxes (20 mm)", 236), ("Medium boxes (26 mm)", 307), ("Large boxes (35 mm)", 413)];

/// What was printed: kept in the project so a filled-in page is read with the layout it was made with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Layout { pub paper: u8, pub cell: u32, pub pages: Vec<Vec<char>>, /** which export this was (0-7), printed on the page so older printouts still read correctly */ #[serde(default)] pub batch: u8 }

const MARK: f32 = 64.0;      // corner square size
const MARK_AT: f32 = 100.0;  // its centre, from the page edges
const LABEL: u32 = 38;       // strip above each box that names the character
const BITS: usize = 11;

pub struct Grid { pub cols: u32, pub rows: u32, pub x0: u32, pub y0: u32, pub cell: u32, pub px: u32, pub py: u32, pub w: u32, pub h: u32 }
impl Grid {
    pub fn per_page(&self) -> usize { (self.cols * self.rows) as usize }
    /// Top-left of box `k` on the page.
    pub fn at(&self, k: usize) -> (u32, u32) { let (c, r) = (k as u32 % self.cols, k as u32 / self.cols); (self.x0 + c * self.px, self.y0 + r * self.py + LABEL) }
}
pub fn grid(paper: u8, cell: u32) -> Grid {
    let (_, w, h) = PAPERS[(paper as usize).min(PAPERS.len() - 1)]; let cell = cell.clamp(120, 900);
    let (left, top, bottom, gap_x, gap_y) = (170u32, 250u32, 190u32, 26u32, 16u32);
    let (gw, gh) = (w - 2 * left, h - top - bottom);
    let cols = ((gw + gap_x) / (cell + gap_x)).max(1); let rows = ((gh + gap_y) / (cell + LABEL + gap_y)).max(1);
    let used = cols * cell + (cols - 1) * gap_x;
    Grid { cols, rows, x0: left + (gw.saturating_sub(used)) / 2, y0: top, cell, px: cell + gap_x, py: cell + LABEL + gap_y, w, h }
}
pub fn paginate(list: &[char], paper: u8, cell: u32, batch: u8) -> Layout {
    let g = grid(paper, cell);
    Layout { paper, cell, batch: batch & 7, pages: list.chunks(g.per_page().max(1)).take(64).map(|c| c.to_vec()).collect() }
}
fn mark_centres(w: f32, h: f32) -> [[f32; 2]; 4] { [[MARK_AT, MARK_AT], [w - MARK_AT, MARK_AT], [MARK_AT, h - MARK_AT], [w - MARK_AT, h - MARK_AT]] }
fn bit_centre(k: usize, w: f32, h: f32) -> [f32; 2] { [w * 0.5 + (k as f32 - (BITS as f32 - 1.0) * 0.5) * 46.0, h - MARK_AT] }
/// The page code as printed squares: six bits of the page number, three of the export batch, a parity bit, and one square that is always filled.
fn page_bits(page: usize, batch: u8) -> [bool; BITS] { let v = (page & 63) | ((batch as usize & 7) << 6); let mut b = [false; BITS]; let mut ones = 0; for k in 0..9 { b[k] = v >> k & 1 == 1; ones += b[k] as u32; } b[9] = ones % 2 == 0; b[10] = true; b }

// ---------------------------------------------------------------------------------------------------------------- drawing the page
struct Canvas { w: u32, h: u32, px: Vec<u8> }
impl Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y.max(0)..(y + h).min(self.h as i32) { for xx in x.max(0)..(x + w).min(self.w as i32) { let i = (yy as usize * self.w as usize + xx as usize) * 3; self.px[i..i + 3].copy_from_slice(&c); } }
    }
    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: [u8; 3]) { self.rect(x, y, w, t, c); self.rect(x, y + h - t, w, t, c); self.rect(x, y, t, h, c); self.rect(x + w - t, y, t, h, c); }
    fn dashes(&mut self, x: i32, y: i32, w: i32, t: i32, c: [u8; 3]) { let mut k = 0; while k < w { self.rect(x + k, y, 14.min(w - k), t, c); k += 24; } }
    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; } let i = (y as usize * self.w as usize + x as usize) * 3;
        for k in 0..3 { self.px[i + k] = (self.px[i + k] as f32 * (1.0 - a) + c[k] as f32 * a) as u8; }
    }
}
struct Faces(Vec<ab_glyph::FontArc>);
impl Faces {
    fn new() -> Option<Faces> { let v = super::fallback::builtin_faces(); (!v.is_empty()).then_some(Faces(v)) }
    fn face(&self, c: char) -> Option<&ab_glyph::FontArc> { self.0.iter().find(|f| f.glyph_id(c).0 != 0) }
    fn has(&self, c: char) -> bool { self.face(c).is_some() }
    /// Draw `text` with its baseline at `y`, starting at `x`; returns the x after it.
    fn text(&self, cv: &mut Canvas, text: &str, mut x: f32, y: f32, size: f32, col: [u8; 3]) -> f32 {
        for c in text.chars() {
            let Some(f) = self.face(c) else { continue }; let sf = f.as_scaled(ab_glyph::PxScale::from(size)); let id = f.glyph_id(c);
            if let Some(o) = f.outline_glyph(id.with_scale_and_position(size, ab_glyph::point(x, y))) { let b = o.px_bounds(); o.draw(|gx, gy, cov| cv.blend(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, col, cov.min(1.0))); }
            x += sf.h_advance(id);
        }
        x
    }
    fn width(&self, text: &str, size: f32) -> f32 { text.chars().filter_map(|c| self.face(c).map(|f| f.as_scaled(ab_glyph::PxScale::from(size)).h_advance(f.glyph_id(c)))).sum() }
}

/// Guide heights as rows of the glyph canvas: ascender, capital height, x-height, baseline, descender.
pub type Guides = [f32; 5];

/// One page as RGB pixels (`grid(..).w` by `.h`).
/// `labels` names characters that have no picture of their own (ligatures: the letters they join).
pub fn render(layout: &Layout, page: usize, font_name: &str, guides: &Guides, faint_letters: bool, labels: &std::collections::HashMap<char, String>) -> Vec<u8> {
    let g = grid(layout.paper, layout.cell); let mut cv = Canvas { w: g.w, h: g.h, px: vec![255; (g.w * g.h * 3) as usize] };
    let faces = Faces::new(); let (wf, hf) = (g.w as f32, g.h as f32);
    for m in mark_centres(wf, hf) { cv.rect((m[0] - MARK * 0.5) as i32, (m[1] - MARK * 0.5) as i32, MARK as i32, MARK as i32, [0, 0, 0]); }
    for (k, on) in page_bits(page, layout.batch).iter().enumerate() { let c = bit_centre(k, wf, hf); let (x, y) = ((c[0] - 14.0) as i32, (c[1] - 14.0) as i32); if *on { cv.rect(x, y, 28, 28, [0, 0, 0]); } else { cv.frame(x, y, 28, 28, 2, [205, 210, 216]); } }
    if let Some(f) = &faces {
        let title = if font_name.trim().is_empty() { "Font template" } else { font_name.trim() };
        let x = f.text(&mut cv, title, 190.0, 118.0, 46.0, [40, 40, 40]);
        f.text(&mut cv, &format!("page {} of {}", page + 1, layout.pages.len().max(1)), x + 28.0, 118.0, 30.0, [130, 130, 130]);
        f.text(&mut cv, "Draw each character in its box with a dark pen, sitting on the darker line. Keep the four corner squares in the scan or photo.", 190.0, 176.0, 27.0, [110, 110, 110]);
    }
    let (edge, base, soft) = ([196, 212, 228], [160, 196, 228], [204, 220, 236]); let s = g.cell as f32 / CELL as f32;
    for (k, ch) in layout.pages.get(page).map(|p| p.as_slice()).unwrap_or(&[]).iter().enumerate() {
        let (x, y) = g.at(k); let (x, y, c) = (x as i32, y as i32, g.cell as i32);
        if let Some(f) = &faces {
            let name = labels.get(ch).cloned().unwrap_or_else(|| ch.to_string());
            let shown = !ch.is_whitespace() && name.chars().all(|c| f.has(c));
            if shown { f.text(&mut cv, &name, x as f32 + 2.0, y as f32 - 9.0, 30.0, [60, 60, 60]); }
            let code = chars::code(*ch); f.text(&mut cv, &code, (x + c) as f32 - f.width(&code, 17.0) - 2.0, y as f32 - 10.0, 17.0, [165, 165, 165]);
            if faint_letters && shown { let size = (guides[3] - guides[1]) * s / 0.72; let size = size.min(c as f32 * 0.9 / f.width(&name, 1.0).max(0.01)); let w = f.width(&name, size); f.text(&mut cv, &name, x as f32 + (c as f32 - w) * 0.5, y as f32 + guides[3] * s, size, [226, 231, 237]); }
        }
        for (i, gy) in guides.iter().enumerate() { let yy = y + (gy * s) as i32; if yy <= y + 3 || yy >= y + c - 3 { continue; } if i == 3 { cv.rect(x, yy - 1, c, 3, base); } else { cv.dashes(x, yy - 1, c, 2, soft); } }
        cv.frame(x, y, c, c, 3, edge);
    }
    cv.px
}

// ---------------------------------------------------------------------------------------------------------------- reading a page back
/// Grayscale picture of a scan, stretched so paper is 1.0 and ink is 0.0. Half brightness, half strongest channel: the pale blue guides stay near paper white
/// (also when printed in gray) while black, blue and pencil strokes stay dark.
struct Gray { w: usize, h: usize, v: Vec<f32> }
impl Gray {
    fn new(img: &image::RgbaImage) -> Gray {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let lum: Vec<u8> = img.as_raw().chunks_exact(4).map(|p| { let a = p[3] as f32 / 255.0; let l = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32; let top = p[0].max(p[1]).max(p[2]) as f32; ((l * 0.5 + top * 0.5) * a + 255.0 * (1.0 - a)) as u8 }).collect();
        let mut hist = [0usize; 256]; for l in &lum { hist[*l as usize] += 1; }
        let pct = |f: f64| -> f32 { let want = (lum.len() as f64 * f) as usize; let mut acc = 0; for (k, n) in hist.iter().enumerate() { acc += n; if acc > want { return k as f32; } } 255.0 };
        let (mut black, mut white) = (pct(0.001), pct(0.9)); if white < 100.0 { white = 255.0; } if white - black < 60.0 { black = 0.0; }
        Gray { w, h, v: lum.iter().map(|l| ((*l as f32 - black) / (white - black)).clamp(0.0, 1.0)).collect() }
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = ((x - 0.5).clamp(0.0, self.w as f32 - 1.001), (y - 0.5).clamp(0.0, self.h as f32 - 1.001)); let (x0, y0) = (x as usize, y as usize); let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |xx: usize, yy: usize| self.v[yy * self.w + xx];
        (p(x0, y0) * (1.0 - fx) + p(x0 + 1, y0) * fx) * (1.0 - fy) + (p(x0, y0 + 1) * (1.0 - fx) + p(x0 + 1, y0 + 1) * fx) * fy
    }
    /// The solid dark square nearest to being a corner mark inside the given corner of the picture.
    fn find_mark(&self, right: bool, bottom: bool) -> Option<[f32; 2]> {
        let (rw, rh) = ((self.w as f32 * 0.2) as usize, (self.h as f32 * 0.16) as usize); if rw < 8 || rh < 8 { return None; }
        let (ox, oy) = (if right { self.w - rw } else { 0 }, if bottom { self.h - rh } else { 0 });
        let dark = |x: usize, y: usize| self.v[(oy + y) * self.w + ox + x] < 0.4;
        let mut seen = vec![false; rw * rh]; let mut best: Option<(f32, [f32; 2])> = None; let (lo, hi) = (self.w as f32 * 0.011, self.w as f32 * 0.055);
        let mut stack = Vec::new();
        for sy in 0..rh { for sx in 0..rw {
            if seen[sy * rw + sx] || !dark(sx, sy) { continue; }
            let (mut n, mut sumx, mut sumy, mut x0, mut y0, mut x1, mut y1) = (0usize, 0f64, 0f64, sx, sy, sx, sy);
            seen[sy * rw + sx] = true; stack.push((sx, sy));
            while let Some((x, y)) = stack.pop() {
                n += 1; sumx += x as f64; sumy += y as f64; x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] { let (nx, ny) = (x as i32 + dx, y as i32 + dy); if nx < 0 || ny < 0 || nx >= rw as i32 || ny >= rh as i32 { continue; } let (nx, ny) = (nx as usize, ny as usize); if !seen[ny * rw + nx] && dark(nx, ny) { seen[ny * rw + nx] = true; stack.push((nx, ny)); } }
            }
            let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32); if bw < lo || bh < lo || bw > hi || bh > hi { continue; }
            let (aspect, fill) = (bw / bh, n as f32 / (bw * bh)); if !(0.6..=1.67).contains(&aspect) || fill < 0.78 { continue; }
            let score = fill - (1.0 - aspect).abs() * 0.5;
            if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, [ox as f32 + (sumx / n as f64) as f32 + 0.5, oy as f32 + (sumy / n as f64) as f32 + 0.5])); }
        } }
        best.map(|b| b.1)
    }
}

/// The projective map taking four points to four others (page to picture), as a 3x3 matrix in row order.
fn homography(from: &[[f32; 2]; 4], to: &[[f32; 2]; 4]) -> Option<[f64; 9]> {
    let mut m = [[0f64; 9]; 8];
    for k in 0..4 { let (x, y, u, v) = (from[k][0] as f64, from[k][1] as f64, to[k][0] as f64, to[k][1] as f64);
        m[k * 2] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u]; m[k * 2 + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v]; }
    for c in 0..8 {
        let p = (c..8).max_by(|a, b| m[*a][c].abs().total_cmp(&m[*b][c].abs()))?; if m[p][c].abs() < 1e-9 { return None; } m.swap(c, p);
        let d = m[c][c]; for k in c..9 { m[c][k] /= d; }
        for r in 0..8 { if r != c { let f = m[r][c]; if f != 0.0 { for k in c..9 { m[r][k] -= f * m[c][k]; } } } }
    }
    Some([m[0][8], m[1][8], m[2][8], m[3][8], m[4][8], m[5][8], m[6][8], m[7][8], 1.0])
}
fn project(h: &[f64; 9], x: f32, y: f32) -> (f32, f32) { let (x, y) = (x as f64, y as f64); let w = h[6] * x + h[7] * y + h[8]; (((h[0] * x + h[1] * y + h[2]) / w) as f32, ((h[3] * x + h[4] * y + h[5]) / w) as f32) }

pub struct Read { pub page: usize, /** the corner squares were found (otherwise the picture was taken to be the whole page) */ pub aligned: bool, pub glyphs: Vec<(char, Vec<u8>)> }

/// A picture lined up with a page layout: page coordinates go in, paper brightness comes out.
struct Lined<'a> { gray: &'a Gray, h: [f64; 9], aligned: bool, w: f32, hgt: f32 }
impl<'a> Lined<'a> {
    fn new(gray: &'a Gray, paper: u8) -> Result<Lined<'a>, String> {
        let g = grid(paper, BOXES[0].1); let (wf, hf) = (g.w as f32, g.h as f32);
        let found = [gray.find_mark(false, false), gray.find_mark(true, false), gray.find_mark(false, true), gray.find_mark(true, true)];
        let (h, aligned) = match found {
            [Some(a), Some(b), Some(c), Some(d)] => (homography(&mark_centres(wf, hf), &[a, b, c, d]).ok_or("The corner squares could not be lined up")?, true),
            _ => {
                let (ra, rb) = (gray.w as f32 / gray.h as f32, wf / hf);
                if (ra / rb - 1.0).abs() > 0.05 { return Err("Could not find the four black corner squares. Scan or photograph the whole page, upright, with all four corners in view".into()); }
                ([gray.w as f64 / g.w as f64, 0.0, 0.0, 0.0, gray.h as f64 / g.h as f64, 0.0, 0.0, 0.0, 1.0], false)
            }
        };
        Ok(Lined { gray, h, aligned, w: wf, hgt: hf })
    }
    fn sample(&self, x: f32, y: f32) -> f32 { let (u, v) = project(&self.h, x, y); self.gray.at(u, v) }
    /// The printed page code, if it reads cleanly: (page, batch).
    fn code(&self) -> Option<(usize, u8)> {
        if !self.aligned { return None; }
        let bit = |k: usize| { let c = bit_centre(k, self.w, self.hgt); let mut s = 0.0; for dy in -2..=2 { for dx in -2..=2 { s += self.sample(c[0] + dx as f32 * 3.0, c[1] + dy as f32 * 3.0); } } s / 25.0 < 0.45 };
        let bits: Vec<bool> = (0..BITS).map(bit).collect(); let v = (0..9).fold(0usize, |a, k| a | (bits[k] as usize) << k); let (page, batch) = (v & 63, (v >> 6) as u8);
        (bits[10] && page_bits(page, batch)[9] == bits[9]).then_some((page, batch))
    }
}

/// Read a filled-in page. `layouts` are the exports made from this project, oldest first; the code printed on the page says which one it
/// belongs to. `page_hint` is used when that code cannot be read. `threshold` (0.3 to 0.7) is how dark a stroke has to be: higher picks up
/// pencil and faint ink, lower ignores smudges.
pub fn read(img: &image::RgbaImage, layouts: &[Layout], page_hint: usize, threshold: f32) -> Result<Read, String> {
    use rayon::prelude::*;
    let usable = |l: &&Layout| !l.pages.is_empty();
    let Some(latest) = layouts.iter().rev().find(usable) else { return Err("Export a template from this project first, so Kiln knows where each character is on the page".into()) };
    let gray = Gray::new(img);
    if gray.w < 200 || gray.h < 200 { return Err("That picture is too small to be a template page".into()); }
    let mut lined = Lined::new(&gray, latest.paper)?;
    let layout = lined.code().and_then(|(_, batch)| layouts.iter().rev().filter(usable).find(|l| l.batch == batch)).unwrap_or(latest);
    if layout.paper != latest.paper { lined = Lined::new(&gray, layout.paper)?; }
    let page = match lined.code() { Some((p, b)) if b == layout.batch && p < layout.pages.len() => p, _ => page_hint.min(layout.pages.len() - 1) };
    let g = grid(layout.paper, layout.cell);
    let (lo, hi) = (threshold - 0.12, threshold + 0.12); let step = g.cell as f32 / CELL as f32; let edge = 12usize;
    let glyphs: Vec<(char, Vec<u8>)> = layout.pages[page].par_iter().enumerate().filter_map(|(k, ch)| {
        let (x0, y0) = g.at(k); let mut m = vec![0u8; CELL * CELL]; let mut ink = 0usize;
        for y in edge..CELL - edge { for x in edge..CELL - edge {
            let l = lined.sample(x0 as f32 + (x as f32 + 0.5) * step, y0 as f32 + (y as f32 + 0.5) * step);
            let a = (((hi - l) / (hi - lo)).clamp(0.0, 1.0) * 255.0) as u8; if a > 127 { ink += 1; } m[y * CELL + x] = a;
        } }
        (ink >= 24).then_some((*ch, m))
    }).collect();
    Ok(Read { page, aligned: lined.aligned, glyphs })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn guides() -> Guides { [40.0, 80.0, 168.0, 360.0, 460.0] }
    fn page(layout: &Layout, n: usize) -> image::RgbaImage { let g = grid(layout.paper, layout.cell); let rgb = render(layout, n, "Test", &guides(), true, &Default::default()); image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(g.w, g.h, rgb).unwrap()).to_rgba8() }
    fn scribble(img: &mut image::RgbaImage, g: &Grid, k: usize) { let (x, y) = g.at(k); for dy in 0..g.cell / 2 { for dx in 0..10 { img.put_pixel(x + g.cell / 3 + dx, y + g.cell / 4 + dy, image::Rgba([20, 20, 30, 255])); } } }
    #[test] fn layout_fits_the_paper() { for p in 0..PAPERS.len() as u8 { for (_, c) in BOXES { let g = grid(p, c); let (x, y) = g.at(g.per_page() - 1); assert!(x + g.cell <= g.w - 150 && y + g.cell <= g.h - 150 && g.per_page() >= 12); } } }
    #[test] fn empty_page_reads_as_nothing_and_knows_its_number() {
        let list: Vec<char> = (0..150u32).filter_map(|k| char::from_u32(0x41 + k)).collect(); let lay = paginate(&list, 0, BOXES[1].1, 5); assert!(lay.pages.len() >= 3);
        let old = paginate(&list[..20], 1, BOXES[2].1, 4); let r = read(&page(&lay, 2), &[lay.clone(), old.clone()], 0, 0.55).unwrap(); assert!(r.aligned); assert_eq!(r.page, 2);
        // a page from the older export (other paper, other boxes) is still matched to its own layout
        let mut p = page(&old, 0); let g = grid(old.paper, old.cell); scribble(&mut p, &g, 3); let r2 = read(&p, &[old, lay.clone()], 0, 0.55).unwrap(); assert_eq!(r2.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec![list[3]]); assert!(r.glyphs.is_empty(), "guides or labels were read as ink: {:?}", r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>());
    }
    #[test] fn drawn_boxes_come_back_even_from_a_shrunk_shifted_scan() {
        let list: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect(); let lay = paginate(&list, 0, BOXES[1].1, 0); let g = grid(lay.paper, lay.cell);
        let mut img = page(&lay, 0); scribble(&mut img, &g, 0); scribble(&mut img, &g, 7);
        let r = read(&img, std::slice::from_ref(&lay), 0, 0.55).unwrap(); assert_eq!(r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec!['A', 'H']);
        // the stroke lands where it was drawn: a third of the way across, upper middle
        let m = &r.glyphs[0].1; assert!(m[(CELL / 2) * CELL + CELL / 3 + 8] > 200 && m[(CELL / 2) * CELL + CELL * 3 / 4] == 0);
        // a smaller scan with a white border around the page
        let small = image::imageops::resize(&img, 1240, 1754, image::imageops::FilterType::Triangle); let mut scan = image::RgbaImage::from_pixel(1400, 1900, image::Rgba([250, 250, 250, 255])); image::imageops::overlay(&mut scan, &small, 90, 60);
        let r = read(&scan, std::slice::from_ref(&lay), 0, 0.55).unwrap(); assert!(r.aligned); assert_eq!(r.glyphs.iter().map(|g| g.0).collect::<Vec<_>>(), vec!['A', 'H']);
    }
    #[test] fn homography_maps_the_corners() { let a = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [10.0, 10.0]]; let b = [[1.0, 2.0], [21.0, 3.0], [0.0, 25.0], [24.0, 22.0]]; let h = homography(&a, &b).unwrap(); for k in 0..4 { let (x, y) = project(&h, a[k][0], a[k][1]); assert!((x - b[k][0]).abs() < 1e-3 && (y - b[k][1]).abs() < 1e-3); } }
}
