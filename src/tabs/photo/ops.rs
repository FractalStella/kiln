use image::{imageops, Rgba, RgbaImage};
use std::sync::Arc;

pub const LARGEST: u32 = 12_000;

#[derive(Clone, Debug)]
pub struct Layer { pub name: String, pub image: Arc<RgbaImage>, pub x: i32, pub y: i32, pub opacity: f32, pub shown: bool }
impl Layer { pub fn new(name: impl Into<String>, image: RgbaImage, x: i32, y: i32) -> Layer { Layer { name: name.into(), image: Arc::new(image), x, y, opacity: 1.0, shown: true } } }

#[derive(Clone, Debug, Default)]
pub struct Photo { pub w: u32, pub h: u32, pub layers: Vec<Layer> }

pub fn same(a: &Photo, b: &Photo) -> bool {
    a.w == b.w && a.h == b.h && a.layers.len() == b.layers.len() && a.layers.iter().zip(&b.layers).all(|(x, y)| Arc::ptr_eq(&x.image, &y.image) && x.x == y.x && x.y == y.y && x.opacity == y.opacity && x.shown == y.shown && x.name == y.name)
}

pub fn over(base: &mut RgbaImage, top: &RgbaImage, x: i32, y: i32, opacity: f32) {
    let (bw, bh) = (base.width() as i32, base.height() as i32);
    let (x0, y0) = (x.max(0), y.max(0)); let (x1, y1) = ((x.saturating_add(top.width() as i32)).min(bw), (y.saturating_add(top.height() as i32)).min(bh));
    for py in y0..y1 { for px in x0..x1 {
        let s = top.get_pixel((px - x) as u32, (py - y) as u32).0; let a = s[3] as f32 / 255.0 * opacity.clamp(0.0, 1.0); if a <= 0.0 { continue; }
        let d = base.get_pixel_mut(px as u32, py as u32); let da = d.0[3] as f32 / 255.0; let out = a + da * (1.0 - a);
        for k in 0..3 { d.0[k] = ((s[k] as f32 * a + d.0[k] as f32 * da * (1.0 - a)) / out.max(1e-6)).round().clamp(0.0, 255.0) as u8; }
        d.0[3] = (out * 255.0).round() as u8;
    } }
}

