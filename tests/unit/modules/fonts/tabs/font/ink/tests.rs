use super::*;

#[test]
fn a_changed_drawing_leaves_the_shared_one_and_is_packed_anew() {
    let mut drawing = Drawing::new(vec![0; CELL * CELL]);
    let (old, png) = (drawing.clone(), drawing.packed().to_vec());
    Drawing::ink_mut(&mut drawing)[5] = 255;
    assert!(old.is_blank() && !drawing.is_blank());
    assert_eq!(old.packed(), png);
    assert_eq!(*Drawing::unpack(drawing.packed()).unwrap(), *drawing);
    assert!(Drawing::unpack(b"no picture").is_none());
    let (a, b) =
        (HashMap::from([('a', old.clone()), ('b', old.clone())]), HashMap::from([('a', old), ('b', drawing.clone()), ('c', drawing)]));
    assert_eq!(changed(&a, &b), ['b', 'c']);
}

#[test]
fn a_pasted_picture_is_ink_where_it_is_dark_or_solid() {
    let dark_right = |x: usize| if x % 1024 < 512 { Color32::WHITE } else { Color32::BLACK };
    let big = from_picture(&egui::ColorImage::new([1024, 512], (0..1024 * 512).map(dark_right).collect()));
    let at = |ink: &[u8], x: usize, y: usize| ink[y * CELL + x];
    assert_eq!((at(&big, 100, 256), at(&big, 400, 256), at(&big, 400, 20)), (0, 255, 0));
    let white = |i: usize| if i < 50 { Color32::TRANSPARENT } else { Color32::WHITE };
    let small = from_picture(&egui::ColorImage::new([10, 10], (0..100).map(white).collect()));
    assert_eq!((at(&small, 256, 252), at(&small, 256, 259)), (0, 255));
    assert!(from_picture(&egui::ColorImage::new([0, 0], vec![])).iter().all(|v| *v == 0));
}
