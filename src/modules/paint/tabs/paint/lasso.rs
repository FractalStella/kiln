use super::buf::{PixBuf, Rect};
use super::ops::Img;
use crate::gfx::fields;
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Shape {
    pub area: Rect,
    /// How much each pixel of `area` is selected, 0 to 255: feathering makes the edge soft.
    pub bits: Arc<Vec<u8>>,
    pub outline: Arc<Vec<(f32, f32)>>,
    /// The border as separate lines, relative to `area`, for shapes with holes or several parts (magic wand);
    /// empty when `outline` draws it.
    pub edges: Arc<Vec<((f32, f32), (f32, f32))>>,
}

impl Shape {
    pub fn holds(&self, x: i32, y: i32) -> bool {
        self.cover(x, y) > 0
    }

    pub fn cover(&self, x: i32, y: i32) -> u8 {
        if self.area.contains(x, y) { self.bits[((y - self.area.y) * self.area.w + (x - self.area.x)) as usize] } else { 0 }
    }

    pub fn moved_to(&self, x: i32, y: i32) -> Shape {
        Shape {
            area: Rect::new(x, y, self.area.w, self.area.h),
            bits: self.bits.clone(),
            outline: self.outline.clone(),
            edges: self.edges.clone(),
        }
    }

    /// The loop through `points`. `smooth` keeps how much of each edge pixel lies inside it; without it a pixel is in
    /// or out by its middle.
    pub fn from_outline(points: &[(f32, f32)], width: i32, height: i32, smooth: bool) -> Option<Shape> {
        Self::outline_in(points, Rect::new(0, 0, width, height), smooth)
    }

    /// The part inside `window` of the loop through `points`, exactly as `from_outline` has it there.
    pub fn outline_in(points: &[(f32, f32)], window: Rect, smooth: bool) -> Option<Shape> {
        /// Rows measured inside each pixel of a smooth edge; along a row the edge is exact.
        const ROWS: i32 = 8;
        if points.len() < 3 {
            return None;
        }
        let low = points.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let high = points.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        let (x0, y0) = ((low.0.floor() as i32).max(window.x), (low.1.floor() as i32).max(window.y));
        let (x1, y1) = ((high.0.ceil() as i32).min(window.x + window.w), (high.1.ceil() as i32).min(window.y + window.h));
        let area = Rect::new(x0, y0, x1 - x0, y1 - y0);
        if area.is_empty() {
            return None;
        }
        let mut bits = Vec::with_capacity((area.w * area.h) as usize);
        // Only the sides that reach these rows: a long loop has thousands, and a tile of it meets a few.
        let sides: Vec<_> = (0..points.len())
            .map(|i| (points[i], points[(i + 1) % points.len()]))
            .filter(|(a, b)| a.1.min(b.1) <= y1 as f32 && a.1.max(b.1) >= y0 as f32)
            .collect();
        let crossings = |at: f32| {
            let mut xs: Vec<f32> = sides
                .iter()
                .filter_map(|(a, b)| ((a.1 > at) != (b.1 > at)).then(|| a.0 + (at - a.1) / (b.1 - a.1) * (b.0 - a.0)))
                .collect();
            xs.sort_by(f32::total_cmp);
            xs
        };
        let mut inside = vec![0f32; area.w as usize];
        for y in y0..y1 {
            if smooth {
                inside.fill(0.0);
                for part in 0..ROWS {
                    for pair in crossings(y as f32 + (part as f32 + 0.5) / ROWS as f32).chunks_exact(2) {
                        let (from, to) = (pair[0].max(x0 as f32), pair[1].min(x1 as f32));
                        for x in from.floor() as i32..to.ceil() as i32 {
                            inside[(x - x0) as usize] += (to.min(x as f32 + 1.0) - from.max(x as f32)).max(0.0);
                        }
                    }
                }
                bits.extend(inside.iter().map(|part| (part / ROWS as f32 * 255.0).round() as u8));
                continue;
            }
            let row = bits.len();
            bits.resize(row + area.w as usize, 0);
            for pair in crossings(y as f32 + 0.5).chunks_exact(2) {
                let from = ((pair[0] - 0.5).ceil() as i32).clamp(x0, x1);
                let to = ((pair[1] - 0.5).ceil() as i32).clamp(x0, x1);
                if to > from {
                    bits[row + (from - x0) as usize..row + (to - x0) as usize].fill(255);
                }
            }
        }
        let outline = points.iter().map(|p| (p.0 - x0 as f32, p.1 - y0 as f32)).collect();
        bits.iter().any(|b| *b > 0).then(|| Shape { area, bits: Arc::new(bits), outline: Arc::new(outline), edges: Arc::default() })
    }

