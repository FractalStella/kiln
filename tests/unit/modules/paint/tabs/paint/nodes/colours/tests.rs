use super::*;

fn row(colours: &[[u8; 3]]) -> Img {
    Img { w: colours.len() as i32, h: 1, d: colours.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect() }
}
fn colours(img: &Img) -> Vec<[u8; 3]> {
    img.d.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
}

#[test]
fn recolour_keeps_the_nearest_colour_and_clear_pixels_clear() {
    let palette = [[255, 0, 0], [0, 0, 0], [255, 255, 255]];
    let mut img = Img { w: 2, h: 1, d: vec![230, 20, 10, 255, 20, 20, 20, 0] };
    recolour(&mut img, &palette, Way::Nearest);
    assert_eq!((&img.d[..4], img.d[7]), (&[255, 0, 0, 255][..], 0));
    img.d = vec![250, 250, 250, 255, 5, 5, 5, 255];
    recolour(&mut img, &palette, Way::ByLight);
    assert_eq!(img.d, [255, 255, 255, 255, 0, 0, 0, 255]);
}

#[test]
fn colours_swap_in_order_and_keep_their_shades() {
    let red = [200, 40, 40];
    let mut all = vec![red; 60];
    all.extend([[30, 30, 160]; 30]);
    all.extend([[204, 44, 44]; 2]);
    let mut img = row(&all);
    recolour(&mut img, &[[20, 160, 60], [240, 220, 20]], Way::InOrder);
    let got = colours(&img);
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3);
    assert!(near(got[0], [20, 160, 60]) && near(got[70], [240, 220, 20]), "{:?} {:?}", got[0], got[70]);
    assert_eq!(got[91][0] - got[0][0], 4, "a lighter red is a lighter green");
}

#[test]
fn a_mood_moves_the_light_and_the_colour_of_a_picture() {
    let day = row(&[[120, 160, 220], [200, 220, 240], [90, 140, 90], [240, 240, 230]]);
    let night = row(&[[10, 16, 50], [30, 40, 90], [5, 8, 20], [50, 60, 120]]);
    let mut img = day.clone();
    mood(&mut img, &night);
    let (got, want) = (Mood::of_picture(&img), Mood::of_picture(&night));
    assert!((0..3).all(|k| (got.mean[k] - want.mean[k]).abs() < 0.03), "{got:?} {want:?}");
    let mut same = day.clone();
    mood(&mut same, &day);
    assert!(same.d.iter().zip(&day.d).all(|(a, b)| a.abs_diff(*b) <= 1), "its own mood changes nothing");
}

#[test]
fn an_indexed_picture_has_only_the_palette_and_dither_mixes_it() {
    let palette = [[0, 0, 0], [255, 255, 255]];
    let grey = || Img { w: 16, h: 16, d: [128, 128, 128, 255].repeat(256) };
    let mut plain = grey();
    index(&mut plain, &Slots::of(&palette), 0.0);
    assert!(colours(&plain).windows(2).all(|p| p[0] == p[1]));
    let mut mixed = grey();
    index(&mut mixed, &Slots::of(&palette), 1.0);
    let light = colours(&mixed).iter().filter(|c| **c == palette[1]).count();
    assert!((96..=160).contains(&light), "{light} of 256");
    assert!(colours(&mixed).iter().all(|c| palette.contains(c)));
}

#[test]
fn every_pixel_goes_to_one_ink() {
    let img = row(&[[250, 10, 10], [10, 10, 240], [240, 30, 0]]);
    let masks = split(&img, &[[255, 0, 0], [0, 0, 255]]);
    assert_eq!((&**masks[0].d, &**masks[1].d), (&[255, 0, 255][..], &[0, 255, 0][..]));
}

#[test]
fn the_mood_of_an_empty_picture_changes_nothing() {
    let mut img = Img { w: 2, h: 1, d: vec![200, 90, 30, 255, 20, 60, 90, 255] };
    let was = img.d.clone();
    mood(&mut img, &Img::new(4, 4));
    assert_eq!(img.d, was);
}
