// Draws an SVG into RGBA pixels with resvg, scaled to fit inside max_w x max_h (keeping its proportions).
// Text needs fonts, which are not loaded here, so text in an SVG is not drawn.

pub fn rasterize(svg: &str, max_w: u32, max_h: u32) -> Option<(usize, usize, Vec<u8>)> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = (max_w as f32 / size.width()).min(max_h as f32 / size.height());
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let (w, h) = (((size.width() * scale).round() as u32).max(1), ((size.height() * scale).round() as u32).max(1));
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia keeps premultiplied colours; Kiln's images expect straight RGBA.
    let pixels = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Some((w as usize, h as usize, pixels.collect()))
}

#[cfg(test)]
#[path = "../../tests/unit/util/svg/tests.rs"]
mod tests;
