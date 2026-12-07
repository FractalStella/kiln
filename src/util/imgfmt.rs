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

fn gif_first_frame(b: &[u8]) -> Option<image::RgbaImage> {
    let word = |at: usize| -> Option<usize> { Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize) };
    let (width, height) = (word(6)?, word(8)?);
    if width == 0 || height == 0 || width * height > 64_000_000 {
        return None;
    }
    let flags = *b.get(10)?;
    let mut at = 13;
    let table = |at: &mut usize, flags: u8| -> Option<Vec<u8>> {
        let n = 3 << ((flags & 7) + 1);
        let t = b.get(*at..*at + n)?.to_vec();
        *at += n;
        Some(t)
    };
    let global = if flags & 0x80 != 0 { table(&mut at, flags)? } else { vec![] };
    let mut clear: Option<u8> = None;
    loop {
        match *b.get(at)? {
            0x21 => {
                if *b.get(at + 1)? == 0xf9 && *b.get(at + 3)? & 1 != 0 {
                    clear = Some(*b.get(at + 6)?);
                }
                at += 2;
                loop {
                    let n = *b.get(at)? as usize;
                    at += n + 1;
                    if n == 0 {
                        break;
                    }
                }
            }
            0x2c => {
                let (x, y, w, h) = (word(at + 1)?, word(at + 3)?, word(at + 5)?, word(at + 7)?);
                let f = *b.get(at + 9)?;
                at += 10;
                if w == 0 || h == 0 || w * h > 64_000_000 {
                    return None;
                }
                let local = if f & 0x80 != 0 { Some(table(&mut at, f)?) } else { None };
                let palette = local.as_deref().unwrap_or(&global);
                let size = *b.get(at)?;
                at += 1;
                if !(2..=11).contains(&size) {
                    return None;
                }
                let mut packed = Vec::new();
                loop {
                    let n = *b.get(at)? as usize;
                    at += 1;
                    if n == 0 {
                        break;
                    }
                    packed.extend_from_slice(b.get(at..at + n)?);
                    at += n;
                }
                let mut pixels = vec![0u8; w * h];
                let mut done = 0;
                let mut input = &packed[..];
                let mut lzw = weezl::decode::Decoder::new(weezl::BitOrder::Lsb, size);
                while done < pixels.len() {
                    let r = lzw.decode_bytes(input, &mut pixels[done..]);
                    input = &input[r.consumed_in..];
                    done += r.consumed_out;
                    if !matches!(r.status, Ok(weezl::LzwStatus::Ok)) || (r.consumed_in == 0 && r.consumed_out == 0) {
                        break;
                    }
                }
                if done == 0 {
                    return None;
                }
                let rows: Vec<usize> = if f & 0x40 != 0 {
                    [(0, 8), (4, 8), (2, 4), (1, 2)].iter().flat_map(|(from, step)| (*from..h).step_by(*step)).collect()
                } else {
                    (0..h).collect()
                };
                let mut out = image::RgbaImage::new(width as u32, height as u32);
                for (line, row) in rows.iter().enumerate() {
                    for col in 0..w {
                        let k = line * w + col;
                        if k >= done || x + col >= width || y + row >= height {
                            continue;
                        }
                        let index = pixels[k];
                        if Some(index) == clear {
                            continue;
                        }
                        let c = palette.get(index as usize * 3..index as usize * 3 + 3)?;
                        out.put_pixel((x + col) as u32, (y + row) as u32, image::Rgba([c[0], c[1], c[2], 255]));
                    }
                }
                return Some(out);
            }
            _ => return None,
        }
    }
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
pub fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let rgba = load(bytes).ok()?.to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

#[cfg(test)]
#[path = "../../tests/unit/util/imgfmt/tests.rs"]
mod tests;