    /// Straight RGBA pixels for `area`, `colour` times how much of each pixel `shape` covers (all of it with no shape).
    pub fn fill_pixels(shape: Option<&Shape>, area: Rect, colour: [u8; 4]) -> Vec<u8> {
        let mut d = Vec::with_capacity((area.w.max(0) * area.h.max(0) * 4) as usize);
        for y in 0..area.h {
            for x in 0..area.w {
                let cover = shape.map_or(255, |s| s.cover(area.x + x, area.y + y)) as u32;
                d.extend_from_slice(&[colour[0], colour[1], colour[2], (colour[3] as u32 * cover / 255) as u8]);
            }
        }
        d
    }

    /// What a Lasso fill paints: the loop, kept inside `held` (the selection that was there) when there is one.
    pub fn kept_inside(&self, held: Option<&Shape>) -> Option<Shape> {
        match held {
            Some(h) => Shape::combine(h, self, SelMode::Intersect),
            None => Some(self.clone()),
        }
    }

    pub fn from_rect(r: Rect) -> Option<Shape> {
        (!r.is_empty()).then(|| Shape::from_mask(r, vec![255; (r.w * r.h) as usize]))
    }

    /// The ellipse inside `r`, hard-edged (Select with Ellipse on).
    pub fn from_ellipse(r: Rect) -> Option<Shape> {
        if r.is_empty() {
            return None;
        }
        let (cx, cy) = (r.w as f32 / 2.0, r.h as f32 / 2.0);
        let bits = (0..r.h)
            .flat_map(|y| (0..r.w).map(move |x| (x, y)))
            .map(|(x, y)| {
                let (dx, dy) = ((x as f32 + 0.5 - cx) / cx, (y as f32 + 0.5 - cy) / cy);
                if dx * dx + dy * dy <= 1.0 { 255 } else { 0 }
            })
            .collect();
        Some(Shape::from_mask(r, bits))
    }

    /// A shape from a coverage mask over `area`; the border is drawn from where the mask is at least half.
    fn from_mask(area: Rect, bits: Vec<u8>) -> Shape {
        let edges = border(&bits, area.w, area.h);
        Shape { area, bits: Arc::new(bits), outline: Arc::default(), edges: Arc::new(edges) }
    }

