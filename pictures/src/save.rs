//! Saving pictures as PNG.

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageResult};

/// Makes a PNG file quickly, for project files and previews. `kind` says what `pixels` holds, such as `Rgba8`.
pub fn png(w: u32, h: u32, pixels: &[u8], kind: ExtendedColorType) -> ImageResult<Vec<u8>> {
    encode(w, h, pixels, kind, CompressionType::Fast, FilterType::Sub)
}

/// Makes a small PNG file, for exports. It takes longer than `png`.
pub fn png_small(w: u32, h: u32, rgba: &[u8]) -> ImageResult<Vec<u8>> {
    encode(w, h, rgba, ExtendedColorType::Rgba8, CompressionType::Default, FilterType::Adaptive)
}

/// Makes a PNG file with these settings.
fn encode(w: u32, h: u32, pixels: &[u8], kind: ExtendedColorType, size: CompressionType, filter: FilterType) -> ImageResult<Vec<u8>> {
    let mut out = vec![];
    PngEncoder::new_with_quality(&mut out, size, filter).write_image(pixels, w, h, kind)?;
    Ok(out)
}

/// What a picture is, beyond its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PictureTags {
    /// How big it prints, in pixels per inch.
    pub dpi: u32,
    /// Its numbers are data (a normal map, a mask, roughness), not colours.
    pub linear: bool,
}

impl PictureTags {
    /// The print size that programs assume when a picture says nothing.
    pub const SCREEN_DPI: u32 = 72;
}

impl Default for PictureTags {
    fn default() -> Self {
        Self { dpi: Self::SCREEN_DPI, linear: false }
    }
}

/// Makes a PNG file that says how big it prints and whether it holds colours or data. Other programs then print it at the
/// right size, and do not correct the colours of data.
pub fn png_tagged(w: u32, h: u32, rgba: &[u8], tags: PictureTags) -> Result<Vec<u8>, png::EncodingError> {
    // PNG counts in metres, and an inch is 0.0254 m.
    let per_metre = (f64::from(tags.dpi) / 0.0254).round() as u32;
    let mut info = png::Info::with_size(w, h);
    info.color_type = png::ColorType::Rgba;
    info.bit_depth = png::BitDepth::Eight;
    info.pixel_dims = Some(png::PixelDimensions { xppu: per_metre, yppu: per_metre, unit: png::Unit::Meter });
    if tags.linear {
        info.source_gamma = Some(png::ScaledFloat::new(1.0));
    } else {
        info.srgb = Some(png::SrgbRenderingIntent::Perceptual);
    }
    let mut out = vec![];
    let mut writer = png::Encoder::with_info(&mut out, info)?.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(out)
}
