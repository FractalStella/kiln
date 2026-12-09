use super::*;
#[test]
fn export_without_rigs_is_a_project() {
    let mut s = Scenes::fresh();
    s.g.scenes.push(Scene {
        name: "Halloween".into(),
        steps: vec![Step { text: "Boo".into(), speaker: "Ghost".into(), ..Default::default() }, Step::default()],
        ..Default::default()
    });
    if let Ok(r) = std::env::var("KILN_SCENES_RIG") {
        s.g.scenes[0].rig = r;
        s.g.scenes[0].steps[0].clip = "sway".into();
    }
    let f = s.godot_files("").unwrap();
    let names: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    for n in
        ["project.godot", "menu.tscn", "scenes.tres", "addons/kiln_scenes/kiln_scene_player.gd", "addons/kiln_scenes/kiln_scene_book.gd"]
    {
        assert!(names.contains(&n), "{n}");
    }
    let book = String::from_utf8(f.iter().find(|x| x.0 == "scenes.tres").unwrap().1.clone()).unwrap();
    assert!(book.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnSceneBook\""), "{book}");
    assert!(book.contains("text = \"Boo\"") && book.contains("speaker = \"Ghost\""));
    assert!(book.contains("steps = Array[ExtResource(\"") && book.contains("[SubResource(\"step_0_0\"), SubResource(\"step_0_1\")]"));
    assert!(
        book.find("[sub_resource type=\"Resource\" id=\"step_0_0\"]").unwrap() < book.find("id=\"scene_0\"]").unwrap(),
        "used sub-resources come first"
    );
    assert_eq!(book.matches("kiln_scene_step.gd").count(), 1, "one ext_resource per script");
    let menu = String::from_utf8(f.iter().find(|x| x.0 == "menu.tscn").unwrap().1.clone()).unwrap();
    assert!(menu.contains("res://addons/kiln_scenes/kiln_scene_menu.gd") && menu.contains("book = ExtResource(\"2\")"));
    if let Ok(d) = std::env::var("KILN_SCENES_DUMP") {
        let mut u = crate::modules::uidesign::tabs::uidesign::UiDesign::test_new();
        u.template("title");
        u.template("pause");
        u.template("options");
        let mut all = f.clone();
        all.extend(u.godot_files("res://ui").into_iter().map(|(n, b)| (format!("ui/{n}"), b)));
        for (n, b) in all {
            let p = Path::new(&d).join(n);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
        }
    }
    let sub = s.godot_files("kiln_scenes").unwrap();
    assert!(!sub.iter().any(|x| x.0 == "project.godot"));
    assert!(sub.iter().any(|x| x.0 == "kiln_scenes/scenes.tres") && sub.iter().any(|x| x.0 == "addons/kiln_scenes/kiln_scene_menu.gd"));
    let menu = String::from_utf8(sub.iter().find(|x| x.0 == "kiln_scenes/menu.tscn").unwrap().1.clone()).unwrap();
    assert!(menu.contains("path=\"res://kiln_scenes/scenes.tres\""));
}
