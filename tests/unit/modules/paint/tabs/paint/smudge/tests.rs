use super::*;

/// A 16 × 16 picture: black on the left half, white on the right.
fn halves() -> PixBuf {
    let mut px = Vec::with_capacity(16 * 16 * 4);
    for _y in 0..16 {
        for x in 0..16 {
            let v = if x < 8 { 0 } else { 255 };
            px.extend_from_slice(&[v, v, v, 255]);
        }
    }
    PixBuf::new(16, 16, px)
}

#[test]
fn blur_softens_an_edge() {
    let mut buf = halves();
    buf.begin();
    let mut s = Smear::new(&mut buf, Kind::Blur, (8.0, 8.0), 6.0, 1.0, None);
    s.move_to(&mut buf, (8.0, 9.0), None);
    let (left, right) = (buf.get(7, 8)[0], buf.get(8, 8)[0]);
    assert!(left > 0 && right < 255, "the edge should be grey now: {left} {right}");
    assert_eq!(buf.get(0, 0)[0], 0, "far away is untouched");
}

#[test]
fn smudge_drags_colour_along_the_stroke() {
    let mut buf = halves();
    buf.begin();
    let mut s = Smear::new(&mut buf, Kind::Smudge, (3.0, 8.0), 6.0, 1.0, None);
    s.move_to(&mut buf, (11.0, 8.0), None);
    assert!(buf.get(11, 8)[0] < 255, "black was carried into the white side");
}

#[test]
fn a_selection_keeps_the_stroke_inside() {
    let mut buf = halves();
    buf.begin();
    let inside = Rect::new(0, 0, 8, 16);
    let mut s = Smear::new(&mut buf, Kind::Blur, (8.0, 8.0), 6.0, 1.0, Some(inside));
    s.move_to(&mut buf, (8.0, 9.0), Some(inside));
    assert_eq!(buf.get(8, 8)[0], 255, "outside the selection stays as it was");
}
