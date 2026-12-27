use super::*;
use std::sync::Arc;
fn tex(w: u32, h: u32, v: u8) -> crate::modules::SharedTex {
    crate::modules::SharedTex {
        id: 1,
        name: "t".into(),
        w,
        h,
        rgba: Arc::new((0..w * h).flat_map(|_| [v, v, v, 255]).collect()),
        rev: 1,
        tags: Default::default(),
    }
}
#[test]
fn maps_pack_into_one_picture_with_safe_gaps() {
    let (r, m) = (tex(2, 2, 40), tex(4, 4, 200));
    let (w, h, px) = pack_maps([Some(&r), Some(&m), None, None]).unwrap();
    assert_eq!((w, h), (4, 4));
    assert_eq!(&px[..4], &[255, 40, 200, 128]);
    assert!(pack_maps([None; 4]).is_none());
}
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
fn light_from_above_is_brightest_on_surfaces_facing_up() {
    let mut px = vec![0u8; 64 * 32 * 4];
    for y in 0..32 {
        for x in 0..64 {
            let i = (y * 64 + x) * 4;
            let v = if y < 16 { 255 } else { 0 };
            px[i..i + 4].copy_from_slice(&[v, v, v, 255]);
        }
    }
    let sh = harmonics(64, 32, &px, 1.0);
    let at = |d: Vec3| (0..9).map(|j| sh[j][0] * basis(d)[j]).sum::<f32>();
    assert!(at(Vec3::Y) > 0.9 && at(-Vec3::Y) < 0.1, "{} {}", at(Vec3::Y), at(-Vec3::Y));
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
