use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use kiln_pictures::open::*;
use kiln_pictures::save::png;
use moxcms::ColorProfile;

/// The file of a picture in this format.
fn file(picture: impl Into<DynamicImage>, format: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    picture.into().write_to(&mut out, format).unwrap();
    out.into_inner()
}

/// 16 x 8 pixels: red on the left, blue on the right.
fn red_and_blue() -> RgbImage {
    RgbImage::from_fn(16, 8, |x, _| if x < 8 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) })
}

/// A PNG file with one pixel, whose numbers are in the colours of `profile`.
fn png_in(profile: &ColorProfile, pixel: &[u8], kind: ExtendedColorType) -> Vec<u8> {
    let mut out = vec![];
    let mut encoder = image::codecs::png::PngEncoder::new(&mut out);
    encoder.set_icc_profile(profile.encode().unwrap()).unwrap();
    encoder.write_image(pixel, 1, 1, kind).unwrap();
    out
}

/// A JPEG file with an EXIF note that says "turn a quarter to the right", as phones write it.
fn sideways_photo() -> Vec<u8> {
    let mut jpeg = file(red_and_blue(), ImageFormat::Jpeg);
    let note = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let mut block = vec![0xFF, 0xE1];
    block.extend((note.len() as u16 + 2).to_be_bytes());
    block.extend_from_slice(note);
    jpeg.splice(2..2, block);
    jpeg
}

#[test]
fn pictures_are_known_by_their_extension() {
    for name in ["a.png", "b.JPG", "c.jpeg", "d.webp", "e.gif", "f.Tiff"] {
        assert!(is_picture(Path::new(name)), "{name}");
    }
    for name in ["a.svg", "a.txt", "png"] {
        assert!(!is_picture(Path::new(name)), "{name}");
    }
}

#[test]
fn every_listed_type_opens_from_memory_and_from_a_file() {
    let folder = tempfile::tempdir().unwrap();
    for ext in EXTS {
        let picture = DynamicImage::from(red_and_blue());
        // An icon must have an opacity.
        let picture = if ext == "ico" { picture.into_rgba8().into() } else { picture };
        let bytes = file(picture, ImageFormat::from_extension(ext).unwrap());
        let path = folder.path().join(format!("picture.{ext}"));
        std::fs::write(&path, &bytes).unwrap();
        for picture in [load(&bytes).expect(ext), open(&path).expect(ext)] {
            let pixels = picture.into_rgb8();
            assert_eq!(pixels.dimensions(), (16, 8), "{ext}");
            let (left, right) = (pixels.get_pixel(2, 4).0, pixels.get_pixel(13, 4).0);
            assert!(left[0] > 240 && left[2] < 15 && right[2] > 240 && right[0] < 15, "{ext}: {left:?} {right:?}");
        }
        assert_eq!(size_of(&bytes), Some((16, 8)), "{ext}");
    }
}

#[test]
fn a_wrong_extension_does_not_matter() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("picture.jpg");
    std::fs::write(&path, file(red_and_blue(), ImageFormat::Png)).unwrap();
    assert_eq!(open(&path).unwrap().width(), 16);
}

#[test]
fn what_is_not_a_picture_is_an_error() {
    let png = file(red_and_blue(), ImageFormat::Png);
    for wrong in [&b""[..], b"not a picture", b"GIF89a\x01\x00", &png[..40]] {
        assert!(load(wrong).is_err());
        assert!(decode_rgba(wrong).is_none());
    }
    assert!(open("none.png").is_err());
}

#[test]
fn a_gif_gives_its_first_image_in_place() {
    use image::codecs::gif::GifEncoder;
    let mut gif = vec![];
    {
        let first = RgbaImage::from_fn(4, 3, |x, _| if x == 0 { Rgba([0; 4]) } else { Rgba([255, 0, 0, 255]) });
        let second = RgbaImage::from_pixel(4, 3, Rgba([0, 0, 255, 255]));
        let mut encoder = GifEncoder::new(&mut gif);
        encoder.encode_frames([first, second].map(image::Frame::new)).unwrap();
    }
    let picture = load(&gif).unwrap().into_rgba8();
    assert_eq!(picture.dimensions(), (4, 3));
    assert_eq!(picture.get_pixel(0, 0).0[3], 0, "see-through");
    assert_eq!(picture.get_pixel(3, 2).0, [255, 0, 0, 255]);
}

#[test]
fn a_picture_with_an_impossible_size_is_an_error() {
    // A GIF that holds one pixel, on a screen of the size it claims.
    let gif = |side: u16| {
        let [low, high] = side.to_le_bytes();
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend([low, high, low, high, 0x80, 0, 0, 0, 0, 0, 255, 255, 255]);
        bytes.extend([0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0, 0x3b]);
        bytes
    };
    assert!(load(&gif(1)).is_ok());
    for side in [0, 65535] {
        assert!(load(&gif(side)).is_err(), "{side}");
        assert_eq!(web_bytes(gif(side)), gif(side), "{side}");
    }
    // The other types go through the same check.
    let mut bmp = file(red_and_blue(), ImageFormat::Bmp);
    bmp[18..26].copy_from_slice(&[0x60, 0xea, 0, 0, 0x60, 0xea, 0, 0]);
    assert!(load(&bmp).is_err());
}

#[test]
fn a_photo_taken_sideways_is_turned_upright() {
    let photo = sideways_photo();
    let picture = load(&photo).unwrap().into_rgb8();
    assert_eq!(picture.dimensions(), (8, 16));
    assert!(picture.get_pixel(4, 2).0[0] > 200 && picture.get_pixel(4, 13).0[2] > 200);
    assert_eq!(size_of(&photo), Some((8, 16)));
}

