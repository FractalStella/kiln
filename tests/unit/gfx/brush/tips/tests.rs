use super::*;

fn rgba_png(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let px: Vec<u8> = (0..w * h).flat_map(|i| f(i % w, i / w)).collect();
    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap()
}

#[test]
fn a_big_mask_is_shrunk_to_the_limit_and_keeps_its_shape() {
    let m = Mask { w: 1000, h: 500, a: vec![200; 500_000] };
    let s = m.shrunk(250);
    assert_eq!((s.w, s.h), (250, 125));
    assert!(s.a.iter().all(|v| *v == 200));
}

#[test]
fn a_small_mask_is_left_alone() {
    let m = Mask { w: 8, h: 4, a: vec![9; 32] };
    assert_eq!(m.shrunk(256), m);
}

#[test]
fn an_opaque_picture_paints_where_it_is_dark() {
    let file = rgba_png(4, 4, |x, _| if x < 2 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
    let tip = Mask::from_png(&import_tip(&file).unwrap()).unwrap();
    assert!(tip.a[0] > 240 && tip.a[3] < 15);
}

#[test]
fn a_transparent_picture_paints_where_it_has_alpha() {
    let file = rgba_png(4, 4, |x, _| if x < 2 { [255, 255, 255, 255] } else { [255, 255, 255, 0] });
    let tip = Mask::from_png(&import_tip(&file).unwrap()).unwrap();
    assert!(tip.a[0] > 240 && tip.a[3] < 15);
}

#[test]
fn an_unreadable_file_is_refused() {
    assert!(import_tip(b"not a picture").is_none());
}

#[test]
fn a_large_import_is_stored_small() {
    let file = rgba_png(600, 300, |_, _| [0, 0, 0, 255]);
    let tip = Mask::from_png(&import_tip(&file).unwrap()).unwrap();
    assert_eq!((tip.w, tip.h), (256, 128));
}
