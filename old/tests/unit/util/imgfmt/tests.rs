use super::*;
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