    /// The mask cut down to the smallest rectangle that holds every selected pixel; `None` when nothing is.
    fn trimmed(area: Rect, bits: Vec<u8>) -> Option<Shape> {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in 0..area.h {
            for x in 0..area.w {
                if bits[(y * area.w + x) as usize] > 0 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        if x1 < x0 {
            return None;
        }
        let cut = Rect::new(area.x + x0, area.y + y0, x1 - x0 + 1, y1 - y0 + 1);
        let mut out = Vec::with_capacity((cut.w * cut.h) as usize);
        for y in y0..=y1 {
            out.extend_from_slice(&bits[(y * area.w + x0) as usize..(y * area.w + x1 + 1) as usize]);
        }
        Some(Shape::from_mask(cut, out))
    }

    /// `a` and `b` joined by `mode`: Add keeps what either holds, Subtract takes `b` out of `a`, Intersect keeps
    /// what both hold (QA-0152).
    pub fn combine(a: &Shape, b: &Shape, mode: SelMode) -> Option<Shape> {
        let (x0, y0) = (a.area.x.min(b.area.x), a.area.y.min(b.area.y));
        let (x1, y1) = ((a.area.x + a.area.w).max(b.area.x + b.area.w), (a.area.y + a.area.h).max(b.area.y + b.area.h));
        // What both hold is only where they meet.
        let area = if mode == SelMode::Intersect { a.area.meet(&b.area) } else { Rect::new(x0, y0, x1 - x0, y1 - y0) };
        let mut bits = Vec::with_capacity((area.w * area.h) as usize);
        for y in area.y..area.y + area.h {
            for x in area.x..area.x + area.w {
                let (p, q) = (a.cover(x, y), b.cover(x, y));
                bits.push(match mode {
                    SelMode::Replace => q,
                    SelMode::Add => p.max(q),
                    SelMode::Subtract => (p as u32 * (255 - q as u32) / 255) as u8,
                    SelMode::Intersect => p.min(q),
                });
            }
        }
        Shape::trimmed(area, bits)
    }

    /// The edge made soft over `radius` pixels, which reach out as far on each side. Beyond the canvas repeats its
    /// edge, so a selection that runs to the canvas edge stays fully selected there.
    pub fn feathered(&self, radius: i32, width: i32, height: i32) -> Option<Shape> {
        let on = self.area.clip(width, height);
        if on.is_empty() {
            return None;
        }
        // The blur is three box blurs of a third of the radius each, rounded up; the margin is their reach.
        let radius = radius.max(1) as u32;
        let m = 3 * radius.div_ceil(3) as i32;
        let area = Rect::new(on.x - m, on.y - m, on.w + 2 * m, on.h + 2 * m);
        let (w, h) = (area.w as usize, area.h as usize);
        let a: Vec<f32> = (0..w * h)
            .map(|i| self.cover((area.x + (i % w) as i32).clamp(0, width - 1), (area.y + (i / w) as i32).clamp(0, height - 1)) as f32)
            .collect();
        let a = fields::blur(&a, w, h, radius);
        Shape::trimmed_on_canvas(area, a.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect(), width, height)
    }

    /// The selection grown (`by` > 0) or shrunk (`by` < 0) by that many pixels, with round corners. Shrinking keeps
    /// the canvas edge selected: only the selection's own border moves in.
    pub fn resized(&self, by: i32, width: i32, height: i32) -> Option<Shape> {
        self.resize(by, width, height, true)
    }

    /// The band `width` pixels wide just inside the selection's edge, the canvas edge included (Border, Stroke
    /// selection).
    pub fn band(&self, width: i32, canvas_w: i32, canvas_h: i32) -> Option<Shape> {
        match self.resize(-width.max(1), canvas_w, canvas_h, false) {
            Some(inner) => Shape::combine(self, &inner, SelMode::Subtract),
            None => Shape::trimmed_on_canvas(self.area, self.bits.to_vec(), canvas_w, canvas_h),
        }
    }

    /// Grow or shrink by the exact (Euclidean) distance to the border. `canvas_selected`: whether beyond the canvas
    /// counts as selected when shrinking.
    fn resize(&self, by: i32, width: i32, height: i32, canvas_selected: bool) -> Option<Shape> {
        let grow = by > 0;
        let reach = by.unsigned_abs() as f64;
        let pad = if grow { by } else { 1 };
        let dom = Rect::new(self.area.x - pad, self.area.y - pad, self.area.w + 2 * pad, self.area.h + 2 * pad);
        // Selected pixels off the canvas only matter within `by` of it, where they still grow onto it.
        let dom = if grow {
            let near = Rect::new(dom.x + by, dom.y + by, dom.w, dom.h).clip(width + 2 * by, height + 2 * by);
            Rect::new(near.x - by, near.y - by, near.w, near.h)
        } else {
            dom
        };
        if dom.is_empty() {
            return None;
        }
        let (w, h) = (dom.w as usize, dom.h as usize);
        let at = |x: usize, y: usize| (dom.x + x as i32, dom.y + y as i32);
        let seed = |x: usize, y: usize| {
            let (x, y) = at(x, y);
            let held = self.cover(x, y) >= 128;
            let inside = x >= 0 && y >= 0 && x < width && y < height;
            match (grow, canvas_selected) {
                (true, _) => held,
                (false, true) => !held && inside,
                (false, false) => !held || !inside,
            }
        };
        let bits = fields::nearest(w, h, seed, |y, near, out: &mut [u8]| {
            for (x, o) in out.iter_mut().enumerate() {
                let (cx, cy) = at(x, y);
                let (d, c) = (near[x].d.sqrt(), self.cover(cx, cy));
                *o = if grow {
                    c.max(((reach + 1.0 - d).clamp(0.0, 1.0) * 255.0).round() as u8)
                } else {
                    c.min(((d - reach).clamp(0.0, 1.0) * 255.0).round() as u8)
                };
            }
        });
        Shape::trimmed_on_canvas(dom, bits, width, height)
    }

    /// The part of the selection on the canvas, its mask cut together with its box; `None` when none of it is.
    pub fn clipped(&self, width: i32, height: i32) -> Option<Shape> {
        if self.area.clip(width, height) == self.area {
            return Some(self.clone());
        }
        Shape::trimmed_on_canvas(self.area, self.bits.to_vec(), width, height)
    }

    /// Like `trimmed`, after cutting the mask over `area` down to the canvas.
    fn trimmed_on_canvas(area: Rect, bits: Vec<u8>, width: i32, height: i32) -> Option<Shape> {
        let on = area.clip(width, height);
        if on.is_empty() {
            return None;
        }
        if on == area {
            return Shape::trimmed(area, bits);
        }
        let mut out = Vec::with_capacity((on.w * on.h) as usize);
        for y in on.y..on.y + on.h {
            let row = ((y - area.y) * area.w + (on.x - area.x)) as usize;
            out.extend_from_slice(&bits[row..row + on.w as usize]);
        }
        Shape::trimmed(on, out)
    }

    /// A selection from a coverage mask over `area` (which may reach off the canvas), as a transformed piece covers it.
    pub fn from_coverage(area: Rect, bits: Vec<u8>, width: i32, height: i32) -> Option<Shape> {
        Shape::trimmed_on_canvas(area, bits, width, height)
    }

    /// The painted part of a layer, as much selected as it is opaque (Select pixels in the layer menu).
    pub fn from_alpha(px: &[u8], width: i32, height: i32) -> Option<Shape> {
        Shape::trimmed(Rect::new(0, 0, width, height), px.chunks_exact(4).map(|p| p[3]).collect())
    }
    /// A selection from one coverage value per canvas pixel (a layer mask, QA-0194).
    pub fn from_values(values: Vec<u8>, width: i32, height: i32) -> Option<Shape> {
        Shape::trimmed(Rect::new(0, 0, width, height), values)
    }
    /// How much each canvas pixel is selected, one value per pixel.
    pub fn values(&self, width: i32, height: i32) -> Vec<u8> {
        let mut out = vec![0u8; (width.max(0) * height.max(0)) as usize];
        let r = self.area.clip(width, height);
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                out[(y * width + x) as usize] = self.cover(x, y);
            }
        }
        out
    }

