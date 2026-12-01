use super::*;

#[test]
fn rotations_turn_into_fbx_euler_degrees() {
    let e = euler(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    assert!((e.y - 90.0).abs() < 0.01 && e.x.abs() < 0.01 && e.z.abs() < 0.01);
}
