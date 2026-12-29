//! Opening pictures. They always come out upright and in normal screen colours (sRGB), whatever the file says.

use std::io::{Cursor, Error, ErrorKind};
use std::path::Path;

use image::codecs::tiff::TiffDecoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, ImageResult};
use kiln_base::files::has_ext;

use crate::colours;

/// The picture types Kiln opens, as file extensions.
pub const EXTS: [&str; 13] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tga", "tif", "tiff", "ico", "pnm", "ppm", "pgm"];

/// The most memory the pixels of one picture may take: 2 GB, about 23,000 by 23,000 pixels. A few damaged bytes can claim
/// a size that no computer has room for, and running out of memory closes the program.
const MOST_BYTES: u64 = 2 << 30;

/// Tells whether a file is a picture Kiln opens, by its extension.
pub fn is_picture(path: &Path) -> bool {
    has_ext(path, &EXTS)
}

/// Opens a picture from the bytes of its file. An animation gives its first image.
pub fn load(bytes: &[u8]) -> ImageResult<DynamicImage> {
    load_as(bytes, format_of(bytes))
}

/// Opens a picture file.
pub fn open(path: impl AsRef<Path>) -> ImageResult<DynamicImage> {
    let path = path.as_ref();
    let bytes = std::fs::read(path)?;
    // A TGA file does not say what it is, so its extension counts.
    let format = if has_ext(path, &["tga"]) { Some(ImageFormat::Tga) } else { format_of(&bytes) };
    load_as(&bytes, format)
}

/// Opens a picture or an SVG file for a preview: it keeps its proportions and just fits in a square of `size` pixels.
pub fn open_preview(path: impl AsRef<Path>, size: u32) -> ImageResult<DynamicImage> {
    let path = path.as_ref();
    if !has_ext(path, &["svg"]) {
        return Ok(open(path)?.thumbnail(size, size));
    }
    let drawn = crate::svg::rasterize(&std::fs::read_to_string(path)?, size, size);
    drawn.map(DynamicImage::from).ok_or_else(|| Error::new(ErrorKind::InvalidData, "damaged SVG").into())
}

/// Reads the width and height of a picture, as `load` gives them, without opening its pixels. This is quick, and works
/// even when the pixels are damaged.
pub fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
    use Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format_of(bytes)?).into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    let on_its_side = matches!(decoder.orientation(), Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH));
    let size = if on_its_side { (h, w) } else { (w, h) };
    (w > 0 && h > 0).then_some(size)
}

/// Opens a picture as plain pixels: width, height, then red, green, blue and opacity (0 to 255) for each pixel.
pub fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let pixels = load(bytes).ok()?.into_rgba8();
    Some((pixels.width(), pixels.height(), pixels.into_raw()))
}

/// Turns the bytes of a picture file into a type that every web page shows. PNG, JPEG and WebP stay as they are, others
/// become PNG. What cannot be opened stays as it is.
pub fn web_bytes(bytes: Vec<u8>) -> Vec<u8> {
    if matches!(format_of(&bytes), Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) {
        return bytes;
    }
    let png = decode_rgba(&bytes).and_then(|(w, h, rgba)| crate::save::png_small(w, h, &rgba).ok());
    png.unwrap_or(bytes)
}

/// Finds the type of a picture from its first bytes. None when it is not one.
fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    image::guess_format(bytes).ok().or_else(|| looks_like_tga(bytes).then_some(ImageFormat::Tga))
}

/// Tells whether bytes can be a TGA picture. Such a file has no name at its start, so this checks that its first numbers
/// make sense: the kind of picture and the bits of a pixel.
fn looks_like_tga(b: &[u8]) -> bool {
    b.len() > 18 && b[1] <= 1 && matches!(b[2], 1 | 2 | 3 | 9 | 10 | 11) && matches!(b[16], 8 | 16 | 24 | 32)
}

/// Opens a picture of a known type, turns it the way the camera was held, and converts its colours for the screen.
fn load_as(bytes: &[u8], format: Option<ImageFormat>) -> ImageResult<DynamicImage> {
    let wrong = |why| ImageError::from(Error::new(ErrorKind::InvalidData, why));
    let format = format.ok_or_else(|| wrong("not a picture Kiln opens"))?;
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format).into_decoder()?;
    match decoder.total_bytes() {
        0 => return Err(wrong("the picture is empty")),
        MOST_BYTES.. => return Err(wrong("the picture is too big")),
        _ => {}
    }
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let profile = match format {
        // The reader sets limits on a TIFF, after which its profile is not found any more.
        ImageFormat::Tiff => TiffDecoder::new(Cursor::new(bytes))?.icc_profile(),
        _ => decoder.icc_profile(),
    };
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turn);
    Ok(match profile {
        Ok(Some(profile)) => colours::to_screen(picture, &profile),
        _ => picture,
    })
}