    /// What this selection leaves out, over the whole picture.
    pub fn inverted(&self, width: i32, height: i32) -> Option<Shape> {
        let area = Rect::new(0, 0, width, height);
        let bits = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| 255 - self.cover(x, y)).collect();
        Shape::trimmed(area, bits)
    }

    /// A shape from rows of filled spans (y, first x, last x), as a flood fill finds them.
    pub fn from_spans(spans: &[(i32, i32, i32)]) -> Option<Shape> {
        let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for &(y, a, z) in spans {
            (x0, x1, y0, y1) = (x0.min(a), x1.max(z), y0.min(y), y1.max(y));
        }
        if spans.is_empty() {
            return None;
        }
        let area = Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1);
        let mut bits = vec![0u8; (area.w * area.h) as usize];
        for &(y, a, z) in spans {
            for x in a..=z {
                bits[((y - y0) * area.w + x - x0) as usize] = 255;
            }
        }
        let edges = border(&bits, area.w, area.h);
        Some(Shape { area, bits: Arc::new(bits), outline: Arc::default(), edges: Arc::new(edges) })
    }
}

pub fn crop(buf: &PixBuf, area: Rect, shape: Option<&Shape>) -> Img {
    let area = area.clip(buf.w, buf.h);
    let mut image = buf.crop(area);
    if let Some(shape) = shape {
        for y in 0..image.h {
            for x in 0..image.w {
                let cover = shape.cover(area.x + x, area.y + y);
                if cover < 255 {
                    let i = ((y * image.w + x) * 4) as usize;
                    if cover == 0 {
                        image.d[i..i + 4].fill(0);
                    } else {
                        image.d[i + 3] = (image.d[i + 3] as u32 * cover as u32 / 255) as u8;
                    }
                }
            }
        }
    }
    image
}

/// What stays of `px` when the part of it a selection covers (`cover`) is taken out.
pub fn left_behind(px: [u8; 4], cover: u8) -> [u8; 4] {
    if cover == 255 { [0; 4] } else { [px[0], px[1], px[2], (px[3] as u32 * (255 - cover as u32) / 255) as u8] }
}

pub fn clear(buf: &mut PixBuf, area: Rect, shape: Option<&Shape>) {
    let area = area.clip(buf.w, buf.h);
    for y in area.y..area.y + area.h {
        for x in area.x..area.x + area.w {
            match shape.map_or(255, |s| s.cover(x, y)) {
                0 => {}
                cover => buf.put(x, y, left_behind(buf.get(x, y), cover)),
            }
        }
    }
}

/// Fills what `area` (and `shape`, when given) covers with `colour`. On a layer with alpha lock on (`keep_alpha`) the
/// paint lands only where there is some already.
pub fn fill(buf: &mut PixBuf, area: Rect, shape: Option<&Shape>, colour: [u8; 4], keep_alpha: bool) {
    if keep_alpha {
        recolour(buf, area, shape, colour);
    } else {
        let d = Shape::fill_pixels(shape, area, colour);
        stamp(buf, &Img { w: area.w, h: area.h, d }, area.x, area.y);
    }
}

