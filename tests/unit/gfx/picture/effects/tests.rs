use super::*;

fn split() -> Img {
    let mut img = Img::new(32, 32);
    for (i, p) in img.d.chunks_mut(4).enumerate() {
        let v = if i % 32 < 16 { 255 } else { 0 };
        p.copy_from_slice(&[v, v, v, 255]);
    }
    img
}

fn px(img: &Img, x: usize, y: usize) -> [u8; 4] {
    img.d[(y * img.w as usize + x) * 4..][..4].try_into().unwrap()
}

#[test]
fn pixelate_blocks_line_up_with_the_canvas() {
    let mut a = split();
    pixelate(&mut a, 5, [0, 0]);
    assert_eq!(px(&a, 17, 3)[0], 51);
    let mut b = split();
    pixelate(&mut b, 4, [0, 0]);
    assert_eq!(px(&b, 14, 3)[0], 255);
    assert_eq!(px(&b, 20, 3)[0], 0);
}

#[test]
fn emboss_is_grey_where_flat_and_dark_or_light_on_an_edge() {
    let mut img = split();
    emboss(&mut img, 0.0, 50.0);
    assert_eq!(px(&img, 3, 8)[0], 128);
    assert_eq!(px(&img, 15, 8)[0], 0);
}

#[test]
fn find_edges_is_white_where_flat_and_dark_on_an_edge() {
    let mut img = split();
    find_edges(&mut img, 50.0);
    assert_eq!(px(&img, 3, 8)[0], 255);
    assert_eq!(px(&img, 15, 8)[0], 0);
}

#[test]
fn vignette_darkens_corners_not_the_centre() {
    let mut img = Img { w: 33, h: 33, d: vec![200; 33 * 33 * 4] };
    vignette(&mut img, 80.0, 60.0);
    assert_eq!(px(&img, 16, 16)[0], 200);
    assert!(px(&img, 0, 0)[0] < 60);
}

#[test]
fn glow_spills_past_a_shape_on_a_clear_layer_and_tiny_images_are_safe() {
    let mut img = Img::new(9, 9);
    img.d[(4 * 9 + 4) * 4..][..4].copy_from_slice(&[255, 255, 255, 255]);
    glow(&mut img, 2.0, 100.0, 50.0);
    assert!(px(&img, 5, 4)[3] > 0);
    for f in [|i: &mut Img| pixelate(i, 4, [3, 1]), |i: &mut Img| emboss(i, 40.0, 50.0), |i: &mut Img| find_edges(i, 50.0)] {
        for (w, h) in [(0, 0), (1, 1)] {
            let mut tiny = Img::new(w, h);
            f(&mut tiny);
        }
    }
}

#[test]
fn paint_smoothing_evens_patches_and_keeps_the_edge() {
    let mut img = split();
    for (i, p) in img.d.chunks_exact_mut(4).enumerate() {
        // A little grain on both sides.
        p[0] = p[0].saturating_add((i % 3) as u8 * 4);
    }
    let before = img.clone();
    smooth(&mut img, 3);
    let steps = |img: &Img, y: usize| (0..31).map(|x| px(img, x, y)[0].abs_diff(px(img, x + 1, y)[0])).collect::<Vec<_>>();
    let (was, now) = (steps(&before, 8), steps(&img, 8));
    assert_eq!(now.iter().filter(|s| **s > 100).count(), 1, "one crisp edge: {now:?}");
    let grain = |s: &[u8]| s.iter().filter(|s| **s < 100).map(|s| u32::from(*s)).sum::<u32>();
    assert!(grain(&now) * 2 < grain(&was), "{now:?}");
}

#[test]
fn despeckle_takes_a_speck_and_keeps_the_edge() {
    let mut img = split();
    let clean = img.clone();
    img.d[(8 * 32 + 4) * 4..][..3].copy_from_slice(&[90, 200, 10]);
    despeckle(&mut img, 1);
    assert_eq!(img.d, clean.d);
}

#[test]
fn rays_and_stars_light_up_what_is_beside_a_bright_spot() {
    let mut dark = Img { w: 65, h: 65, d: [0, 0, 0, 255].repeat(65 * 65) };
    for (x, y) in (31usize..34).flat_map(|x| (31usize..34).map(move |y| (x, y))) {
        dark.d[(y * 65 + x) * 4..][..3].fill(255);
    }
    let mut star = dark.clone();
    star_glints(&mut star, [40.0, 4.0, 0.0, 100.0, 50.0]);
    assert!(px(&star, 42, 32)[0] > 40 && px(&star, 32, 22)[0] > 40, "along both lines");
    assert_eq!(px(&star, 42, 42)[0], 0, "and not between them");
    let mut rays = dark.clone();
    light_rays(&mut rays, [50.0, 100.0, 50.0], [0.0, 50.0]);
    assert!(px(&rays, 38, 32)[0] > 0 && px(&rays, 32, 45)[0] == 0, "away from the left edge");
}
