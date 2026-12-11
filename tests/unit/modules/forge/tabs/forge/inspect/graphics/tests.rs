use super::*;
fn tmp(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-gfx-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
#[test]
fn every_preset_has_values_and_every_row_a_known_section() {
    for (_, _, _, v) in ROWS {
        assert_eq!(v.len(), PRESETS.len());
    }
    for i in 0..PRESETS.len() {
        assert!(ROWS.iter().filter(|r| !r.3[i].is_empty()).count() >= 5, "{}", PRESETS[i].0);
    }
    for (full, ..) in ROWS {
        assert!(["rendering", "display"].contains(&section_key(full).0), "{full}");
    }
}
#[test]
fn presets_step_up_in_cost() {
    let get = |full: &str, i: usize| ROWS.iter().find(|r| r.0 == full).unwrap().3[i].trim_matches('"').parse::<f64>().unwrap();
    for k in [
        "rendering/lights_and_shadows/directional_shadow/size",
        "rendering/anti_aliasing/quality/msaa_3d",
        "rendering/environment/ssao/quality",
    ] {
        assert!(get(k, 0) <= get(k, 1) && get(k, 1) <= get(k, 2) && get(k, 2) <= get(k, 3), "{k}");
    }
    assert!(get("rendering/mesh_lod/lod_change/threshold_pixels", 0) > get("rendering/mesh_lod/lod_change/threshold_pixels", 3));
}
#[test]
fn applying_writes_settings_and_is_detected_afterwards() {
    let d = tmp("apply");
    std::fs::write(d.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[display]\n\nwindow/size/viewport_width=640\n\n[rendering]\n\nanti_aliasing/quality/msaa_3d=3\n").unwrap();
    assert!(detect(&d).is_none());
    let n = apply(&d, 0).unwrap();
    assert!(n > 10, "{n}");
    let t = std::fs::read_to_string(d.join("project.godot")).unwrap();
    assert!(
        t.contains("msaa_3d=0")
            && t.contains("renderer/rendering_method=\"gl_compatibility\"")
            && t.contains("scaling_3d/scale=0.75")
            && t.contains("window/size/viewport_width=640")
            && t.contains("config/name=\"X\""),
        "{t}"
    );
    assert_eq!(detect(&d).map(|x| PRESETS[x.0].0), Some("Low"));
    assert_eq!(apply(&d, 0).unwrap(), 0);
    apply(&d, 3).unwrap();
    assert_eq!(detect(&d).map(|x| PRESETS[x.0].0), Some("Ultra"));
    let t = std::fs::read_to_string(d.join("kiln/graphics.tres")).unwrap();
    assert!(t.starts_with("[gd_resource type=\"KilnGraphicsPresets\" format=3]"), "{t}");
    assert!(t.contains("\"Low\": {") && t.contains("\"rendering/anti_aliasing/quality/msaa_3d\": \"0\""), "{t}");
    assert!(t.contains("\"rendering/2d/snap/snap_2d_transforms_to_pixel\": \"true\""), "{t}");
    assert!(t.contains("order = PackedStringArray(\"Low\", \"Medium\""), "{t}");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn pixel_art_sets_the_2d_settings_and_leaves_the_3d_ones() {
    let d = tmp("pixel");
    std::fs::write(d.join("project.godot"), "config_version=5\n\n[rendering]\n\nanti_aliasing/quality/msaa_3d=2\n").unwrap();
    apply(&d, 6).unwrap();
    let t = std::fs::read_to_string(d.join("project.godot")).unwrap();
    assert!(t.contains("default_texture_filter=0") && t.contains("window/stretch/mode=\"viewport\"") && t.contains("msaa_3d=2"), "{t}");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn equal_numbers_in_different_spellings_match() {
    assert!(same("1.0", "1") && same("\"mobile\"", "mobile") && !same("0.75", "0.8"));
}