/// Paints `colour` over what `area` (and `shape`, when given) covers, every pixel keeping its alpha: a fill under alpha
/// lock, and Delete there, which fills with the second colour as Photoshop does (audit D28).
pub fn recolour(buf: &mut PixBuf, area: Rect, shape: Option<&Shape>, colour: [u8; 4]) {
    let area = area.clip(buf.w, buf.h);
    let paint = |x: i32, y: i32, px: &mut [u8]| {
        let cover = shape.map_or(255, |s| s.cover(x, y)) as u32 * colour[3] as u32 / 255;
        if cover == 0 || px[3] == 0 {
            return;
        }
        for k in 0..3 {
            px[k] = ((px[k] as u32 * (255 - cover) + colour[k] as u32 * cover + 127) / 255) as u8;
        }
    };
    for tile in buf.tiles_in(area) {
        let r = tile.meet(&area);
        let mut img = buf.crop(r);
        for (i, px) in img.d.chunks_exact_mut(4).enumerate() {
            paint(r.x + i as i32 % r.w, r.y + i as i32 / r.w, px);
        }
        // A tile that stays as it was takes no room in the undo step.
        if img.d != buf.crop(r).d {
            buf.write_img(r.x, r.y, &img);
        }
    }
}

/// Lays `image` over the picture with its corner at (x0, y0). Rows are shared out over the cores: a carried piece as big
/// as the canvas is laid again every frame (QA-0270).
pub fn stamp(buf: &mut PixBuf, image: &Img, x0: i32, y0: i32) {
    let on = Rect::new(x0, y0, image.w, image.h).clip(buf.w, buf.h);
    if on.is_empty() {
        return;
    }
    // Where in `image` the part of canvas row `y` inside `r` lies.
    let row = |r: &Rect, y: i32| {
        let from = ((y - y0) * image.w + r.x - x0) as usize * 4;
        from..from + r.w as usize * 4
    };
    // Only tiles that get paint: the others would fill the undo step for nothing.
    let paints = |r: &Rect| (r.y..r.y + r.h).any(|y| image.d[row(r, y)].chunks_exact(4).any(|p| p[3] > 0));
    for r in buf.tiles_in(on).iter().map(|t| t.meet(&on)).filter(paints) {
        buf.touch(r);
    }
    let stride = buf.w as usize * 4;
    let rows = on.y as usize * stride..(on.y + on.h) as usize * stride;
    buf.px[rows].par_chunks_exact_mut(stride).zip(on.y..on.y + on.h).for_each(|(line, y)| {
        let line = &mut line[on.x as usize * 4..(on.x + on.w) as usize * 4];
        for (under, over) in line.chunks_exact_mut(4).zip(image.d[row(&on, y)].chunks_exact(4)) {
            if over[3] == 0 {
                continue;
            }
            if over[3] == 255 || under[3] == 0 {
                under.copy_from_slice(over);
                continue;
            }
            let top = over[3] as f32 / 255.0;
            let below = under[3] as f32 / 255.0 * (1.0 - top);
            let alpha = top + below;
            for k in 0..3 {
                under[k] = ((over[k] as f32 * top + under[k] as f32 * below) / alpha).round() as u8;
            }
            under[3] = (alpha * 255.0).round() as u8;
        }
    });
}

/// Clears the layer where `image` is opaque, by its alpha: transparent text cuts its words out (QA-0045).
pub fn cut(buf: &mut PixBuf, image: &Img, x0: i32, y0: i32) {
    for y in 0..image.h {
        for x in 0..image.w {
            let (to_x, to_y) = (x0 + x, y0 + y);
            let top = image.d[((y * image.w + x) * 4 + 3) as usize] as f32 / 255.0;
            if top <= 0.0 || to_x < 0 || to_y < 0 || to_x >= buf.w || to_y >= buf.h {
                continue;
            }
            let under = buf.get(to_x, to_y);
            buf.put(to_x, to_y, super::soft::erased(under, top));
        }
    }
}

/// Writes a premultiplied texel at byte `i` of `d`, straight again.
pub(super) fn put(d: &mut [u8], i: usize, s: [f32; 4]) {
    if s[3] > 0.0 {
        for k in 0..3 {
            d[i + k] = (s[k] / s[3]).round().clamp(0.0, 255.0) as u8;
        }
        d[i + 3] = s[3].round().clamp(0.0, 255.0) as u8;
    } else {
        d[i..i + 4].fill(0);
    }
}

