use super::buf::{PixBuf, Rect};
use super::ops::Img;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Shape {
    pub area: Rect,
    pub bits: Arc<Vec<bool>>,
    pub outline: Arc<Vec<(f32, f32)>>,
    /// The border as separate lines, relative to `area`, for shapes with holes or several parts (magic wand);
    /// empty when `outline` draws it.
    pub edges: Arc<Vec<((f32, f32), (f32, f32))>>,
}

impl Shape {
    pub fn holds(&self, x: i32, y: i32) -> bool {
        self.area.contains(x, y) && self.bits[((y - self.area.y) * self.area.w + (x - self.area.x)) as usize]
    }

    pub fn moved_to(&self, x: i32, y: i32) -> Shape {
        Shape {
            area: Rect::new(x, y, self.area.w, self.area.h),
            bits: self.bits.clone(),
            outline: self.outline.clone(),
            edges: self.edges.clone(),
        }
    }

    pub fn from_outline(points: &[(f32, f32)], width: i32, height: i32) -> Option<Shape> {
        if points.len() < 3 {
            return None;
        }
        let low = points.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let high = points.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        let (x0, y0) = ((low.0.floor() as i32).max(0), (low.1.floor() as i32).max(0));
        let (x1, y1) = ((high.0.ceil() as i32).min(width), (high.1.ceil() as i32).min(height));
        let area = Rect::new(x0, y0, x1 - x0, y1 - y0);
        if area.is_empty() {
            return None;
        }
        let mut bits = Vec::with_capacity((area.w * area.h) as usize);
        for y in y0..y1 {
            let at = y as f32 + 0.5;
            let mut crossings: Vec<f32> = (0..points.len())
                .filter_map(|i| {
                    let (a, b) = (points[i], points[(i + 1) % points.len()]);
                    ((a.1 > at) != (b.1 > at)).then(|| a.0 + (at - a.1) / (b.1 - a.1) * (b.0 - a.0))
                })
                .collect();
            crossings.sort_by(f32::total_cmp);
            for x in x0..x1 {
                let middle = x as f32 + 0.5;
                bits.push(crossings.iter().take_while(|c| **c <= middle).count() % 2 == 1);
            }
        }
        let outline = points.iter().map(|p| (p.0 - x0 as f32, p.1 - y0 as f32)).collect();
        bits.iter().any(|b| *b).then(|| Shape { area, bits: Arc::new(bits), outline: Arc::new(outline), edges: Arc::default() })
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
        let mut bits = vec![false; (area.w * area.h) as usize];
        for &(y, a, z) in spans {
            for x in a..=z {
                bits[((y - y0) * area.w + x - x0) as usize] = true;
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
                if !shape.holds(area.x + x, area.y + y) {
                    let i = ((y * image.w + x) * 4) as usize;
                    image.d[i..i + 4].fill(0);
                }
            }
        }
    }
    image
}

pub fn clear(buf: &mut PixBuf, area: Rect, shape: Option<&Shape>) {
    let area = area.clip(buf.w, buf.h);
    for y in area.y..area.y + area.h {
        for x in area.x..area.x + area.w {
            if shape.is_none_or(|s| s.holds(x, y)) {
                buf.put(x, y, [0; 4]);
            }
        }
    }
}

