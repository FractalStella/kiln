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
