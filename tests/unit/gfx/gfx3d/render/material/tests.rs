use super::*;
use std::sync::Arc;
fn tex(w: u32, h: u32, v: u8) -> SharedTex {
    SharedTex {
        id: 1,
        name: "t".into(),
        w,
        h,
        rgba: Arc::new((0..w * h).flat_map(|_| [v, v, v, 255]).collect()),
        rev: 1,
        tags: Default::default(),
    }
}
#[test]
fn maps_pack_into_one_picture_with_safe_gaps() {
    let (r, m) = (tex(2, 2, 40), tex(4, 4, 200));
    let (w, h, px) = pack_maps([Some(&r), Some(&m), None, None]).unwrap();
    assert_eq!((w, h), (4, 4));
    assert_eq!(&px[..4], &[255, 40, 200, 128]);
    assert!(pack_maps([None; 4]).is_none());
}
#[test]
fn light_from_above_is_brightest_on_surfaces_facing_up() {
    let mut px = vec![0u8; 64 * 32 * 4];
    for y in 0..32 {
        for x in 0..64 {
            let i = (y * 64 + x) * 4;
            let v = if y < 16 { 255 } else { 0 };
            px[i..i + 4].copy_from_slice(&[v, v, v, 255]);
        }
    }
    let sh = harmonics(64, 32, &px, 1.0);
    let at = |d: Vec3| (0..9).map(|j| sh[j][0] * basis(d)[j]).sum::<f32>();
    assert!(at(Vec3::Y) > 0.9 && at(-Vec3::Y) < 0.1, "{} {}", at(Vec3::Y), at(-Vec3::Y));
}
#[test]
fn the_checker_fills_its_picture() {
    assert_eq!(checker_pixels(64).len(), 64 * 64 * 4);
}