pub fn stamp(buf: &mut PixBuf, image: &Img, x0: i32, y0: i32) {
    for y in 0..image.h {
        for x in 0..image.w {
            let (to_x, to_y) = (x0 + x, y0 + y);
            let i = ((y * image.w + x) * 4) as usize;
            let top = image.d[i + 3] as f32 / 255.0;
            if top <= 0.0 || to_x < 0 || to_y < 0 || to_x >= buf.w || to_y >= buf.h {
                continue;
            }
            let under = buf.get(to_x, to_y);
            let below = under[3] as f32 / 255.0 * (1.0 - top);
            let alpha = top + below;
            let mix = |k: usize| ((image.d[i + k] as f32 * top + under[k] as f32 * below) / alpha).round() as u8;
            buf.put(to_x, to_y, [mix(0), mix(1), mix(2), (alpha * 255.0).round() as u8]);
        }
    }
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

pub fn transform(image: &Img, degrees: f32, scale_x: f32, scale_y: f32, smooth: bool) -> Img {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sx, sy) = (if scale_x.abs() < 0.01 { 0.01 } else { scale_x }, if scale_y.abs() < 0.01 { 0.01 } else { scale_y });
    let (half_w, half_h) = (image.w as f32 / 2.0, image.h as f32 / 2.0);
    let reach_x = (half_w * sx).abs() * cos.abs() + (half_h * sy).abs() * sin.abs();
    let reach_y = (half_w * sx).abs() * sin.abs() + (half_h * sy).abs() * cos.abs();
    let w = ((reach_x * 2.0 - 0.01).ceil() as i32).clamp(1, 8192);
    let h = ((reach_y * 2.0 - 0.01).ceil() as i32).clamp(1, 8192);
    let read = |x: i32, y: i32| -> [f32; 4] {
        if x < 0 || y < 0 || x >= image.w || y >= image.h {
            return [0.0; 4];
        }
        let i = ((y * image.w + x) * 4) as usize;
        let a = image.d[i + 3] as f32;
        [image.d[i] as f32 * a, image.d[i + 1] as f32 * a, image.d[i + 2] as f32 * a, a]
    };
    let mut d = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 + 0.5 - w as f32 / 2.0, y as f32 + 0.5 - h as f32 / 2.0);
            let u = (dx * cos + dy * sin) / sx + half_w;
            let v = (-dx * sin + dy * cos) / sy + half_h;
            let sample = if smooth {
                let (fx, fy) = (u - 0.5, v - 0.5);
                let (ix, iy) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - ix, fy - iy);
                let mut sum = [0.0; 4];
                for (ox, oy, weight) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)]
                {
                    let part = read(ix as i32 + ox, iy as i32 + oy);
                    for k in 0..4 {
                        sum[k] += part[k] * weight;
                    }
                }
                sum
            } else {
                read((u + 1e-4).floor() as i32, (v + 1e-4).floor() as i32)
            };
            if sample[3] > 0.0 {
                let i = ((y * w + x) * 4) as usize;
                for k in 0..3 {
                    d[i + k] = (sample[k] / sample[3]).round().clamp(0.0, 255.0) as u8;
                }
                d[i + 3] = sample[3].round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Img { w, h, d }
}

pub fn text(words: &str, size: f32, colour: [u8; 4], smooth: bool) -> Option<Img> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
    let font = FontRef::try_from_slice(include_bytes!("../../../../../assets/fonts/Inter-Medium.ttf")).ok()?;
    let scaled = font.as_scaled(PxScale::from(size.clamp(4.0, 1024.0)));
    let mut glyphs = vec![];
    let mut widest = 0.0f32;
    let line_height = scaled.height() + scaled.line_gap();
    for (row, line) in words.lines().enumerate() {
        let mut x = 0.0;
        for letter in line.chars() {
            let id = font.glyph_id(letter);
            glyphs.push(id.with_scale_and_position(scaled.scale(), point(x, scaled.ascent() + row as f32 * line_height)));
            x += scaled.h_advance(id);
        }
        widest = widest.max(x);
    }
    let w = (widest.ceil() as i32 + 2).min(8192);
    let h = ((words.lines().count().max(1) as f32 * line_height).ceil() as i32 + 2).min(8192);
    let mut d = vec![0u8; (w * h * 4) as usize];
    let mut inked = false;
    for glyph in glyphs {
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let at = outline.px_bounds();
        outline.draw(|gx, gy, cover| {
            let (x, y) = (at.min.x as i32 + gx as i32, at.min.y as i32 + gy as i32);
            let cover = if smooth {
                cover
            } else if cover >= 0.5 {
                1.0
            } else {
                0.0
            };
            if x >= 0 && y >= 0 && x < w && y < h && cover > 0.0 {
                let i = ((y * w + x) * 4) as usize;
                let alpha = (cover.min(1.0) * colour[3] as f32).round() as u8;
                if alpha > d[i + 3] {
                    d[i..i + 3].copy_from_slice(&colour[..3]);
                    d[i + 3] = alpha;
                    inked = true;
                }
            }
        });
    }
    inked.then_some(Img { w, h, d })
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/lasso/tests.rs"]
mod tests;

/// The lines between filled and empty cells, joined into runs along each row and column.
fn border(bits: &[bool], w: i32, h: i32) -> Vec<((f32, f32), (f32, f32))> {
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && bits[(y * w + x) as usize];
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
