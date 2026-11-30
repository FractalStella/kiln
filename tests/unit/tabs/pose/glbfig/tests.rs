use super::*;
#[test]
fn exports_a_valid_skinned_glb_and_vrm() {
    for fig in [1u8, 2, 3] {
        let mut p = figure_prop(fig, 0.0, 0.0);
        p.look.hair_style = 4;
        p.look.eyes_on = true;
        p.look.top = 3;
        p.look.bottom = 3;
        p.look.shoes = 2;
        let g = build(&p, true, "Test").expect("export");
        let gl = gltf::Gltf::from_slice(&g).expect("the exported glb must load again");
        let blob = gl.blob.clone().expect("bin chunk");
        let doc = gl.document;
        assert_eq!(doc.skins().count(), 1);
        assert_eq!(doc.skins().next().unwrap().joints().count(), 17);
        let prims: usize = doc.meshes().map(|m| m.primitives().count()).sum();
        assert!(prims >= 6, "figure {fig}: {prims} primitives");
        let mut verts = 0;
        for m in doc.meshes() {
            for pr in m.primitives() {
                let r = pr.reader(|_| Some(&blob[..]));
                verts += r.read_positions().map(|p| p.count()).unwrap_or(0);
                assert!(r.read_joints(0).is_some() && r.read_weights(0).is_some());
            }
        }
        assert!(verts > 2000, "{verts}");
        let txt = std::str::from_utf8(&g[20..20 + u32::from_le_bytes(g[12..16].try_into().unwrap()) as usize]).unwrap();
        assert!(txt.contains("VRMC_vrm") && txt.contains("\"leftUpperArm\"") && txt.contains("\"rightFoot\""));
    }
}