#[test]
fn a_photo_with_its_own_colours_is_converted_for_the_screen() {
    let phone = ColorProfile::new_display_p3();
    let near = |found: &[u8], wanted: &[u8]| found.iter().zip(wanted).all(|(a, b)| a.abs_diff(*b) <= 2);
    // What Kiln's own conversion gave for this colour before.
    let screen = [215, 93, 31, 128];
    let rgba = load(&png_in(&phone, &[200, 100, 50, 128], ExtendedColorType::Rgba8)).unwrap().into_rgba8();
    assert!(near(rgba.as_raw(), &screen), "{rgba:?}");
    let rgb = load(&png_in(&phone, &[200, 100, 50], ExtendedColorType::Rgb8)).unwrap().into_rgb8();
    assert!(near(rgb.as_raw(), &screen), "{rgb:?}");
    let deep: Vec<u8> = [200u16, 100, 50, 128].iter().flat_map(|v| (v * 257).to_ne_bytes()).collect();
    let deep = load(&png_in(&phone, &deep, ExtendedColorType::Rgba16)).unwrap();
    assert_eq!(deep.color(), image::ColorType::Rgba16, "it stays as fine as it was");
    assert!(near(deep.into_rgba8().as_raw(), &screen));
}

#[test]
fn profiles_are_found_in_every_type_that_can_hold_one() {
    let profile = ColorProfile::new_display_p3().encode().unwrap();
    let pixels = [200, 100, 50].repeat(64);
    let write = |encoder: &mut dyn FnMut(&mut Cursor<Vec<u8>>)| {
        let mut out = Cursor::new(vec![]);
        encoder(&mut out);
        out.into_inner()
    };
    let files = [
        write(&mut |out| {
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(out, 100);
            encoder.set_icc_profile(profile.clone()).unwrap();
            encoder.write_image(&pixels, 8, 8, ExtendedColorType::Rgb8).unwrap();
        }),
        write(&mut |out| {
            let mut encoder = image::codecs::webp::WebPEncoder::new_lossless(out);
            encoder.set_icc_profile(profile.clone()).unwrap();
            encoder.write_image(&pixels, 8, 8, ExtendedColorType::Rgb8).unwrap();
        }),
        write(&mut |out| {
            let mut encoder = image::codecs::tiff::TiffEncoder::new(out);
            encoder.set_icc_profile(profile.clone()).unwrap();
            encoder.write_image(&pixels, 8, 8, ExtendedColorType::Rgb8).unwrap();
        }),
    ];
    for (file, name) in files.iter().zip(["JPEG", "WebP", "TIFF"]) {
        let pixel = load(file).unwrap().into_rgb8().get_pixel(4, 4).0;
        assert!(pixel[0] > 210 && pixel[2] < 40, "{name}: {pixel:?}");
    }
}

#[test]
fn a_profile_that_changes_nothing_or_makes_no_sense_leaves_the_pixels() {
    let pixel = [201, 99, 50, 128];
    let screen = png_in(&ColorProfile::new_srgb(), &pixel, ExtendedColorType::Rgba8);
    assert_eq!(load(&screen).unwrap().into_rgba8().as_raw(), &pixel);
    let grey = png_in(&ColorProfile::new_gray_with_gamma(1.0), &[100], ExtendedColorType::L8);
    assert_eq!(load(&grey).unwrap().into_luma8().as_raw(), &[100]);
    let mut damaged = vec![];
    let mut encoder = image::codecs::png::PngEncoder::new(&mut damaged);
    encoder.set_icc_profile(b"not a profile".to_vec()).unwrap();
    encoder.write_image(&pixel, 1, 1, ExtendedColorType::Rgba8).unwrap();
    assert_eq!(load(&damaged).unwrap().into_rgba8().as_raw(), &pixel);
}

#[test]
fn previews_fit_in_their_square() {
    let folder = tempfile::tempdir().unwrap();
    let (picture, drawing, wrong) = (folder.path().join("a.png"), folder.path().join("b.SVG"), folder.path().join("c.svg"));
    std::fs::write(&picture, file(red_and_blue(), ImageFormat::Png)).unwrap();
    std::fs::write(&drawing, "<svg viewBox='0 0 20 10'><rect width='20' height='10' fill='red'/></svg>").unwrap();
    std::fs::write(&wrong, "hello").unwrap();
    for path in [&picture, &drawing] {
        let preview = open_preview(path, 8).unwrap();
        assert_eq!((preview.width(), preview.height()), (8, 4));
    }
    assert!(open_preview(&wrong, 8).is_err());
}

#[test]
fn the_size_is_read_without_the_pixels() {
    let whole = png(3, 2, &[9; 24], ExtendedColorType::Rgba8).unwrap();
    assert_eq!(size_of(&whole), Some((3, 2)));
    assert_eq!(size_of(&whole[..whole.len() - 20]), Some((3, 2)), "the pixels are damaged, the size is not");
    assert_eq!(size_of(b"not a picture"), None);
}

#[test]
fn plain_pixels_come_with_their_size() {
    assert_eq!(decode_rgba(&png(1, 2, &[7; 8], ExtendedColorType::Rgba8).unwrap()), Some((1, 2, vec![7; 8])));
}

#[test]
fn web_pages_get_a_type_they_show() {
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let bytes = file(red_and_blue(), format);
        assert_eq!(web_bytes(bytes.clone()), bytes, "{format:?} stays");
    }
    let turned = web_bytes(file(red_and_blue(), ImageFormat::Bmp));
    assert_eq!(image::guess_format(&turned).unwrap(), ImageFormat::Png);
    assert_eq!(load(&turned).unwrap().into_rgb8(), red_and_blue());
    assert_eq!(web_bytes(b"hello".to_vec()), b"hello");
}
