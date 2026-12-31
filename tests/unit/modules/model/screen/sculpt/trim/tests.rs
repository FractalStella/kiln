use super::*;

#[test]
fn the_cut_reaches_from_before_the_mesh_to_behind_it_but_not_behind_the_eye() {
    let bounds = (Vec3::NEG_ONE, Vec3::ONE);
    let from = |z: f32| vec![(Vec3::new(0.0, 0.0, z), Vec3::NEG_Z), (Vec3::new(0.0, 0.0, z), Vec3::new(0.5, 0.0, -1.0).normalize())];
    let (near, far) = caps(&from(10.0), Vec3::NEG_Z, Mat4::IDENTITY, bounds).unwrap();
    assert!(near.iter().all(|p| (p.z - 1.2).abs() < 1e-4) && far.iter().all(|p| (p.z + 1.2).abs() < 1e-4));
    // Wider the further away it is.
    assert!((far[1].x - 5.6).abs() < 1e-3);
    let (near, _) = caps(&from(0.5), Vec3::NEG_Z, Mat4::IDENTITY, bounds).unwrap();
    assert!((near[0].z - 0.5).abs() < 1e-4);
    assert!(caps(&from(-5.0), Vec3::NEG_Z, Mat4::IDENTITY, bounds).is_none());
}
