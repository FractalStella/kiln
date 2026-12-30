use super::*;
#[test]
fn a_material_keeps_its_maps_where_engines_look_and_coat_reaches_them() {
    let mut m = Material::new(1, "m", None);
    m.roughness = 0.3;
    m.set_map(MapKind::Roughness, Some(7));
    assert_eq!((m.map(MapKind::Roughness), m.roughness), (Some(7), 1.0));
    m.set_map(MapKind::Occlusion, Some(8));
    assert!(m.engine.contains_key("BaseMaterial3D.ao_enabled"));
    m.set_map(MapKind::Occlusion, None);
    assert!(!m.engine.contains_key("BaseMaterial3D.ao_enabled"));
    m.set_coat(Coat { clearcoat: 0.8, transmission: 0.5, ..Default::default() });
    assert!(m.engine.contains_key("BaseMaterial3D.clearcoat"));
    m.set_coat(Coat::default());
    assert!(m.engine.is_empty());
}
#[test]
fn a_radiance_picture_reads_flat_and_run_length_rows() {
    let mut flat = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n".to_vec();
    flat.extend_from_slice(&[128, 64, 32, 129, 0, 0, 0, 0]);
    let (w, h, p) = read_hdr(&flat).unwrap();
    assert_eq!((w, h), (2, 1));
    assert!((p[0][0] - 1.0).abs() < 1e-4 && (p[0][1] - 0.5).abs() < 1e-4 && p[1] == [0.0; 3]);
    let mut runs = b"#?RADIANCE\n\n-Y 1 +X 8\n".to_vec();
    runs.extend_from_slice(&[2, 2, 0, 8]);
    for v in [128u8, 64, 32, 129] {
        runs.extend_from_slice(&[136, v]);
    }
    let (_, _, p) = read_hdr(&runs).unwrap();
    assert_eq!(p.len(), 8);
    assert!((p[7][2] - 0.25).abs() < 1e-4);
    assert_eq!(expose(&p).len(), 32);
    assert!(read_hdr(b"junk\n").is_err());
    assert!(read_hdr(&runs[..runs.len() - 3]).is_err());
}