impl Photo {
    pub fn is_empty(&self) -> bool { self.w == 0 || self.h == 0 }
    pub fn from_image(name: impl Into<String>, image: RgbaImage) -> Photo { Photo { w: image.width(), h: image.height(), layers: vec![Layer::new(name, image, 0, 0)] } }
    pub fn flat(&self) -> RgbaImage {
        let mut out = RgbaImage::new(self.w.max(1), self.h.max(1));
        for l in self.layers.iter().filter(|l| l.shown) { over(&mut out, &l.image, l.x, l.y, l.opacity); }
        out
    }
    pub fn add(&mut self, layer: Layer) -> usize {
        if self.is_empty() { self.w = layer.image.width(); self.h = layer.image.height(); }
        self.layers.push(layer); self.layers.len() - 1
    }
    pub fn crop(&mut self, x: i32, y: i32, w: u32, h: u32) -> bool {
        let (x0, y0) = (x.max(0), y.max(0)); let (x1, y1) = ((x + w as i32).min(self.w as i32), (y + h as i32).min(self.h as i32));
        if x1 - x0 < 1 || y1 - y0 < 1 { return false; }
        self.w = (x1 - x0) as u32; self.h = (y1 - y0) as u32;
        for l in &mut self.layers { l.x -= x0; l.y -= y0; }
        true
    }
    pub fn resize(&mut self, w: u32, h: u32, smooth: bool) -> bool {
        if self.is_empty() || w == 0 || h == 0 || w > LARGEST || h > LARGEST { return false; }
        let (kx, ky) = (w as f32 / self.w as f32, h as f32 / self.h as f32);
        for l in &mut self.layers {
            let (nw, nh) = (((l.image.width() as f32 * kx).round() as u32).clamp(1, LARGEST), ((l.image.height() as f32 * ky).round() as u32).clamp(1, LARGEST));
            l.image = Arc::new(imageops::resize(&*l.image, nw, nh, if smooth { imageops::FilterType::Lanczos3 } else { imageops::FilterType::Nearest }));
            l.x = (l.x as f32 * kx).round() as i32; l.y = (l.y as f32 * ky).round() as i32;
        }
        self.w = w; self.h = h; true
    }
    pub fn scale_layer(&mut self, at: usize, w: u32, h: u32) {
        if let Some(l) = self.layers.get_mut(at) && w > 0 && h > 0 && w <= LARGEST && h <= LARGEST && (w, h) != l.image.dimensions() { l.image = Arc::new(imageops::resize(&*l.image, w, h, imageops::FilterType::Lanczos3)); }
    }
    pub fn turn(&mut self, clockwise: bool) {
        let (w, h) = (self.w as i32, self.h as i32);
        for l in &mut self.layers {
            let (lw, lh) = (l.image.width() as i32, l.image.height() as i32);
            let (nx, ny) = if clockwise { (h - l.y - lh, l.x) } else { (l.y, w - l.x - lw) };
            l.image = Arc::new(if clockwise { imageops::rotate90(&*l.image) } else { imageops::rotate270(&*l.image) }); l.x = nx; l.y = ny;
        }
        std::mem::swap(&mut self.w, &mut self.h);
    }
    pub fn flip(&mut self, across: bool) {
        for l in &mut self.layers {
            if across { l.x = self.w as i32 - l.x - l.image.width() as i32; l.image = Arc::new(imageops::flip_horizontal(&*l.image)); }
            else { l.y = self.h as i32 - l.y - l.image.height() as i32; l.image = Arc::new(imageops::flip_vertical(&*l.image)); }
        }
    }
    pub fn flatten(&mut self) { if !self.is_empty() { *self = Photo::from_image("Picture", self.flat()); } }
    pub fn trim(&mut self) -> bool {
        let flat = self.flat(); let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, p) in flat.enumerate_pixels() { if p.0[3] > 0 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1); } }
        if x1 <= x0 || (x0, y0, x1, y1) == (0, 0, self.w, self.h) { return false; }
        self.crop(x0 as i32, y0 as i32, x1 - x0, y1 - y0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Adjust { pub brightness: f32, pub contrast: f32, pub saturation: f32, pub warmth: f32 }
impl Adjust {
    pub fn is_neutral(&self) -> bool { *self == Adjust::default() }
    pub fn pixel(&self, p: [u8; 4]) -> [u8; 4] {
        let mut c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        let k = 1.0 + self.contrast.clamp(-1.0, 1.0);
        for v in &mut c { *v = (*v - 0.5) * k + 0.5 + self.brightness * 0.5; }
        let grey = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; let s = 1.0 + self.saturation.clamp(-1.0, 1.0);
        for v in &mut c { *v = grey + (*v - grey) * s; }
        c[0] += self.warmth * 0.12; c[2] -= self.warmth * 0.12;
        [(c[0] * 255.0).round().clamp(0.0, 255.0) as u8, (c[1] * 255.0).round().clamp(0.0, 255.0) as u8, (c[2] * 255.0).round().clamp(0.0, 255.0) as u8, p[3]]
    }
    pub fn apply(&self, image: &RgbaImage) -> RgbaImage { let mut out = image.clone(); for p in out.pixels_mut() { p.0 = self.pixel(p.0); } out }
}

#[derive(Clone, Copy, Debug, PartialEq)] pub enum Filter { Grey, Invert, Blur, Sharpen }
pub fn filtered(image: &RgbaImage, how: Filter) -> RgbaImage {
    match how {
        Filter::Grey => { let mut o = image.clone(); for p in o.pixels_mut() { let g = (0.2126 * p.0[0] as f32 + 0.7152 * p.0[1] as f32 + 0.0722 * p.0[2] as f32).round() as u8; p.0 = [g, g, g, p.0[3]]; } o }
        Filter::Invert => { let mut o = image.clone(); for p in o.pixels_mut() { p.0 = [255 - p.0[0], 255 - p.0[1], 255 - p.0[2], p.0[3]]; } o }
        Filter::Blur => imageops::blur(image, 2.0),
        Filter::Sharpen => imageops::unsharpen(image, 1.2, 1),
    }
}

pub fn pixelate(image: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, block: u32) {
    let (x0, y0) = (x.max(0) as u32, y.max(0) as u32); let (x1, y1) = (((x + w as i32).max(0) as u32).min(image.width()), ((y + h as i32).max(0) as u32).min(image.height()));
    let block = block.max(2);
    let mut by = y0;
    while by < y1 { let mut bx = x0; while bx < x1 {
        let (ex, ey) = ((bx + block).min(x1), (by + block).min(y1)); let mut sum = [0u32; 4]; let mut n = 0;
        for yy in by..ey { for xx in bx..ex { let p = image.get_pixel(xx, yy).0; for k in 0..4 { sum[k] += p[k] as u32; } n += 1; } }
        let mean = Rgba(std::array::from_fn(|k| (sum[k] / n.max(1)) as u8));
        for yy in by..ey { for xx in bx..ex { image.put_pixel(xx, yy, mean); } }
        bx += block; } by += block; }
}

fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 { crate::geom::segment_distance(p.into(), a.into(), b.into()) }
pub fn stroke(image: &mut RgbaImage, lines: &[((f32, f32), (f32, f32))], width: f32, colour: [u8; 4]) {
    if lines.is_empty() { return; }
    let r = (width * 0.5).max(0.5);
    let xs = lines.iter().flat_map(|l| [l.0.0, l.1.0]); let ys = lines.iter().flat_map(|l| [l.0.1, l.1.1]);
    let (lx, hx) = xs.fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v))); let (ly, hy) = ys.fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
    let (x0, y0) = ((lx - r - 1.0).max(0.0) as u32, (ly - r - 1.0).max(0.0) as u32); let (x1, y1) = (((hx + r + 2.0).max(0.0) as u32).min(image.width()), ((hy + r + 2.0).max(0.0) as u32).min(image.height()));
    for y in y0..y1 { for x in x0..x1 {
        let p = (x as f32 + 0.5, y as f32 + 0.5);
        let d = lines.iter().map(|l| distance(p, l.0, l.1)).fold(f32::MAX, f32::min);
        let cover = (r - d + 0.5).clamp(0.0, 1.0); if cover <= 0.0 { continue; }
        let a = colour[3] as f32 / 255.0 * cover; let dst = image.get_pixel_mut(x, y); let da = dst.0[3] as f32 / 255.0; let out = a + da * (1.0 - a);
        for k in 0..3 { dst.0[k] = ((colour[k] as f32 * a + dst.0[k] as f32 * da * (1.0 - a)) / out.max(1e-6)).round() as u8; }
        dst.0[3] = (out * 255.0).round() as u8;
    } }
}
pub fn arrow_lines(from: (f32, f32), to: (f32, f32), width: f32) -> Vec<((f32, f32), (f32, f32))> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1); let len = (dx * dx + dy * dy).sqrt(); if len < 1.0 { return vec![]; }
    let (ux, uy) = (dx / len, dy / len); let head = (width * 3.5).max(10.0).min(len * 0.6);
    let wing = |side: f32| (to.0 - ux * head - uy * side * head * 0.6, to.1 - uy * head + ux * side * head * 0.6);
    vec![(from, to), (to, wing(1.0)), (to, wing(-1.0))]
}
pub fn box_lines(a: (f32, f32), b: (f32, f32)) -> Vec<((f32, f32), (f32, f32))> { let c = [(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)]; (0..4).map(|i| (c[i], c[(i + 1) % 4])).collect() }

