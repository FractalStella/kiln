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
    for n in ["project.godot", "menu.tscn", "viewer.tscn", "menu.gd", "viewer.gd", "kiln_scenes.gd", "scenes.json"] {
        assert!(names.contains(&n), "{n}");
    }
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
    let j = String::from_utf8(sub.iter().find(|x| x.0 == "kiln_scenes/scenes.json").unwrap().1.clone()).unwrap();
    assert!(j.contains("res://kiln_scenes/viewer.tscn") && j.contains("Boo"));
}
