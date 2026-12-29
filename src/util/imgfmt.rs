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
    upright(bytes)
        .or_else(|e| if looks_like_tga(bytes) { image::load_from_memory_with_format(bytes, image::ImageFormat::Tga) } else { Err(e) })
}

/// Decodes a picture and applies the turn a camera or phone wrote beside the pixels (EXIF).
fn upright(bytes: &[u8]) -> ImageResult<DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?.into_decoder()?;
    let turn = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turn);
    Ok(picture)
}

/// A picture's width and height as `load` gives them, from the start of the file: quick, and true also for a picture whose
/// pixels are damaged further on.
pub fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
    use image::{ImageDecoder, metadata::Orientation};
    let size = if bytes.starts_with(b"GIF8") {
        let side = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32);
        Some((side(6)?, side(8)?))
    } else {
        let decoder = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder();
        match decoder {
            Ok(mut d) => {
                let (w, h) = d.dimensions();
                let on_its_side = matches!(
                    d.orientation(),
                    Ok(Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH)
                );
                Some(if on_its_side { (h, w) } else { (w, h) })
            }
            Err(_) if looks_like_tga(bytes) => {
                image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Tga).into_dimensions().ok()
            }
            Err(_) => None,
        }
    };
    size.filter(|(w, h)| *w > 0 && *h > 0)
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
    let per_metre = per_metre(tags.dpi);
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
/// The most colours a PNG palette holds.
const PALETTE: usize = 256;

