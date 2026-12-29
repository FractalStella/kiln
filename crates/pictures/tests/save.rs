use image::ExtendedColorType;
use kiln_pictures::open::load;
use kiln_pictures::save::*;

/// 64 x 64 pixels of a gradient, some see-through.
fn gradient() -> Vec<u8> {
    (0..64u8).flat_map(|y| (0..64u8).flat_map(move |x| [x * 4, y * 4, 128, 255 - x])).collect()
}

#[test]
fn every_png_reads_back_the_same() {
    let rgba = gradient();
    let files = [
        png(64, 64, &rgba, ExtendedColorType::Rgba8).unwrap(),
        png_small(64, 64, &rgba).unwrap(),
        png_tagged(64, 64, &rgba, PictureTags::default()).unwrap(),
        png_tagged(64, 64, &rgba, PictureTags { dpi: 300, linear: true }).unwrap(),
    ];
    for file in &files {
        assert_eq!(load(file).unwrap().into_rgba8().as_raw(), &rgba);
    }
    assert!(files[1].len() <= files[0].len(), "the small one is not bigger");
}

#[test]
fn other_kinds_of_pixels_can_be_saved() {
    let grey = png(2, 1, &[0, 200], ExtendedColorType::L8).unwrap();
    assert_eq!(load(&grey).unwrap().into_luma8().as_raw(), &[0, 200]);
}

#[test]
fn a_tagged_png_says_its_print_size_and_what_it_holds() {
    let read = |tags| {
        let file = png_tagged(64, 64, &gradient(), tags).unwrap();
        png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap().info().clone()
    };
    let colours = read(PictureTags { dpi: 300, linear: false });
    assert_eq!(colours.pixel_dims.unwrap().xppu, 11811, "300 pixels per inch");
    assert!(colours.srgb.is_some() && colours.gama_chunk.is_none_or(|gamma| gamma.into_scaled() != 100_000));
    let data = read(PictureTags { dpi: 72, linear: true });
    assert_eq!(data.pixel_dims.unwrap().yppu, 2835);
    assert!(data.srgb.is_none() && data.gama_chunk.unwrap().into_scaled() == 100_000);
}

#[test]
fn pixels_that_do_not_match_the_size_are_an_error() {
    assert!(png_tagged(2, 2, &[0; 4], PictureTags::default()).is_err());
}
