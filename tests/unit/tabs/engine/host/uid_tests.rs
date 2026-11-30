    use super::*;
    #[test] fn a_scene_takes_the_uid_its_script_really_has() {
        let d = std::env::temp_dir().join(format!("kiln-uidfix-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("scripts")).unwrap(); std::fs::write(d.join("scripts/camera.gd.uid"), "uid://right\n").unwrap();
        let scene = "[gd_scene format=3]\n[ext_resource type=\"Script\" uid=\"uid://wrong\" path=\"res://scripts/camera.gd\" id=\"1\"]\n[node name=\"A\" type=\"Node\"]\n";
        let fixed = matching_uids(scene, &d).unwrap(); assert!(fixed.contains("uid=\"uid://right\" path") && fixed.ends_with("type=\"Node\"]\n")); assert!(matching_uids(&fixed, &d).is_none());
        let _ = std::fs::remove_dir_all(d);
    }