/// An indexed PNG: a palette that begins with `slots`, in their order, and for each pixel its number in it. What the
/// picture has besides (soft edges, colours a blend mode mixed) gets places after them; an error when those are too many.
pub fn png_indexed(w: u32, h: u32, rgba: &[u8], slots: &[[u8; 3]], tags: crate::modules::PictureTags) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    // Putting the layers together may round a colour by one.
    let near = |a: &[u8; 3], c: [u8; 3]| a.iter().zip(c).all(|(a, c)| a.abs_diff(c) <= 1);
    let mut palette: Vec<[u8; 4]> = slots.iter().map(|[r, g, b]| [*r, *g, *b, u8::MAX]).collect();
    let mut places: std::collections::HashMap<[u8; 4], usize> = palette.iter().enumerate().map(|(n, c)| (*c, n)).collect();
    let mut numbers = Vec::with_capacity(rgba.len() / 4);
    for p in rgba.chunks_exact(4) {
        // Every clear pixel is the same one.
        let p = if p[3] == 0 { [0; 4] } else { [p[0], p[1], p[2], p[3]] };
        let n = *places.entry(p).or_insert_with(|| {
            let slot = slots.iter().position(|s| p[3] == u8::MAX && near(s, [p[0], p[1], p[2]]));
            slot.unwrap_or_else(|| {
                palette.push(p);
                palette.len() - 1
            })
        });
        numbers.push(n as u8);
    }
    let count = palette.len();
    anyhow::ensure!(
        count <= PALETTE,
        "with its soft edges and mixed colours this picture has {count} colours, and an indexed PNG holds {PALETTE}: turn Indexed colours off"
    );
    let per_metre = per_metre(tags.dpi);
    let mut info = png::Info::with_size(w, h);
    info.color_type = png::ColorType::Indexed;
    info.bit_depth = png::BitDepth::Eight;
    info.palette = Some(palette.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>().into());
    if palette.iter().any(|c| c[3] < u8::MAX) {
        info.trns = Some(palette.iter().map(|c| c[3]).collect::<Vec<u8>>().into());
    }
    info.pixel_dims = Some(png::PixelDimensions { xppu: per_metre, yppu: per_metre, unit: png::Unit::Meter });
    if tags.linear {
        info.source_gamma = Some(png::ScaledFloat::new(1.0));
    } else {
        info.srgb = Some(png::SrgbRenderingIntent::Perceptual);
    }
    let mut out = Vec::new();
    let enc = png::Encoder::with_info(&mut out, info).context("writing the PNG header")?;
    let mut writer = enc.write_header().context("writing the PNG header")?;
    writer.write_image_data(&numbers).context("writing the PNG pixels")?;
    writer.finish().context("finishing the PNG")?;
    Ok(out)
}
/// A print resolution as pHYs has it: pixels per metre. An inch is 0.0254 m.
fn per_metre(dpi: u32) -> u32 {
    (f64::from(dpi) / 0.0254).round() as u32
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
/// The resolution entries of a TIFF's first directory: (where the entry starts, its tag), for XResolution (282),
/// YResolution (283) and ResolutionUnit (296), and whether the file is little-endian.
fn tiff_res_entries(b: &[u8]) -> Option<(bool, Vec<(usize, u16)>)> {
    let le = b.get(..2)? == b"II";
    let ifd = tiff_u32(b, 4, le)? as usize;
    let n = tiff_u16(b, ifd, le)? as usize;
    let found =
        (0..n).map(|e| ifd + 2 + e * 12).filter_map(|at| Some((at, tiff_u16(b, at, le)?))).filter(|(_, t)| matches!(t, 282 | 283 | 296));
    Some((le, found.collect()))
}
fn tiff_u16(b: &[u8], i: usize, le: bool) -> Option<u16> {
    let s: [u8; 2] = b.get(i..i + 2)?.try_into().ok()?;
    Some(if le { u16::from_le_bytes(s) } else { u16::from_be_bytes(s) })
}
fn tiff_u32(b: &[u8], i: usize, le: bool) -> Option<u32> {
    let s: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?;
    Some(if le { u32::from_le_bytes(s) } else { u32::from_be_bytes(s) })
}
/// Writes `dpi` into the resolution entries the encoder left at 1/1 with no unit.
fn tiff_set_dpi(b: &mut [u8], dpi: u32) -> Option<()> {
    let (le, entries) = tiff_res_entries(b)?;
    let put32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    for (at, tag) in entries {
        if tag == 296 {
            // A SHORT sits in the entry itself; 2 is inches.
            let unit = if le { 2u16.to_le_bytes() } else { 2u16.to_be_bytes() };
            b.get_mut(at + 8..at + 10)?.copy_from_slice(&unit);
        } else {
            let off = tiff_u32(b, at + 8, le)? as usize;
            b.get_mut(off..off + 4)?.copy_from_slice(&put32(dpi.max(1)));
            b.get_mut(off + 4..off + 8)?.copy_from_slice(&put32(1));
        }
    }
    Some(())
}
/// A TIFF's print resolution in pixels per inch, when it gives one in inches or centimetres.
fn tiff_dpi(b: &[u8]) -> Option<u32> {
    let (le, entries) = tiff_res_entries(b)?;
    let unit = entries.iter().find(|e| e.1 == 296).and_then(|e| tiff_u16(b, e.0 + 8, le)).unwrap_or(2);
    let at = entries.iter().find(|e| e.1 == 282)?.0;
    let off = tiff_u32(b, at + 8, le)? as usize;
    let (n, d) = (tiff_u32(b, off, le)? as f64, tiff_u32(b, off + 4, le)?.max(1) as f64);
    let per_inch = match unit {
        2 => n / d,
        3 => n / d * 2.54,
        _ => return None,
    };
    (per_inch.round() >= 1.0).then(|| per_inch.round() as u32)
}
/// An RGBA picture as TIFF, transparency kept, colours converted to `space` (profile embedded), 16 bits per channel
/// with `deep`, `dpi` pixels per inch.
pub fn tiff(w: u32, h: u32, rgba: &[u8], space: Space, deep: bool, dpi: u32) -> anyhow::Result<Vec<u8>> {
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
    let mut out = out.into_inner();
    // The image crate's TIFF encoder has no resolution setting: its placeholder 1/1 entries are filled in after.
    tiff_set_dpi(&mut out, dpi);
    Ok(out)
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

/// The print resolution and linear-data mark a picture carries: PNG's pHYs and a gamma of 1.0 with no colour profile
/// (what `png_tagged` writes for data), JPEG's JFIF density, TIFF's resolution. None when it carries neither, so the caller keeps its own.
pub fn picture_tags(bytes: &[u8]) -> Option<crate::modules::PictureTags> {
    use crate::modules::PictureTags;
    // An inch is 0.0254 m and 2.54 cm.
    let dpi = |per_inch: f64| (per_inch.round() as u32 > 0).then(|| per_inch.round() as u32);
    if bytes.starts_with(b"\x89PNG") {
        let reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
        let info = reader.info();
        let res = info.pixel_dims.filter(|d| d.unit == png::Unit::Meter).and_then(|d| dpi(d.xppu as f64 * 0.0254));
        // The decoder fills `gama_chunk`, not `source_gamma` (png 0.18).
        let linear = info.gama_chunk.or(info.source_gamma).is_some_and(|g| g.into_scaled() == 100_000)
            && info.srgb.is_none()
            && info.icc_profile.is_none();
        return (res.is_some() || linear).then(|| PictureTags { dpi: res.unwrap_or(PictureTags::SCREEN_DPI), linear });
    }
    if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        return tiff_dpi(bytes).map(|dpi| PictureTags { dpi, linear: false });
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF, 0xE0]) && bytes.get(6..11) == Some(b"JFIF\0".as_slice()) && bytes.len() >= 16 {
        let x = u16::from_be_bytes([bytes[14], bytes[15]]) as f64;
        let res = match bytes[13] {
            1 => dpi(x),
            2 => dpi(x * 2.54),
            _ => None,
        };
        return res.map(|dpi| PictureTags { dpi, linear: false });
    }
    None
}

#[cfg(test)]
#[path = "../../tests/unit/util/imgfmt/tests.rs"]
mod tests;
