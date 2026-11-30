use super::*;

#[test]
fn voice_lines_are_one_per_row() {
    let made = Value::Array(lines_of(" a.ogg \n\nb.ogg\n"));
    assert_eq!(made, json!(["a.ogg", "b.ogg"]));
    assert_eq!(text_of(&made), "a.ogg\nb.ogg");
}

#[test]
fn the_editor_draws_a_full_scene_file_without_changing_it() {
    let project = std::env::temp_dir().join(format!("kiln-scene-def-{}", std::process::id()));
    std::fs::create_dir_all(&project).unwrap();
    let mut full = blank_scene();
    full["stages"][0]["sfx"] = json!([{"t": 0.5, "path": "res://a.ogg"}]);
    full["voice_banks"] = json!({"soft": [["a.ogg"]]});
    full["overlays"] = json!({"glow": "Overlays/Glow"});
    full["zones"] = json!([{"area": "Zones/A", "action": "next"}]);
    full["player"] = json!("AnimationPlayer");
    full["stages"][0]["voice"] = json!("soft");
    std::fs::write(project.join("scene.json"), serde_json::to_string(&full).unwrap()).unwrap();
    let mut editor = SceneDefs::default();
    editor.open_for_test(&project, "res://scene.json");
    editor.loaded.clear();
    let ctx = egui::Context::default();
    for _ in 0..3 {
        let _ = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| editor.ui(ui, &project));
        });
    }
    assert_eq!(editor.document, full);
    assert!(!editor.dirty);
    let _ = std::fs::remove_dir_all(&project);
}