/// A texel as premultiplied colour and alpha, zero outside the picture.
fn read_px(image: &Img, x: i32, y: i32) -> [f32; 4] {
    if x < 0 || y < 0 || x >= image.w || y >= image.h {
        return [0.0; 4];
    }
    let i = ((y * image.w + x) * 4) as usize;
    let a = image.d[i + 3] as f32;
    [image.d[i] as f32 * a, image.d[i + 1] as f32 * a, image.d[i + 2] as f32 * a, a]
}

/// The picture at texel point (`u`, `v`): bilinear when `smooth`, else the texel it falls in. Premultiplied.
pub(super) fn sample(image: &Img, u: f32, v: f32, smooth: bool) -> [f32; 4] {
    if !smooth {
        return read_px(image, (u + 1e-4).floor() as i32, (v + 1e-4).floor() as i32);
    }
    let (fx, fy) = (u - 0.5, v - 0.5);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - ix, fy - iy);
    let mut sum = [0.0; 4];
    for (ox, oy, weight) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
        let part = read_px(image, ix as i32 + ox, iy as i32 + oy);
        for k in 0..4 {
            sum[k] += part[k] * weight;
        }
    }
    sum
}

/// The matrix taking the unit square to the quad `p` (top left, top right, bottom right, bottom left), row by row;
/// None when the quad is degenerate (QA-0193).
pub(super) fn square_to_quad(p: [(f32, f32); 4]) -> Option<[f64; 9]> {
    let q = p.map(|(x, y)| (x as f64, y as f64));
    let (sx, sy) = (q[0].0 - q[1].0 + q[2].0 - q[3].0, q[0].1 - q[1].1 + q[2].1 - q[3].1);
    let (g, h) = if sx.abs() < 1e-9 && sy.abs() < 1e-9 {
        (0.0, 0.0)
    } else {
        let (dx1, dx2, dy1, dy2) = (q[1].0 - q[2].0, q[3].0 - q[2].0, q[1].1 - q[2].1, q[3].1 - q[2].1);
        let den = dx1 * dy2 - dx2 * dy1;
        if den.abs() < 1e-9 {
            return None;
        }
        ((sx * dy2 - dx2 * sy) / den, (dx1 * sy - sx * dy1) / den)
    };
    Some([
        q[1].0 - q[0].0 + g * q[1].0,
        q[3].0 - q[0].0 + h * q[3].0,
        q[0].0,
        q[1].1 - q[0].1 + g * q[1].1,
        q[3].1 - q[0].1 + h * q[3].1,
        q[0].1,
        g,
        h,
        1.0,
    ])
}

fn invert3(m: [f64; 9]) -> Option<[f64; 9]> {
    let c = [
        m[4] * m[8] - m[5] * m[7],
        m[2] * m[7] - m[1] * m[8],
        m[1] * m[5] - m[2] * m[4],
        m[5] * m[6] - m[3] * m[8],
        m[0] * m[8] - m[2] * m[6],
        m[2] * m[3] - m[0] * m[5],
        m[3] * m[7] - m[4] * m[6],
        m[1] * m[6] - m[0] * m[7],
        m[0] * m[4] - m[1] * m[3],
    ];
    let det = m[0] * c[0] + m[1] * c[3] + m[2] * c[6];
    if det.abs() < 1e-12 {
        return None;
    }
    Some(c.map(|v| v / det))
}

/// Where canvas point (`x`, `y`) falls on the picture, in its own texels, when the picture is stretched over the quad
/// `p`; None outside the quad's plane or for a degenerate quad. Used by `warp` and by the tests.
pub fn quad_source(p: [(f32, f32); 4], size: (i32, i32), x: f32, y: f32) -> Option<(f32, f32)> {
    let inv = invert3(square_to_quad(p)?)?;
    let w = inv[6] * x as f64 + inv[7] * y as f64 + inv[8];
    if w.abs() < 1e-12 {
        return None;
    }
    let u = (inv[0] * x as f64 + inv[1] * y as f64 + inv[2]) / w;
    let v = (inv[3] * x as f64 + inv[4] * y as f64 + inv[5]) / w;
    Some((u as f32 * size.0 as f32, v as f32 * size.1 as f32))
}