pub fn text(words: &str, size: f32, colour: [u8; 4]) -> Option<RgbaImage> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    let font = FontRef::try_from_slice(include_bytes!("../../../assets/fonts/Inter-Medium.ttf")).ok()?;
    let scaled = font.as_scaled(PxScale::from(size.clamp(6.0, 600.0)));
    let width_of = |line: &str| { let mut x = 0.0; let mut last = None; for c in line.chars() { let g = scaled.glyph_id(c); if let Some(p) = last { x += scaled.kern(p, g); } x += scaled.h_advance(g); last = Some(g); } x };
    let lines: Vec<&str> = words.lines().collect(); if lines.iter().all(|l| l.trim().is_empty()) { return None; }
    let line_height = scaled.height() + scaled.line_gap();
    let (w, h) = ((lines.iter().map(|l| width_of(l)).fold(0.0f32, f32::max) + 4.0).ceil().min(LARGEST as f32) as u32, (line_height * lines.len() as f32 + 4.0).ceil().min(LARGEST as f32) as u32);
    let mut out = RgbaImage::new(w.max(1), h.max(1));
    for (n, line) in lines.iter().enumerate() {
        let mut x = 2.0; let baseline = 2.0 + scaled.ascent() + line_height * n as f32; let mut last = None;
        for c in line.chars() {
            let id = scaled.glyph_id(c); if let Some(p) = last { x += scaled.kern(p, id); }
            let glyph = id.with_scale_and_position(scaled.scale(), ab_glyph::point(x, baseline));
            if let Some(shape) = font.outline_glyph(glyph) { let b = shape.px_bounds(); shape.draw(|gx, gy, cover| { let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32); if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h { let a = (cover.clamp(0.0, 1.0) * colour[3] as f32).round() as u8; if a > out.get_pixel(px as u32, py as u32).0[3] { out.put_pixel(px as u32, py as u32, Rgba([colour[0], colour[1], colour[2], a])); } } }); }
            x += scaled.h_advance(id); last = Some(id);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage { RgbaImage::from_pixel(w, h, Rgba(c)) }
    #[test] fn layers_stack_crop_and_turn_without_moving_apart() {
        let mut p = Photo::from_image("base", solid(10, 6, [0, 0, 255, 255])); p.add(Layer::new("dot", solid(2, 2, [255, 0, 0, 255]), 7, 1));
        assert_eq!(p.flat().get_pixel(8, 2).0, [255, 0, 0, 255]);
        p.turn(true); assert_eq!((p.w, p.h), (6, 10)); assert_eq!(p.flat().get_pixel(3, 8).0, [255, 0, 0, 255], "x 8, y 2 turns to x 3, y 8");
        p.turn(false); assert_eq!(p.flat().get_pixel(8, 2).0, [255, 0, 0, 255]);
        p.flip(true); assert_eq!(p.flat().get_pixel(1, 2).0, [255, 0, 0, 255]); p.flip(true);
        assert!(p.crop(6, 0, 100, 4)); assert_eq!((p.w, p.h), (4, 4)); assert_eq!(p.flat().get_pixel(2, 2).0, [255, 0, 0, 255]); assert!(!p.crop(50, 50, 3, 3));
        assert!(p.resize(8, 8, false)); assert_eq!(p.flat().get_pixel(4, 4).0, [255, 0, 0, 255]); assert!(!p.resize(0, 5, true));
    }
    #[test] fn trim_cuts_the_see_through_edge() {
        let mut p = Photo { w: 20, h: 20, layers: vec![Layer::new("a", solid(3, 4, [1, 2, 3, 255]), 5, 6)] }; assert!(p.trim()); assert_eq!((p.w, p.h, p.layers[0].x, p.layers[0].y), (3, 4, 0, 0)); assert!(!p.trim());
    }
    #[test] fn adjusting_filters_and_hiding_work_on_pixels() {
        let base = solid(8, 8, [100, 150, 200, 255]);
        assert_eq!(Adjust::default().apply(&base), base); assert!(Adjust { brightness: 0.5, ..Default::default() }.pixel([100, 100, 100, 255])[0] > 150);
        let grey = Adjust { saturation: -1.0, ..Default::default() }.pixel([200, 40, 40, 255]); assert!(grey[0] == grey[1] && grey[1] == grey[2]);
        assert_eq!(filtered(&base, Filter::Invert).get_pixel(0, 0).0, [155, 105, 55, 255]);
        let mut checker = RgbaImage::from_fn(8, 8, |x, y| Rgba(if (x + y) % 2 == 0 { [255, 255, 255, 255] } else { [0, 0, 0, 255] })); pixelate(&mut checker, 0, 0, 4, 4, 4);
        assert_eq!(checker.get_pixel(0, 0), checker.get_pixel(3, 3)); assert_ne!(checker.get_pixel(5, 5), checker.get_pixel(6, 5), "outside the area nothing changes");
    }
    #[test] fn arrows_boxes_and_words_draw_smooth_edges() {
        let mut img = solid(60, 40, [0, 0, 0, 0]); stroke(&mut img, &arrow_lines((5.0, 20.0), (50.0, 22.0), 3.0), 3.0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(25, 20).0[3], 255); assert!(img.pixels().any(|p| p.0[3] > 0 && p.0[3] < 255), "edges are anti-aliased");
        assert_eq!(box_lines((0.0, 0.0), (4.0, 4.0)).len(), 4); assert!(arrow_lines((1.0, 1.0), (1.0, 1.2), 3.0).is_empty());
        let words = text("Hi\nthere", 24.0, [255, 255, 255, 255]).unwrap(); assert!(words.height() > 48 && words.pixels().any(|p| p.0[3] > 200)); assert!(text("   ", 24.0, [0; 4]).is_none());
    }
}
