use eframe::egui;

/// Sends a picture to the graphics card. One wider or taller than the card allows is shrunk to fit first: the graphics
/// library stops the program for it otherwise. Sizes on screen come from the picture, never from the texture.
pub fn upload(
    ctx: &egui::Context,
    name: impl Into<String>,
    size: [usize; 2],
    rgba: &[u8],
    options: egui::TextureOptions,
) -> egui::TextureHandle {
    ctx.load_texture(name, prepare(size, rgba, most(ctx)), options)
}

/// The most pixels the graphics card takes on one side.
pub fn most(ctx: &egui::Context) -> usize {
    ctx.input(|i| i.max_texture_side)
}

/// `upload`'s slow half, for a background thread: the picture ready for `Context::load_texture`, at most `most` a side.
pub fn prepare(size: [usize; 2], rgba: &[u8], most: usize) -> egui::ColorImage {
    match shrunk(size, rgba, most) {
        Some((size, rgba)) => egui::ColorImage::from_rgba_unmultiplied(size, &rgba),
        None => egui::ColorImage::from_rgba_unmultiplied(size, rgba),
    }
}

/// The picture at most `most` pixels wide and tall, None when it already is.
fn shrunk([w, h]: [usize; 2], rgba: &[u8], most: usize) -> Option<([usize; 2], Vec<u8>)> {
    if w.max(h) <= most || most == 0 {
        return None;
    }
    let by = most as f64 / w.max(h) as f64;
    let to = |side: usize| ((side as f64 * by).round() as usize).clamp(1, most);
    let view = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(w as u32, h as u32, rgba)?;
    let small = image::imageops::thumbnail(&view, to(w) as u32, to(h) as u32);
    Some(([to(w), to(h)], small.into_raw()))
}

#[cfg(test)]
#[path = "../../tests/unit/ui/texture/tests.rs"]
mod tests;