/// The picture stretched over the quad `p` (canvas texels: top left, top right, bottom right, bottom left), as skew,
/// distort and perspective do (QA-0193). Only the part inside a `canvas`-sized area is made; returns it and its top
/// left corner. Pixels the quad does not cover stay clear.
pub fn warp(image: &Img, p: [(f32, f32); 4], smooth: bool, canvas: (i32, i32)) -> (Img, i32, i32) {
    let none = || (Img::new(1, 1), 0, 0);
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for (x, y) in p {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let (x0, y0) = ((lo.0.floor().max(0.0)) as i32, (lo.1.floor().max(0.0)) as i32);
    let (x1, y1) = ((hi.0.ceil().min(canvas.0 as f32)) as i32, (hi.1.ceil().min(canvas.1 as f32)) as i32);
    if x1 <= x0 || y1 <= y0 || image.w < 1 || image.h < 1 {
        return none();
    }
    let Some(inv) = square_to_quad(p).and_then(invert3) else { return none() };
    let (kx, ky) = quad_scale(p, (image.w, image.h));
    let reduced = if smooth { prefiltered(image, kx, ky) } else { None };
    let (image, size) = prefiltered_or(image, &reduced);
    let (w, h) = (x1 - x0, y1 - y0);
    let (cx, cy) = (p.iter().map(|q| q.0 as f64).sum::<f64>() / 4.0, p.iter().map(|q| q.1 as f64).sum::<f64>() / 4.0);
    let side = (inv[6] * cx + inv[7] * cy + inv[8]).signum();
    let mut d = vec![0u8; (w * h * 4) as usize];
    d.par_chunks_mut((w * 4) as usize).zip(0..h).for_each(|(row, y)| {
        for x in 0..w {
            let (fx, fy) = ((x0 + x) as f64 + 0.5, (y0 + y) as f64 + 0.5);
            let den = inv[6] * fx + inv[7] * fy + inv[8];
            if den * side <= 1e-12 {
                continue;
            }
            let u = ((inv[0] * fx + inv[1] * fy + inv[2]) / den) as f32 * size.0;
            let v = ((inv[3] * fx + inv[4] * fy + inv[5]) / den) as f32 * size.1;
            put(row, (x * 4) as usize, sample(image, u, v, smooth));
        }
    });
    (Img { w, h, d }, x0, y0)
}

/// The picture turned by `degrees` and scaled, centred on canvas point `centre`. Only the part inside a
/// `canvas`-sized area is made; returns it and its top left corner (a 1 by 1 clear picture when none of it shows).
pub fn transform(
    image: &Img,
    degrees: f32,
    scale_x: f32,
    scale_y: f32,
    smooth: bool,
    centre: (f32, f32),
    canvas: (i32, i32),
) -> (Img, i32, i32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sx, sy) = (if scale_x.abs() < 0.01 { 0.01 } else { scale_x }, if scale_y.abs() < 0.01 { 0.01 } else { scale_y });
    let (half_w, half_h) = (image.w as f32 / 2.0, image.h as f32 / 2.0);
    let reach_x = (half_w * sx).abs() * cos.abs() + (half_h * sy).abs() * sin.abs();
    let reach_y = (half_w * sx).abs() * sin.abs() + (half_h * sy).abs() * cos.abs();
    let full_w = ((reach_x * 2.0 - 0.01).ceil() as i64).max(1);
    let full_h = ((reach_y * 2.0 - 0.01).ceil() as i64).max(1);
    let px = (centre.0 - full_w as f32 / 2.0).round() as i64;
    let py = (centre.1 - full_h as f32 / 2.0).round() as i64;
    let (x0, y0) = (px.max(0), py.max(0));
    let (x1, y1) = ((px + full_w).min(canvas.0 as i64), (py + full_h).min(canvas.1 as i64));
    if x1 <= x0 || y1 <= y0 || image.w < 1 || image.h < 1 {
        return (Img::new(1, 1), 0, 0);
    }
    let reduced = if smooth { prefiltered(image, sx.abs(), sy.abs()) } else { None };
    let (src, fx, fy) = match &reduced {
        Some((r, fx, fy)) => (r, *fx as f32, *fy as f32),
        None => (image, 1.0, 1.0),
    };
    let (w, h) = ((x1 - x0) as i32, (y1 - y0) as i32);
    let mut d = vec![0u8; (w * h * 4) as usize];
    d.par_chunks_mut((w * 4) as usize).zip(0..h).for_each(|(row, y)| {
        for x in 0..w {
            let dx = (x0 - px + x as i64) as f32 + 0.5 - full_w as f32 / 2.0;
            let dy = (y0 - py + y as i64) as f32 + 0.5 - full_h as f32 / 2.0;
            let u = ((dx * cos + dy * sin) / sx + half_w) / fx;
            let v = ((-dx * sin + dy * cos) / sy + half_h) / fy;
            put(row, (x * 4) as usize, sample(src, u, v, smooth));
        }
    });
    (Img { w, h, d }, x0 as i32, y0 as i32)
}

