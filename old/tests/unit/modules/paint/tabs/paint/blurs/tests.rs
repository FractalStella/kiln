use super::*;

fn flat(px: [u8; 4]) -> Img {
    Img { w: 16, h: 16, d: (0..256).flat_map(|_| px).collect() }
}

#[test]
fn every_blur_keeps_a_flat_picture_flat() {
    let src = flat([200, 100, 50, 255]);
    let mut a = src.clone();
    lens_blur(&mut a, &Lens { blades: 6, ..Lens::default() });
    let mut b = src.clone();
    motion_blur(&mut b, 30.0, 8.0);
    let mut c = src.clone();
    radial_blur(&mut c, Radial::Zoom, 20.0, [0.5, 0.5]);
    let mut d = src.clone();
    radial_blur(&mut d, Radial::Spin, 20.0, [0.5, 0.5]);
    for img in [a, b, c, d] {
        assert!(img.d.chunks(4).all(|p| p == [200, 100, 50, 255]));
    }
}

#[test]
fn lens_taps_stay_inside_the_opening() {
    for blades in [0, 5] {
        let taps = lens_taps(10.0, blades, 20.0);
        assert!(taps.iter().all(|(x, y)| (x * x + y * y).sqrt() <= 10.0 + 1e-3), "{blades}");
    }
}

#[test]
fn clear_pixels_do_not_darken_the_edge() {
    let mut img = flat([255, 255, 255, 255]);
    img.d.chunks_mut(4).take(16 * 8).for_each(|p| p.copy_from_slice(&[0, 0, 0, 0]));
    motion_blur(&mut img, 90.0, 6.0);
    assert!(img.d.chunks(4).filter(|p| p[3] > 0).all(|p| p[0] == 255));
}
