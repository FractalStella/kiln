//! Drawing SVG files.

use image::RgbaImage;
use resvg::{tiny_skia, usvg};

/// Draws the text of an SVG file as pixels. It keeps its proportions and is as big as fits in `max_w` x `max_h`. None when
/// it is not an SVG. Words in it are not drawn: that needs fonts, which are not loaded here.
pub fn rasterize(svg: &str, max_w: u32, max_h: u32) -> Option<RgbaImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let size = tree.size();
    let scale = (max_w as f32 / size.width()).min(max_h as f32 / size.height());
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let side = |length: f32| ((length * scale).round() as u32).max(1);
    let mut drawn = tiny_skia::Pixmap::new(side(size.width()), side(size.height()))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut drawn.as_mut());
    // The drawing holds colours already mixed with their opacity; pictures keep the two apart.
    let pixels = drawn.pixels().iter().flat_map(|pixel| {
        let c = pixel.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    RgbaImage::from_raw(drawn.width(), drawn.height(), pixels.collect())
}