/// The picture averaged down by whole steps when it is drawn at half size or less (`kx`, `ky` its scale each way),
/// so shrinking blends the pixels it drops instead of skipping them; returns it and the steps, None when no step
/// is needed.
pub(super) fn prefiltered(image: &Img, kx: f32, ky: f32) -> Option<(Img, i32, i32)> {
    let step = |k: f32, n: i32| ((1.0 / k.max(1e-3)).floor() as i32).clamp(1, n.max(1));
    let (fx, fy) = (step(kx, image.w), step(ky, image.h));
    if fx == 1 && fy == 1 {
        return None;
    }
    let (w, h) = ((image.w + fx - 1) / fx, (image.h + fy - 1) / fy);
    let mut d = vec![0u8; (w * h * 4) as usize];
    d.par_chunks_mut((w * 4) as usize).zip(0..h).for_each(|(row, y)| {
        for x in 0..w {
            let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
            for sy in y * fy..((y + 1) * fy).min(image.h) {
                for sx in x * fx..((x + 1) * fx).min(image.w) {
                    let p = read_px(image, sx, sy);
                    for k in 0..4 {
                        sum[k] += p[k];
                    }
                    n += 1.0;
                }
            }
            if sum[3] > 0.0 {
                let i = (x * 4) as usize;
                for k in 0..3 {
                    row[i + k] = (sum[k] / sum[3]).round().clamp(0.0, 255.0) as u8;
                }
                row[i + 3] = (sum[3] / n).round().clamp(0.0, 255.0) as u8;
            }
        }
    });
    Some((Img { w, h, d }, fx, fy))
}

/// The picture to read, `image` or its `prefiltered` version, and the whole of `image` in that one's texels: not a round
/// number when the last step was cut short at the edge, so the reduced picture's own size would stretch it.
pub(super) fn prefiltered_or<'a>(image: &'a Img, reduced: &'a Option<(Img, i32, i32)>) -> (&'a Img, (f32, f32)) {
    let (w, h) = (image.w as f32, image.h as f32);
    match reduced {
        Some((r, fx, fy)) => (r, (w / *fx as f32, h / *fy as f32)),
        None => (image, (w, h)),
    }
}

/// How much a picture `size` texels big is scaled each way when stretched over the quad `p` (the mean of its
/// opposite sides).
fn quad_scale(p: [(f32, f32); 4], size: (i32, i32)) -> (f32, f32) {
    let len = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let across = (len(p[0], p[1]) + len(p[3], p[2])) / 2.0;
    let down = (len(p[0], p[3]) + len(p[1], p[2])) / 2.0;
    (across / size.0.max(1) as f32, down / size.1.max(1) as f32)
}

pub fn text(words: &str, size: f32, colour: [u8; 4], smooth: bool) -> Option<Img> {
    use crate::gfx::lettering::{Block, Look};
    let mut t = Block::new([0.0; 2], Look { size: size.max(1.0), ink: colour, ..Look::default() });
    t.rewrite(words);
    super::layers::text_image(&t, smooth)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/lasso/tests.rs"]
mod tests;

/// The lines between filled and empty cells, joined into runs along each row and column.
fn border(bits: &[u8], w: i32, h: i32) -> Vec<((f32, f32), (f32, f32))> {
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && bits[(y * w + x) as usize] >= 128;
    let mut out = vec![];
    // Horizontal lines at y (between rows y - 1 and y), then vertical lines at x.
    for y in 0..=h {
        let mut run: Option<i32> = None;
        for x in 0..=w {
            let edge = x < w && on(x, y) != on(x, y - 1);
            match (edge, run) {
                (true, None) => run = Some(x),
                (false, Some(a)) => {
                    out.push(((a as f32, y as f32), (x as f32, y as f32)));
                    run = None;
                }
                _ => {}
            }
        }
    }
    for x in 0..=w {
        let mut run: Option<i32> = None;
        for y in 0..=h {
            let edge = y < h && on(x, y) != on(x - 1, y);
            match (edge, run) {
                (true, None) => run = Some(y),
                (false, Some(a)) => {
                    out.push(((x as f32, a as f32), (x as f32, y as f32)));
                    run = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// How a new selection joins the one there is: Shift adds, Alt takes away, both keep the overlap.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SelMode {
    #[default]
    Replace,
    Add,
    Subtract,
    Intersect,
}
