use super::*;
use crate::gfx::gfx3d::mesh::shapes::Shape;
use glam::{Mat4, Vec3};

fn two_cubes() -> Mesh {
    let cube = Shape::Cube { size: 1.0 }.mesh();
    Mesh::joined(&[(&cube, Mat4::IDENTITY), (&cube, Mat4::from_translation(Vec3::X * 3.0))], |_, slot| slot)
}

#[test]
fn each_loose_part_gets_a_set_and_one_can_show_alone() {
    let mut mesh = two_cubes();
    assert_eq!((mesh.face_set(0), mesh.next_face_set()), (0, 1));
    mesh.sets_from_parts();
    assert_eq!((mesh.face_set(0), mesh.face_set(11), mesh.next_face_set()), (1, 2, 3));
    mesh.show_only_set(2);
    let hidden = mesh.hidden_faces().unwrap();
    assert!(hidden[..6].iter().all(|h| *h) && !hidden[6..].contains(&true));
    mesh.clear_sets();
    assert_eq!(mesh.face_set(11), 0);
}
#[test]
fn the_mask_makes_a_set_and_a_set_makes_a_mask() {
    let mut mesh = two_cubes();
    assert!(!mesh.set_from_mask());
    mesh.layer_mut(MASK, "")[..8].fill(1.0);
    assert!(mesh.set_from_mask());
    assert_eq!((mesh.face_set(5), mesh.face_set(6)), (1, 0));
    mesh.mask_all_but_set(1);
    let mask = mesh.layer(MASK, "").unwrap();
    assert_eq!((mask[0], mask[8]), (0.0, 1.0));
}
