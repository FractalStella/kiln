use super::{
    super::tests::{cube, grid},
    *,
};
use glam::vec2;

fn close(outline: &[Vec2], at: Vec2) {
    let parts = shares(outline, at);
    let back: Vec2 = outline.iter().zip(&parts).map(|(c, p)| *c * *p).sum();
    assert!((parts.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{parts:?}");
    assert!((back - at).length() < 1e-3, "{at} came back as {back} from {parts:?}");
}
#[test]
fn the_corners_mixed_by_their_shares_give_the_place() {
    let square = [vec2(0.0, 0.0), vec2(2.0, 0.0), vec2(2.0, 1.0), vec2(0.0, 1.0)];
    let hollow = [vec2(0.0, 0.0), vec2(3.0, 0.0), vec2(3.0, 3.0), vec2(1.5, 0.5), vec2(0.0, 3.0)];
    for outline in [&square[..], &hollow[..]] {
        for x in -4..12i8 {
            for y in -4..12i8 {
                close(outline, vec2(f32::from(x), f32::from(y)) * 0.27);
            }
        }
        outline.iter().for_each(|c| close(outline, *c));
    }
    assert_eq!(shares(&square, vec2(2.0, 1.0)), [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(shares(&square, vec2(0.5, 0.0)), [0.75, 0.25, 0.0, 0.0]);
    close(&square.map(|c| c * 1e-4 + 5.0), vec2(5.0001, 5.00005));
}
#[test]
fn a_shape_without_area_still_gives_an_answer() {
    let parts = shares(&[vec2(1.0, 1.0); 3], vec2(4.0, 4.0));
    assert!(parts.iter().all(|p| p.is_finite()));
}
#[test]
fn a_corner_in_a_face_is_a_mix_of_its_corners() {
    let m = grid(1, 1);
    assert_eq!(m.corner_at(0, m.point(0)), Origin::Same(0));
    let Origin::Mix(parts) = m.corner_at(0, m.face_centre(0)) else { panic!("not mixed") };
    assert!(parts.len() == 4 && parts.iter().all(|(_, share)| (share - 0.25).abs() < 1e-5));
    let m = cube();
    let Origin::Mix(parts) = m.corner_at(3, m.face_centre(3)) else { panic!("not mixed") };
    assert!(parts.iter().all(|(c, _)| m.corners(3).contains(&(*c as usize))));
}
