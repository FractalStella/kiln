//! Pictures for the graphics card, which takes them only up to a size and stops the program for a larger one.
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::thumbnail;
use image::{ImageBuffer, Rgba};

/// Sends a picture to the graphics card, shrunk when it is too large for it. Ask the picture for its size, never the
/// answer.
pub fn upload(ctx: &Context, name: &str, size: [usize; 2], rgba: &[u8], options: TextureOptions) -> TextureHandle {
    ctx.load_texture(name, prepare(size, rgba, most(ctx)), options)
}

/// The most pixels a side can have on this graphics card.
pub fn most(ctx: &Context) -> usize {
    ctx.input(|i| i.max_texture_side)
}

/// The slow part of [`upload`], which can be done in the background: gives what `Context::load_texture` takes. `rgba`
/// has four bytes for each pixel, and `most` is what [`most`] says.
pub fn prepare(size: [usize; 2], rgba: &[u8], most: usize) -> ColorImage {
    let longest = size[0].max(size[1]);
    if longest > most
        && let Some(picture) = ImageBuffer::<Rgba<u8>, &[u8]>::from_raw(size[0] as u32, size[1] as u32, rgba)
    {
        let to = size.map(|side| ((side * most) as f64 / longest as f64).round().max(1.0) as usize);
        let small = thumbnail(&picture, to[0] as u32, to[1] as u32);
        return ColorImage::from_rgba_unmultiplied(to, &small);
    }
    ColorImage::from_rgba_unmultiplied(size, rgba)
}
