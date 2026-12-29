use super::*;
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-ws-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
#[test]
fn a_godot_project_is_imported_where_it_is() {
    let base = temp("import");
    let game = base.join("holder").join("MyGame");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"Moss Tower\"\n").unwrap();
    let mut ws = Workspace::default();
    assert!(ws.import_godot(&base.join("nothing")).is_err());
    let made = ws.import_godot(&game.join("project.godot")).unwrap();
    assert_eq!(made, game);
    assert!(game.join("game.kgame").is_file() && !game.join("project.godot").exists(), "project.godot became game.kgame");
    assert_eq!(ws.projects[0].about.name, "Moss Tower");
    assert_eq!(games_in(&made), vec![game.clone()]);
    assert_eq!(ws.import_godot(&base.join("holder")).unwrap(), game);
    assert_eq!(ws.projects.len(), 1);
    let _ = std::fs::remove_dir_all(base);
}
#[test]
fn files_are_found_by_module_and_sessions_are_per_project() {
    let root = temp("files");
    std::fs::create_dir_all(root.join("art")).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for f in ["plan.kboard", "art/hero.kpaint", "old.kmind", "notes.txt", ".git/x.kboard", MARK] {
        std::fs::write(root.join(f), "x").unwrap();
    }
    let found: Vec<(&str, String)> =
        files(&root).into_iter().map(|(_, p, m)| (m.id, p.file_name().unwrap().to_string_lossy().to_string())).collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.contains(&("board", "plan.kboard".into())) && found.contains(&("paint", "hero.kpaint".into())));
    let mut ws = Workspace::default();
    ws.set_session(Session { open: vec![("board".into(), None)], active: None });
    ws.current = Some(root.clone());
    ws.set_session(Session { open: vec![("paint".into(), None)], active: None });
    assert_eq!(ws.session(None).open[0].0, "board");
    assert_eq!(ws.session(Some(&root)).open[0].0, "paint");
    let _ = std::fs::remove_dir_all(root);
}
