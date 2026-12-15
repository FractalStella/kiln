use crate::util::colour_space::{Profile, Space, Transform};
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
    png_in(w, h, rgba, tags, Space::Srgb, false)
}
/// `png_tagged` with the sRGB colours converted to `space` (its ICC profile embedded) and, with `deep`, 16 bits per
/// channel (QA-0209). Linear data is never converted.
pub fn png_in(w: u32, h: u32, rgba: &[u8], tags: crate::modules::PictureTags, space: Space, deep: bool) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    // pHYs counts pixels per metre; an inch is 0.0254 m.
    let per_metre = (tags.dpi as f64 / 0.0254).round() as u32;
    let space = if tags.linear { Space::Srgb } else { space };
    let mut info = png::Info::with_size(w, h);
    info.color_type = png::ColorType::Rgba;
    info.bit_depth = if deep { png::BitDepth::Sixteen } else { png::BitDepth::Eight };
    info.pixel_dims = Some(png::PixelDimensions { xppu: per_metre, yppu: per_metre, unit: png::Unit::Meter });
    if tags.linear {
        info.source_gamma = Some(png::ScaledFloat::new(1.0));
    } else if space == Space::Srgb {
        info.srgb = Some(png::SrgbRenderingIntent::Perceptual);
    } else {
        info.icc_profile = Some(std::borrow::Cow::Owned(space.profile().to_icc()));
    }
    let px = colours_in(rgba, space, deep);
    let mut out = Vec::new();
    let enc = png::Encoder::with_info(&mut out, info).context("writing the PNG header")?;
    let mut writer = enc.write_header().context("writing the PNG header")?;
    writer.write_image_data(&px).context("writing the PNG pixels")?;
    writer.finish().context("finishing the PNG")?;
    Ok(out)
}
/// sRGB RGBA as the bytes of a picture in `space`: 8-bit, or 16-bit big-endian (the order the png crate writes as is).
fn colours_in(rgba: &[u8], space: Space, deep: bool) -> Vec<u8> {
    match (space, deep) {
        (Space::Srgb, false) => rgba.to_vec(),
        (_, false) => Transform::new(&Space::Srgb.profile(), &space.profile()).rgba8_to8(rgba),
        (_, true) => deep_rgba(rgba, space).iter().flat_map(|v| v.to_be_bytes()).collect(),
    }
}
fn deep_rgba(rgba: &[u8], space: Space) -> Vec<u16> {
    if space == Space::Srgb {
        return rgba.iter().map(|v| *v as u16 * 257).collect();
    }
    Transform::new(&Space::Srgb.profile(), &space.profile()).rgba8_to16(rgba)
}
/// An RGBA picture as JPEG: the transparent parts are flattened over white (JPEG has no alpha), `quality` is 1 to 100,
/// and `dpi` is the print resolution other programs read. Colours are converted to `space`, whose profile is embedded.
pub fn jpeg(w: u32, h: u32, rgba: &[u8], quality: u8, dpi: u32, space: Space) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use image::ImageEncoder;
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    enc.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(dpi.clamp(1, u16::MAX as u32) as u16));
    embed(&mut enc, space);
    enc.write_image(&over_white(&colours_in(rgba, space, false)), w, h, image::ExtendedColorType::Rgb8).context("encoding the JPEG")?;
    Ok(out)
}
// sRGB needs no profile: programs take an untagged picture as sRGB.
fn embed(enc: &mut impl image::ImageEncoder, space: Space) {
    if space != Space::Srgb {
        let _ = enc.set_icc_profile(space.profile().to_icc());
    }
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
/// An RGBA picture as lossless WebP, transparency kept, colours converted to `space` (profile embedded).
pub fn webp(w: u32, h: u32, rgba: &[u8], space: Space) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use image::ImageEncoder;
    let mut out = Vec::new();
    let mut enc = image::codecs::webp::WebPEncoder::new_lossless(&mut out);
    embed(&mut enc, space);
    enc.write_image(&colours_in(rgba, space, false), w, h, image::ExtendedColorType::Rgba8).context("encoding the WebP")?;
    Ok(out)
}
/// An RGBA picture as TIFF, transparency kept, colours converted to `space` (profile embedded), 16 bits per channel
/// with `deep`.
pub fn tiff(w: u32, h: u32, rgba: &[u8], space: Space, deep: bool) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use image::ImageEncoder;
    let mut out = std::io::Cursor::new(Vec::new());
    let mut enc = image::codecs::tiff::TiffEncoder::new(&mut out);
    embed(&mut enc, space);
    if deep {
        // The image encoders take 16-bit samples in the machine's own byte order.
        let px: Vec<u8> = deep_rgba(rgba, space).iter().flat_map(|v| v.to_ne_bytes()).collect();
        enc.write_image(&px, w, h, image::ExtendedColorType::Rgba16).context("encoding the TIFF")?;
    } else {
        enc.write_image(&colours_in(rgba, space, false), w, h, image::ExtendedColorType::Rgba8).context("encoding the TIFF")?;
    }
    Ok(out.into_inner())
}
pub fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let rgba = load(bytes).ok()?.to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}
/// The ICC profile a picture file carries (PNG iCCP, JPEG APP2, WebP ICCP, TIFF), if any.
pub fn embedded_icc(bytes: &[u8]) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    if bytes.starts_with(b"GIF8") {
        return None;
    }
    if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        // ImageReader sets limits on the TIFF decoder, after which it no longer finds the profile tag.
        return image::codecs::tiff::TiffDecoder::new(std::io::Cursor::new(bytes)).ok()?.icc_profile().ok().flatten();
    }
    let mut dec = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    dec.icc_profile().ok().flatten()
}
/// `decode_rgba` with colour management (QA-0209): a picture tagged with another RGB profile (Display P3 from a
/// phone, Adobe RGB from a camera) is converted to sRGB, Kiln's working space, from its full depth (16-bit pictures
/// are rounded once, at the end). The fourth value names the profile it was converted from.
pub fn decode_rgba_managed(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>, Option<String>)> {
    let from = embedded_icc(bytes).and_then(|icc| Profile::from_icc(&icc)).filter(|p| !p.is_srgb());
    let img = load(bytes).ok()?;
    let (w, h) = (img.width(), img.height());
    match from {
        None => Some((w, h, img.to_rgba8().into_raw(), None)),
        Some(p) => {
            let px = Transform::new(&p, &Space::Srgb.profile()).rgba16_to8(img.to_rgba16().as_raw());
            Some((w, h, px, Some(p.name)))
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/util/imgfmt/tests.rs"]
mod tests;
