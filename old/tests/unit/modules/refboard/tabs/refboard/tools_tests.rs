use super::*;

#[test]
fn a_drawing_keeps_its_lines_in_its_box_and_only_they_are_picked() {
    let ring = [pos2(10.0, 10.0), pos2(110.0, 10.0), pos2(110.0, 60.0), pos2(10.0, 60.0), pos2(10.0, 10.0)];
    let mut it = Item::drawn(1, &ring, false).unwrap();
    assert_eq!(it.rect(), Rect::from_min_max(pos2(10.0, 10.0), pos2(110.0, 60.0)));
    assert!(it.hit(pos2(60.0, 11.0), 3.0));
    assert!(!it.hit(pos2(60.0, 35.0), 3.0), "what it circles can still be picked");
    it.resize(200.0, false);
    assert_eq!(it.size(), vec2(200.0, 100.0));
    assert_eq!(it.strokes()[0], [pos2(0.0, 0.0), pos2(200.0, 0.0)]);
    assert!(Item::drawn(2, &ring[..1], false).is_none());
}

#[test]
fn an_arrow_has_a_head() {
    let it = Item::drawn(1, &[pos2(0.0, 0.0), pos2(100.0, 0.0)], true).unwrap();
    assert_eq!(it.strokes().len(), 3);
    assert_eq!(it.strokes()[1][1], pos2(100.0, 0.0));
}

#[test]
fn flipping_mirrors_what_is_seen_however_it_is_turned() {
    let mut it = Item { w: 4, h: 2, turn: 1, ..Item::default() };
    let before = it.uvs();
    it.mirror(false);
    assert_eq!(it.uvs(), [before[1], before[0], before[3], before[2]]);
    it.mirror(false);
    it.mirror(true);
    assert_eq!(it.uvs(), [before[3], before[2], before[1], before[0]]);
}

#[test]
fn grey_and_contrast_change_the_pixels_and_keep_the_alpha() {
    let px = [200, 100, 50, 77];
    assert_eq!(adjusted(&px, false, 0.0).as_ref(), px);
    assert_eq!(adjusted(&px, true, 0.0).as_ref(), [128, 128, 128, 77]);
    assert_eq!(adjusted(&px, false, 100.0).as_ref(), [255, 72, 0, 77]);
}

#[test]
fn the_export_holds_the_picture_at_its_own_pixels() {
    use super::super::export::{Detail, area, pixels, render, scale, wrap};
    let px: Vec<u8> = (0..8u8).flat_map(|i| [i * 30, 0, 0, 255]).collect();
    let png = crate::imgfmt::png(4, 2, &px, image::ExtendedColorType::Rgba8).unwrap();
    let file = Some(super::super::pictures::Packed::new(png));
    let items = [Item { id: 1, w: 4, h: 2, scale: 0.5, file, ..Item::default() }];
    let a = area(&items, 0.0).unwrap();
    let k = scale(&items, a, Detail::Full);
    assert_eq!(pixels(a, k), (4, 2));
    assert_eq!(render(&items, a, k, None, |_| ()), (4, 2, px));
    assert_eq!(wrap("red scarf\nx", 5.0, |s| s.chars().count() as f32), ["red", "scarf", "x"]);
}

#[test]
fn an_exported_line_is_whole_and_crossings_are_no_darker() {
    use super::super::export::render;
    let cross = [pos2(10.0, 50.0), pos2(90.0, 50.0), pos2(50.0, 10.0), pos2(50.0, 90.0)];
    let it = Item { opacity: 0.5, ..Item::drawn(1, &cross, false).unwrap() };
    let (w, _, px) = render(&[it], Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)), 1.0, None, |_| ());
    let alpha = |x: u32, y: u32| px[((y * w + x) * 4 + 3) as usize];
    assert_eq!(alpha(30, 50), 128);
    assert_eq!(alpha(50, 50), 128);
    assert_eq!(alpha(15, 15), 0);
}
