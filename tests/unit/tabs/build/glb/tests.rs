use super::*;
#[test]
fn a_bundle_written_in_the_background_lands_on_disk() {
    let mut s = BuildScene::default();
    s.name = "bg".into();
    s.add_mesh_object("Box", make_box(1.0, 1.0, 1.0));
    let dir = std::env::temp_dir().join(format!("kiln-bg-bundle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (copy, target) = (s.clone(), dir.clone());
    let mut slot = Some(crate::auto_export::start(move || {
        super::super::panels::write_bundle(&copy, &Shared::default(), &target).map_err(|e| e.to_string())
    }));
    let began = std::time::Instant::now();
    let written = loop {
        if let Some(done) = crate::auto_export::done(&mut slot) {
            break done.unwrap().unwrap();
        }
        assert!(began.elapsed().as_secs() < 30);
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    assert!(written > 0 && std::fs::read_dir(&dir).unwrap().count() > 0);
    let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn bundle_carries_clip_sounds() {
    let mut s = BuildScene::default();
    s.name = "lvl".into();
    let sh = Shared::default();
    let id = s.add_mesh_object("Box", make_box(1.0, 1.0, 1.0));
    let sid = crate::sfx::bank().add_pcm("door", &crate::sfx::Pcm { data: vec![0.1; 441], rate: 44100.0 });
    let mut a = crate::tabs::animate::clip::Anim::new(1, "Open");
    a.tracks.insert(id, Default::default());
    a.sfx.push(crate::sfx::SfxEvent { id: 1, t: 0.5, sound: sid, vol: 1.0, pitch: 0.0, rand: 0.0 });
    s.anims.push(a);
    let files = godot_bundle(&s, &sh, "res://levels/lvl").unwrap();
    let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
    assert!(names.contains(&"kiln_fx.gd") && names.iter().any(|n| n.starts_with("lvl_sfx/door_")), "{names:?}");
    let tscn = String::from_utf8(files.iter().find(|f| f.0 == "lvl.tscn").unwrap().1.clone()).unwrap();
    assert!(tscn.contains("script = ExtResource(\"s\")") && tscn.contains("res://levels/lvl/kiln_fx.gd"));
    assert!(crate::export::glb_needs_script(&files[0].1));
    {
        let o = s.obj_mut(id).unwrap();
        o.collision = Collision::Trimesh;
    }
    let plain = export_glb_plain(&s, &sh).unwrap();
    let txt = String::from_utf8_lossy(&plain);
    assert!(!crate::export::glb_needs_script(&plain), "kiln markers");
    assert!(!txt.contains("-col"), "col hint");
    assert!(!txt.contains("-loop"), "loop hint");
}
#[test]
fn glb_roundtrip_parses() {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let t = sh.add_texture("chk", 2, 2, vec![255; 16]);
    let m = s.new_material("m", Some(t));
    let id = s.add_mesh_object("Floor", make_box(2.0, 1.0, 2.0));
    {
        let o = s.obj_mut(id).unwrap();
        for f in o.mesh_mut().faces.iter_mut() {
            f.m = Some(m);
        }
        o.collision = Collision::Trimesh;
    }
    let l = s.add_object("Lamp", ObjKind::Light);
    s.obj_mut(l).unwrap().light = Some(Light::default());
    s.set_parent(l, Some(id));
    let c = s.add_object("Cam", ObjKind::Camera);
    s.obj_mut(c).unwrap().cam = Some(CameraData::default());
    let glb = export_glb(&s, &sh).unwrap();
    assert_eq!(&glb[0..4], b"glTF");
    let jl = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let j: Value = serde_json::from_slice(&glb[20..20 + jl]).unwrap();
    assert_eq!(j["nodes"][0]["name"], "Floor");
    assert_eq!(j["nodes"][1]["name"], "Floor-col");
    assert!(j["nodes"][1]["translation"].is_null(), "a collision mesh with children: the transform sits on a plain parent");
    assert_eq!(j["meshes"][0]["primitives"].as_array().unwrap().len(), 1);
    assert_eq!(j["accessors"][0]["count"], 36);
    assert!(j["cameras"].is_array() && j["extensions"]["KHR_lights_punctual"]["lights"].is_array());
    assert_eq!(j["nodes"][0]["children"], json!([1, 2]));
}
