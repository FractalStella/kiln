use super::*;

#[test]
fn a_lasso_keeps_every_stroke_inside_its_outline() {
    let shape = Shape::from_outline(&[(0.0, 0.0), (8.0, 0.0), (0.0, 8.0)], 8, 8).unwrap();
    assert!(shape.holds(1, 1) && !shape.holds(6, 6));
    let mut buf = PixBuf::new(8, 8, vec![0; 8 * 8 * 4]);
    buf.guard = Some(shape);
    buf.begin();
    for y in 0..8 {
        for x in 0..8 {
            buf.put(x, y, [255, 0, 0, 255]);
        }
    }
    assert!(buf.end());
    assert_eq!(buf.get(1, 1), [255, 0, 0, 255]);
    assert_eq!(buf.get(6, 6), [0; 4]);
    assert!(Shape::from_outline(&[(1.0, 1.0), (2.0, 2.0)], 8, 8).is_none());
}

#[test]
fn turning_and_scaling_a_cut_out_moves_the_right_pixels() {
    let mut d = vec![0u8; 4 * 2 * 4];
    d[..4].copy_from_slice(&[9, 8, 7, 255]);
    let image = Img { w: 4, h: 2, d };
    let turned = transform(&image, 90.0, 1.0, 1.0, false);
    assert_eq!((turned.w, turned.h), (2, 4));
    assert_eq!(&turned.d[4..8], &[9, 8, 7, 255]);
    let doubled = transform(&image, 0.0, 2.0, 2.0, false);
    assert_eq!((doubled.w, doubled.h), (8, 4));
    assert_eq!(&doubled.d[..4], &[9, 8, 7, 255]);
    assert_eq!(&doubled.d[(8 + 1) * 4..(8 + 1) * 4 + 4], &[9, 8, 7, 255]);
    let same = transform(&image, 0.0, 1.0, 1.0, true);
    assert_eq!(same.d, image.d);
}

#[test]
fn typed_text_becomes_pixels() {
    let image = text("Hi", 24.0, [10, 20, 30, 255], true).unwrap();
    assert!(image.w > 12 && image.h >= 24);
    assert!(image.d.chunks(4).filter(|p| p[3] > 200).count() > 20);
    assert!(text("   ", 24.0, [0, 0, 0, 255], true).is_none());
}
