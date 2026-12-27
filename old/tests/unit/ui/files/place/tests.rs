use super::*;
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-place-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn exports_go_by_kind_and_module_files_to_source() {
    let project = temp("plain");
    let ask = describe(&project, "Export", "art.png", vec!["png".into()], false, None, "paint");
    assert_eq!(ask.folder, "assets/sprites");
    assert!(ask.suggestions.iter().any(|s| s == &("UI".to_string(), "assets/ui".to_string())));
    assert_eq!(target(&ask, &ask.folder, "art.png").unwrap(), project.join("assets/sprites/art.png"));
    assert_eq!(describe(&project, "", "x.kpaint", vec!["kpaint".into()], false, Some(&project), "paint").folder, "source/art");
    std::fs::create_dir_all(project.join("art/mine")).unwrap();
    assert_eq!(
        describe(&project, "", "x.kpaint", vec!["kpaint".into()], false, Some(&project.join("art/mine")), "paint").folder,
        "art/mine",
        "Save As beside the open file stays beside it"
    );
    assert!(describe(&project, "", "x.kpaint", vec!["kpaint".into()], false, None, "paint").own_file);
    assert!(!ask.own_file);
    let _ = std::fs::remove_dir_all(project);
}
#[test]
fn a_project_with_a_game_keeps_assets_where_the_game_can_see_them() {
    let project = temp("game");
    std::fs::create_dir_all(project.join("MyGame")).unwrap();
    std::fs::write(project.join("MyGame/game.kgame"), "config_version=5\n").unwrap();
    assert_eq!(describe(&project, "", "a.png", vec![], false, None, "paint").folder, "MyGame/assets/sprites");
    assert_eq!(super::super::res_prefix(&project.join("MyGame/assets/sprites")), "res://assets/sprites/");
    assert_eq!(describe(&project, "", "", vec![], true, Some(&project.join("MyGame")), "scenes").folder, "MyGame");
    assert_eq!(
        describe(&project, "", "", vec![], true, Some(Path::new("/somewhere/else")), "particles").folder,
        "MyGame/assets/effects",
        "a folder outside the project is ignored"
    );
    let _ = std::fs::remove_dir_all(project);
}
#[test]
fn names_and_folders_stay_inside_the_project() {
    let project = temp("safe");
    let ask = describe(&project, "", "", vec!["png".into(), "jpg".into()], false, None, "paint");
    for bad in ["../out", "a/../../out", "/etc", "C:/Windows"] {
        assert!(inside(&project, bad).is_err(), "{bad}");
    }
    for bad in ["", "..", "a/b", "a\\b"] {
        assert!(target(&ask, "art", bad).is_err(), "{bad:?}");
    }
    assert_eq!(target(&ask, "art//x/", "photo.JPG").unwrap(), project.join("art/x/photo.JPG"));
    assert_eq!(target(&ask, "", "photo").unwrap(), project.join("photo.png"));
    assert_eq!(with_extension("story.kmus.json", &[]), "story.kmus.json");
    let _ = std::fs::remove_dir_all(project);
}
#[test]
fn nothing_is_replaced_without_asking() {
    let d = temp("num");
    std::fs::write(d.join("a.png"), "1").unwrap();
    std::fs::write(d.join("a_2.png"), "2").unwrap();
    assert_eq!(free_file(&d.join("a.png"), "_"), d.join("a_3.png"));
    std::fs::write(d.join("dialogue.ink"), "x").unwrap();
    assert_eq!(free_file(&d.join("dialogue.ink"), "_"), d.join("dialogue_2.ink"));
    let _ = std::fs::remove_dir_all(d);
}
