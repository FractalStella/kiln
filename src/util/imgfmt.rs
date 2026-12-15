use image::{DynamicImage, ImageError, ImageResult};
use std::path::Path;

pub const EXTS: [&str; 13] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tga", "tif", "tiff", "ico", "pnm", "ppm", "pgm"];

pub fn is_ext(ext: &str) -> bool {
    EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext))
}
pub fn is_image(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(is_ext)
}

fn bad(why: &str) -> ImageError {
    ImageError::IoError(std::io::Error::new(std::io::ErrorKind::InvalidData, why.to_string()))
}

pub fn load(bytes: &[u8]) -> ImageResult<DynamicImage> {
    if bytes.starts_with(b"GIF8") {
        return gif_first_frame(bytes).map(DynamicImage::ImageRgba8).ok_or_else(|| bad("damaged GIF"));
    }
    image::load_from_memory(bytes)
        .or_else(|e| if looks_like_tga(bytes) { image::load_from_memory_with_format(bytes, image::ImageFormat::Tga) } else { Err(e) })
}

pub fn open(path: impl AsRef<Path>) -> ImageResult<DynamicImage> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(ImageError::IoError)?;
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("tga")) {
        return image::load_from_memory_with_format(&bytes, image::ImageFormat::Tga);
    }
    load(&bytes)
}

/// `open` for a preview at most `max` pixels wide and tall; an SVG is drawn at that size (QA-0106).
pub fn open_preview(path: impl AsRef<Path>, max: u32) -> ImageResult<DynamicImage> {
    let path = path.as_ref();
    if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return open(path).map(|picture| picture.thumbnail(max, max));
    }
    let text = std::fs::read_to_string(path).map_err(ImageError::IoError)?;
    let (w, h, pixels) = crate::util::svg::rasterize(&text, max, max).ok_or_else(|| bad("damaged SVG"))?;
    image::RgbaImage::from_raw(w as u32, h as u32, pixels).map(DynamicImage::ImageRgba8).ok_or_else(|| bad("damaged SVG"))
}

pub fn web_bytes(bytes: Vec<u8>) -> Vec<u8> {
    if bytes.starts_with(b"\x89PNG")
        || bytes.starts_with(&[0xff, 0xd8])
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
    {
        return bytes;
    }
    let Ok(img) = load(&bytes) else { return bytes };
    let mut out = std::io::Cursor::new(Vec::new());
    if img.to_rgba8().write_to(&mut out, image::ImageFormat::Png).is_ok() { out.into_inner() } else { bytes }
}

fn looks_like_tga(b: &[u8]) -> bool {
    b.len() > 18 && b[1] <= 1 && matches!(b[2], 1 | 2 | 3 | 9 | 10 | 11) && matches!(b[16], 8 | 16 | 24 | 32)
}

// The first frame through the gif crate, placed on the full canvas (a frame can be smaller and offset).
fn gif_first_frame(bytes: &[u8]) -> Option<image::RgbaImage> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).ok()?;
    let (width, height) = (decoder.width() as u32, decoder.height() as u32);
    if width == 0 || height == 0 || width as u64 * height as u64 > 64_000_000 {
        return None;
    }
    let frame = decoder.read_next_frame().ok()??;
    let mut canvas = image::RgbaImage::new(width, height);
    let (fw, fh) = (frame.width as u32, frame.height as u32);
    for y in 0..fh {
        for x in 0..fw {
            let (cx, cy) = (frame.left as u32 + x, frame.top as u32 + y);
            let at = ((y * fw + x) * 4) as usize;
            if cx < width
                && cy < height
                && let Some(px) = frame.buffer.get(at..at + 4)
            {
                canvas.put_pixel(cx, cy, image::Rgba([px[0], px[1], px[2], px[3]]));
            }
        }
    }
    Some(canvas)
}

// PNG through the image crate. `png` favours speed (project saves, previews);
// `png_small` favours size (files exported to other programs).
pub fn png(w: u32, h: u32, px: &[u8], color: image::ExtendedColorType) -> image::ImageResult<Vec<u8>> {
    use image::codecs::png::{CompressionType, FilterType};
    encode_png(w, h, px, color, CompressionType::Fast, FilterType::Sub)
}
pub fn png_small(w: u32, h: u32, rgba: &[u8]) -> image::ImageResult<Vec<u8>> {
    use image::codecs::png::{CompressionType, FilterType};
    encode_png(w, h, rgba, image::ExtendedColorType::Rgba8, CompressionType::Default, FilterType::Adaptive)
}
fn encode_png(
    w: u32,
    h: u32,
    px: &[u8],
    color: image::ExtendedColorType,
    compression: image::codecs::png::CompressionType,
    filter: image::codecs::png::FilterType,
) -> image::ImageResult<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(&mut out, compression, filter).write_image(px, w, h, color)?;
    Ok(out)
}
/// An RGBA picture as PNG with its print resolution (pHYs) and colour space: sRGB colours (sRGB chunk) or linear
/// data (gamma 1.0), so other programs print it at the right size and do not colour-correct data.
pub fn png_tagged(w: u32, h: u32, rgba: &[u8], tags: crate::modules::PictureTags) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    // pHYs counts pixels per metre; an inch is 0.0254 m.
    let per_metre = (tags.dpi as f64 / 0.0254).round() as u32;
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_pixel_dims(Some(png::PixelDimensions { xppu: per_metre, yppu: per_metre, unit: png::Unit::Meter }));
    if tags.linear {
        enc.set_source_gamma(png::ScaledFloat::new(1.0));
    } else {
        enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    }
    let mut writer = enc.write_header().context("writing the PNG header")?;
    writer.write_image_data(rgba).context("writing the PNG pixels")?;
    writer.finish().context("finishing the PNG")?;
    Ok(out)
}
/// An RGBA picture as JPEG: the transparent parts are flattened over white (JPEG has no alpha), `quality` is 1 to 100,
/// and `dpi` is the print resolution other programs read.
pub fn jpeg(w: u32, h: u32, rgba: &[u8], quality: u8, dpi: u32) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use image::ImageEncoder;
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    enc.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(dpi.clamp(1, u16::MAX as u32) as u16));
    enc.write_image(&over_white(rgba), w, h, image::ExtendedColorType::Rgb8).context("encoding the JPEG")?;
    Ok(out)
}
/// RGBA over a white page as RGB.
pub fn over_white(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for p in rgba.chunks_exact(4) {
        let a = p[3] as u32;
        for c in &p[..3] {
            rgb.push(((*c as u32 * a + 255 * (255 - a) + 127) / 255) as u8);
        }
    }
    rgb
}
/// An RGBA picture as lossless WebP, transparency kept.
pub fn webp(w: u32, h: u32, rgba: &[u8]) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(rgba, w, h, image::ExtendedColorType::Rgba8).context("encoding the WebP")?;
    Ok(out)
}
/// An RGBA picture as TIFF, transparency kept.
pub fn tiff(w: u32, h: u32, rgba: &[u8]) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use image::ImageEncoder;
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::tiff::TiffEncoder::new(&mut out).write_image(rgba, w, h, image::ExtendedColorType::Rgba8).context("encoding the TIFF")?;
    Ok(out.into_inner())
}
pub fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let rgba = load(bytes).ok()?.to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

#[cfg(test)]
#[path = "../../tests/unit/util/imgfmt/tests.rs"]
mod tests;
