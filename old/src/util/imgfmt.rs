//! What is left of the picture helpers after the shared ones moved to `pictures/`: Paint's export with a print size and a
//! colour profile, and reading a print size. They go with Paint. `Transform` and `to_icc` are gone: `moxcms` does that.
use crate::util::colour_space::Space;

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
