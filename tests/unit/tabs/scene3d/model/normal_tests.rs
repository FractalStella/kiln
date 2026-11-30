use super::*;
#[test]
fn flat_height_points_straight_out_and_slopes_lean_away() {
    let flat = normal_from_height(4, 4, &[100u8; 64], 2.0);
    assert!(flat.chunks(4).all(|p| p == [128, 128, 255, 255]));
    let ramp: Vec<u8> = (0..16 * 16)
        .flat_map(|i| {
            let v = ((i % 16) * 16) as u8;
            [v, v, v, 255]
        })
        .collect();
    let out = normal_from_height(16, 16, &ramp, 4.0);
    let at = |x: usize, y: usize| &out[(y * 16 + x) * 4..(y * 16 + x) * 4 + 3];
    assert!(at(8, 8)[0] < 110 && at(8, 8)[1] == 128, "rising to the right leans left: {:?}", at(8, 8));
    let down: Vec<u8> = (0..16 * 16)
        .flat_map(|i| {
            let v = ((i / 16) * 16) as u8;
            [v, v, v, 255]
        })
        .collect();
    assert!(
        normal_from_height(16, 16, &down, 4.0)[(8 * 16 + 8) * 4 + 1] > 146,
        "rising towards the bottom of the picture leans up in the map"
    );
}
#[test]
fn a_normal_map_is_kept_where_both_engines_look() {
    let mut m = Material::new(1, "m", None);
    assert_eq!((m.normal_map(), m.normal_strength()), (None, 1.0));
    m.set_normal_map(Some(7));
    m.set_normal_strength(0.5);
    assert_eq!((m.normal_map(), m.normal_strength()), (Some(7), 0.5));
    assert_eq!(m.links.get("Material._BumpMap").map(String::as_str), Some("7"));
    assert!(m.engine.contains_key("BaseMaterial3D.normal_enabled"));
    m.set_normal_map(None);
    assert!(m.links.is_empty() && m.engine.is_empty());
}
