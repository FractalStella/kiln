use image::{DynamicImage, ImageError, ImageResult};
use std::path::Path;

pub const EXTS: [&str; 13] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tga", "tif", "tiff", "ico", "pnm", "ppm", "pgm"];

pub fn is_ext(ext: &str) -> bool { EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext)) }
pub fn is_image(path: &Path) -> bool { path.extension().and_then(|e| e.to_str()).is_some_and(is_ext) }

fn bad(why: &str) -> ImageError { ImageError::IoError(std::io::Error::new(std::io::ErrorKind::InvalidData, why.to_string())) }

pub fn load(bytes: &[u8]) -> ImageResult<DynamicImage> {
    if bytes.starts_with(b"GIF8") { return gif_first_frame(bytes).map(DynamicImage::ImageRgba8).ok_or_else(|| bad("damaged GIF")); }
    image::load_from_memory(bytes).or_else(|e| if looks_like_tga(bytes) { image::load_from_memory_with_format(bytes, image::ImageFormat::Tga) } else { Err(e) })
}

pub fn open(path: impl AsRef<Path>) -> ImageResult<DynamicImage> {
    let path = path.as_ref(); let bytes = std::fs::read(path).map_err(ImageError::IoError)?;
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("tga")) { return image::load_from_memory_with_format(&bytes, image::ImageFormat::Tga); }
    load(&bytes)
}

pub fn web_bytes(bytes: Vec<u8>) -> Vec<u8> {
    if bytes.starts_with(b"\x89PNG") || bytes.starts_with(&[0xff, 0xd8]) || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")) { return bytes; }
    let Ok(img) = load(&bytes) else { return bytes };
    let mut out = std::io::Cursor::new(Vec::new());
    if img.to_rgba8().write_to(&mut out, image::ImageFormat::Png).is_ok() { out.into_inner() } else { bytes }
}

fn looks_like_tga(b: &[u8]) -> bool { b.len() > 18 && b[1] <= 1 && matches!(b[2], 1 | 2 | 3 | 9 | 10 | 11) && matches!(b[16], 8 | 16 | 24 | 32) }

fn gif_first_frame(b: &[u8]) -> Option<image::RgbaImage> {
    let word = |at: usize| -> Option<usize> { Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize) };
    let (width, height) = (word(6)?, word(8)?);
    if width == 0 || height == 0 || width * height > 64_000_000 { return None; }
    let flags = *b.get(10)?; let mut at = 13;
    let mut table = |at: &mut usize, flags: u8| -> Option<Vec<u8>> { let n = 3 << ((flags & 7) + 1); let t = b.get(*at..*at + n)?.to_vec(); *at += n; Some(t) };
    let global = if flags & 0x80 != 0 { table(&mut at, flags)? } else { vec![] };
    let mut clear: Option<u8> = None;
    loop {
        match *b.get(at)? {
            0x21 => {
                if *b.get(at + 1)? == 0xf9 && *b.get(at + 3)? & 1 != 0 { clear = Some(*b.get(at + 6)?); }
                at += 2; loop { let n = *b.get(at)? as usize; at += n + 1; if n == 0 { break; } }
            }
            0x2c => {
                let (x, y, w, h) = (word(at + 1)?, word(at + 3)?, word(at + 5)?, word(at + 7)?); let f = *b.get(at + 9)?; at += 10;
                if w == 0 || h == 0 || w * h > 64_000_000 { return None; }
                let local = if f & 0x80 != 0 { Some(table(&mut at, f)?) } else { None };
                let palette = local.as_deref().unwrap_or(&global);
                let size = *b.get(at)?; at += 1; if !(2..=11).contains(&size) { return None; }
                let mut packed = Vec::new(); loop { let n = *b.get(at)? as usize; at += 1; if n == 0 { break; } packed.extend_from_slice(b.get(at..at + n)?); at += n; }
                let mut pixels = vec![0u8; w * h]; let mut done = 0; let mut input = &packed[..]; let mut lzw = weezl::decode::Decoder::new(weezl::BitOrder::Lsb, size);
                while done < pixels.len() { let r = lzw.decode_bytes(input, &mut pixels[done..]); input = &input[r.consumed_in..]; done += r.consumed_out; if !matches!(r.status, Ok(weezl::LzwStatus::Ok)) || (r.consumed_in == 0 && r.consumed_out == 0) { break; } }
                if done == 0 { return None; }
                let rows: Vec<usize> = if f & 0x40 != 0 { [(0, 8), (4, 8), (2, 4), (1, 2)].iter().flat_map(|(from, step)| (*from..h).step_by(*step)).collect() } else { (0..h).collect() };
                let mut out = image::RgbaImage::new(width as u32, height as u32);
                for (line, row) in rows.iter().enumerate() { for col in 0..w {
                    let k = line * w + col; if k >= done || x + col >= width || y + row >= height { continue; }
                    let index = pixels[k]; if Some(index) == clear { continue; }
                    let c = palette.get(index as usize * 3..index as usize * 3 + 3)?; out.put_pixel((x + col) as u32, (y + row) as u32, image::Rgba([c[0], c[1], c[2], 255]));
                } }
                return Some(out);
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_listed_format_that_kiln_can_write_reads_back() {
        let img = image::RgbaImage::from_fn(9, 5, |x, y| image::Rgba([(x * 20) as u8, (y * 40) as u8, 90, 255]));
        let dir = std::env::temp_dir().join(format!("kiln-imgfmt-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        for ext in ["png", "bmp", "tga", "tiff", "ico", "ppm"] {
            let path = dir.join(format!("a.{ext}"));
            if ext == "ppm" { DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img.clone()).to_rgb8()).save(&path).unwrap(); } else { img.save(&path).unwrap(); }
            let back = open(&path).unwrap_or_else(|e| panic!("{ext}: {e}")).to_rgba8(); assert_eq!(back, img, "{ext}"); assert!(is_image(&path));
            let bytes = std::fs::read(&path).unwrap(); assert_eq!(load(&web_bytes(bytes)).unwrap().to_rgba8(), img, "{ext} stored in a document");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test] fn gifs_open_with_their_see_through_colour() {
        let frames = crate::texgen::animenc::Clip::fixed_fps(3, 2, vec![vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 0, 0, 0, 0, 255, 255, 255, 0, 0, 255, 0, 255, 0, 255]], 8.0);
        let bytes = crate::texgen::animenc::gif(&frames).unwrap(); let back = load(&bytes).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (3, 2)); assert_eq!(back.get_pixel(0, 0).0, [255, 0, 0, 255]); assert_eq!(back.get_pixel(2, 0).0[3], 0); assert_eq!(back.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert!(load(b"GIF89a\x01\x00").is_err());
    }
}
