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
        assert!(doc.skins().next().unwrap().joints().count() >= 20, "jaw, eyes, toes and hair bones join the 17");
        assert!(doc.nodes().any(|n| n.name() == Some("Jaw")) && doc.nodes().any(|n| n.name() == Some("Hair1")));
        assert!(doc.nodes().any(|n| n.name() == Some("Collider")));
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
        assert!(txt.contains("\"jaw\"") && txt.contains("\"leftEye\"") && txt.contains("lookAt") && txt.contains("firstPerson"));
        assert!(txt.contains("targetNames") && txt.contains("\"aa\"") && txt.contains("morphTargetBinds"));
        assert!(txt.contains("VRMC_springBone") && txt.contains("allowRedistribution") && txt.contains("OMI_physics_shape"));
    }
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
#[cfg(feature = "m-engine")]
fn e2e_an_exported_character_is_retargeted_by_the_engine() {
    let Some(engine) = crate::platform::engine::binary() else { return };
    let p = crate::modules::model::tabs::pose::Prop { kind: 0, figure: 1, ..Default::default() };
    assert!(crate::modules::model::tabs::pose::body_of(&p).is_some(), "the built-in figures load in tests");
    let root = std::env::temp_dir().join(format!("kiln-retarget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("game.kgame"), "config_version=5\n").unwrap();
    let glb = root.join("hero.glb");
    std::fs::write(&glb, super::build(&p, false, "Hero").unwrap()).unwrap();
    assert!(super::godot_companions(&glb).unwrap());
    crate::modules::forge::tabs::forge::host::import_project(&engine, &root, true, &crate::modules::working("Import")).unwrap();
    std::fs::write(
        root.join("look.gd"),
        "extends SceneTree\nfunc _initialize():\n\tvar n = load(\"res://hero.glb\").instantiate()\n\tfor s in n.find_children(\"*\", \"Skeleton3D\", true, false):\n\t\tprint(\"SKELETON \", n.get_path_to(s))\n\tquit()\n",
    )
    .unwrap();
    let out = crate::quiet_command::quiet_command(&engine)
        .args(["--headless", "--path"])
        .arg(&root)
        .args(["--script", "res://look.gd"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(text.contains("SKELETON") && text.contains("GeneralSkeleton"), "{text}");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_skin_picture_is_wrapped_on_the_body_and_exported_as_a_texture() {
    let dir = std::env::temp_dir().join(format!("kiln-skin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("paint.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 200, 30, 255])).save(&file).unwrap();
    let mut p = crate::modules::model::tabs::pose::Prop { kind: 0, figure: 1, ..Default::default() };
    assert!(crate::modules::model::tabs::pose::body_of(&p).is_some(), "the built-in figures load in tests");
    p.look.skin_image = file.display().to_string();
    let bytes = super::build(&p, false, "Painted").unwrap();
    let read = gltf::Gltf::from_slice(&bytes).unwrap();
    let body = read.document.meshes().next().unwrap().primitives().next().unwrap();
    assert!(body.material().pbr_metallic_roughness().base_color_texture().is_some());
    assert!(body.get(&gltf::Semantic::TexCoords(0)).is_some());
    assert_eq!(read.document.images().count(), 1);
    let blob = read.blob.as_ref().expect("binary chunk");
    assert!(read.document.views().all(|v| v.offset() + v.length() <= blob.len()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_kiln_character_turns_into_fbx_with_skin_and_animation() {
    let p = figure_prop(1, 0.0, 0.0);
    let keys = vec![(0.0, vec![[0.0f32; 3]; 17]), (1.0, vec![[0.0, 30.0, 0.0]; 17])];
    let glb = build_clip(&p, false, "Hero", "wave", &keys).expect("glb");
    let fbx = crate::export::fbx::from_glb(&glb).expect("fbx");
    assert!(fbx.starts_with("; FBX 7.4.0 project file"));
    for needle in [
        "\"Model::Hips\", \"LimbNode\"",
        "\"Geometry::",
        "\"Deformer::Skin\"",
        "\"Cluster\"",
        "BindPose",
        "AnimStack::wave",
        "KeyTime",
        "C: \"OP\"",
    ] {
        assert!(fbx.contains(needle), "missing {needle}");
    }
    assert_eq!(fbx.matches('{').count(), fbx.matches('}').count());
}
