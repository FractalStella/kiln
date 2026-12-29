use super::*;
#[test]
fn every_listed_format_that_kiln_can_write_reads_back() {
    let img = image::RgbaImage::from_fn(9, 5, |x, y| image::Rgba([(x * 20) as u8, (y * 40) as u8, 90, 255]));
    let dir = std::env::temp_dir().join(format!("kiln-imgfmt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["png", "bmp", "tga", "tiff", "ico", "ppm"] {
        let path = dir.join(format!("a.{ext}"));
        if ext == "ppm" {
            DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img.clone()).to_rgb8()).save(&path).unwrap();
        } else {
            img.save(&path).unwrap();
        }
        let back = open(&path).unwrap_or_else(|e| panic!("{ext}: {e}")).to_rgba8();
        assert_eq!(back, img, "{ext}");
        assert!(is_image(&path));
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(load(&web_bytes(bytes)).unwrap().to_rgba8(), img, "{ext} stored in a document");
    }
    let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn gifs_open_with_their_see_through_colour() {
    let frames = crate::texgen::animenc::Clip::fixed_fps(
        3,
        2,
        vec![vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 0, 0, 0, 0, 255, 255, 255, 0, 0, 255, 0, 255, 0, 255]],
        8.0,
    );
    let bytes = crate::texgen::animenc::gif(&frames).unwrap();
    let back = load(&bytes).unwrap().to_rgba8();
    assert_eq!(back.dimensions(), (3, 2));
    assert_eq!(back.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(back.get_pixel(2, 0).0[3], 0);
    assert_eq!(back.get_pixel(0, 1).0, [0, 0, 255, 255]);
    assert!(load(b"GIF89a\x01\x00").is_err());
}

#[test]
fn an_svg_previews_at_the_asked_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("icon.svg");
    std::fs::write(&path, "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 20'><rect width='40' height='20' fill='red'/></svg>")
        .unwrap();
    let picture = open_preview(&path, 64).unwrap();
    assert_eq!((picture.width(), picture.height()), (64, 32));
    assert_eq!(picture.to_rgba8().get_pixel(10, 10).0, [255, 0, 0, 255]);
}

#[test]
fn an_exported_picture_in_another_profile_comes_back_as_srgb() {
    let px: Vec<u8> = (0..16u32).flat_map(|i| [(i * 16) as u8, 255 - (i * 16) as u8, 60, 255]).collect();
    let tags = crate::modules::PictureTags::default();
    for deep in [false, true] {
        let png = png_in(4, 4, &px, tags, Space::DisplayP3, deep).unwrap();
        assert!(embedded_icc(&png).is_some());
        let (w, h, back, from) = decode_rgba_managed(&png).unwrap();
        assert_eq!((w, h), (4, 4));
        assert_eq!(from.as_deref(), Some("Display P3"));
        let worst = back.iter().zip(&px).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
        // 8 bits in a wider space has coarser steps: a saturated green's near-zero red comes back a few levels off.
        assert!(worst <= if deep { 1 } else { 6 }, "deep {deep}: off by {worst}");
    }
    let tif = tiff(4, 4, &px, Space::AdobeRgb, true, 72).unwrap();
    let (_, _, back, from) = decode_rgba_managed(&tif).unwrap();
    assert_eq!(from.as_deref(), Some("Adobe RGB (1998)"));
    assert!(back.iter().zip(&px).all(|(a, b)| (*a as i32 - *b as i32).abs() <= 1));
    for b in [jpeg(4, 4, &px, 95, 72, Space::Rec2020).unwrap(), webp(4, 4, &px, Space::Rec2020).unwrap()] {
        assert_eq!(decode_rgba_managed(&b).unwrap().3.as_deref(), Some("Rec. 2020"));
    }
}

#[test]
fn an_srgb_picture_is_not_converted_and_gets_no_profile() {
    let px = vec![10u8, 20, 30, 255];
    let png = png_tagged(1, 1, &px, Default::default()).unwrap();
    assert!(embedded_icc(&png).is_none());
    assert_eq!(decode_rgba_managed(&png).unwrap(), (1, 1, px, None));
}

#[test]
fn written_tags_read_back() {
    use crate::modules::PictureTags;
    let px = vec![120u8; 4 * 4 * 4];
    let data = PictureTags { dpi: 300, linear: true };
    assert_eq!(picture_tags(&png_tagged(4, 4, &px, data).unwrap()), Some(data), "PNG keeps print size and linear data");
    let colour = PictureTags { dpi: 150, linear: false };
    assert_eq!(picture_tags(&png_tagged(4, 4, &px, colour).unwrap()), Some(colour), "sRGB colours are not data");
    assert_eq!(picture_tags(&jpeg(4, 4, &px, 90, 240, Space::Srgb).unwrap()).map(|t| t.dpi), Some(240), "JPEG density");
    for deep in [false, true] {
        assert_eq!(picture_tags(&tiff(4, 4, &px, Space::Srgb, deep, 600).unwrap()).map(|t| t.dpi), Some(600), "TIFF resolution");
    }
    assert_eq!(picture_tags(b"not a picture"), None);
}

#[test]
fn a_photo_taken_sideways_is_turned_upright() {
    let mut jpg = Vec::new();
    let wide = image::RgbImage::from_fn(16, 8, |x, _| if x < 8 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 100).encode_image(&wide).unwrap();
    // An EXIF block that only says "turn a quarter to the right", after the start marker.
    let exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let mut block = vec![0xFF, 0xE1];
    block.extend(((exif.len() + 2) as u16).to_be_bytes());
    block.extend_from_slice(exif);
    jpg.splice(2..2, block);
    let px = load(&jpg).unwrap().to_rgb8();
    assert_eq!(px.dimensions(), (8, 16));
    assert_eq!(size_of(&jpg), Some((8, 16)));
    assert!(px.get_pixel(4, 2).0[0] > 200 && px.get_pixel(4, 13).0[2] > 200);
}

#[test]
fn the_size_of_a_picture_is_read_without_its_pixels() {
    let whole = png(3, 2, &[9; 24], image::ExtendedColorType::Rgba8).unwrap();
    assert_eq!(size_of(&whole), Some((3, 2)));
    assert_eq!(size_of(&whole[..whole.len() - 20]), Some((3, 2)), "the pixels are damaged, the size is not");
    assert_eq!(size_of(b"not a picture"), None);
    assert_eq!(size_of(b"GIF89a\x05\0\x04\0"), Some((5, 4)));
}

#[test]
fn an_indexed_png_keeps_the_palette_in_its_order() {
    let slots = [[255, 0, 0], [0, 0, 0], [0, 0, 255]];
    let rgba = [[0, 0, 255, 255], [255, 0, 0, 255], [9, 9, 9, 0], [255, 0, 0, 128]].concat();
    let file = png_indexed(4, 1, &rgba, &slots, Default::default()).unwrap();
    let reader = png::Decoder::new(std::io::Cursor::new(&file)).read_info().unwrap();
    assert_eq!(reader.info().color_type, png::ColorType::Indexed);
    assert_eq!(reader.info().palette.as_ref().unwrap()[..9], slots.concat(), "slots nothing is painted in have their place too");
    let (_, _, back) = decode_rgba(&file).unwrap();
    assert_eq!((&back[..8], back[11], &back[12..]), (&rgba[..8], 0, &rgba[12..]));
    let many: Vec<u8> = (0..300u32).flat_map(|n| [n as u8, (n >> 8) as u8, 0, 255]).collect();
    assert!(png_indexed(300, 1, &many, &slots, Default::default()).is_err());
}
