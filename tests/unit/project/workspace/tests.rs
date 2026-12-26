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
fn a_project_is_a_folder_that_travels_with_its_name() {
    let root = temp("make");
    let mut ws = Workspace { save_root: Some(root.clone()), ..Default::default() };
    assert_eq!(ws.save_dir("Mind"), root.join("Mind"));
    let folder = ws.create("Moth: Garden", &root, true).unwrap();
    assert_eq!(folder, root.join("Moth_ Garden"));
    assert!(folder.join(".git").is_dir() && folder.join(MARK).is_file());
    assert!(ws.create("Moth: Garden", &root, false).is_err());
    ws.current = Some(folder.clone());
    assert_eq!(ws.save_dir("Mind"), folder);
    assert_eq!(ws.active().unwrap().about.name, "Moth: Garden");
    ws.save(&root).unwrap();
    let back = Workspace::load(&root);
    assert_eq!(back, ws);
    let mut other = Workspace::default();
    other.adopt(&folder).unwrap();
    assert_eq!(other.projects[0].about.name, "Moth: Garden", "the name comes from the folder's own file");
    ws.forget(&folder);
    assert!(ws.active().is_none() && folder.is_dir());
    let _ = std::fs::remove_dir_all(root);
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
#[test]
fn colour_and_notes_stay_on_this_computer() {
    let root = temp("mine");
    let mut ws = Workspace::default();
    let folder = ws.create("Moss", &root, false).unwrap();
    let p = ws.find_mut(&folder).unwrap();
    p.colour = COLOURS[3];
    p.notes = "my own reminder".into();
    let shared = std::fs::read_to_string(folder.join(MARK)).unwrap();
    assert!(!shared.contains("colour") && !shared.contains("notes"), "{shared}");
    ws.save(&root).unwrap();
    let saved = std::fs::read_to_string(root.join("workspace.json")).unwrap();
    assert!(saved.contains("my own reminder"));
    ws.adopt(&folder).unwrap();
    assert_eq!(ws.projects[0].colour, COLOURS[3], "adopting again keeps what this computer chose");
    assert_eq!(ws.projects[0].notes, "my own reminder");
    let _ = std::fs::remove_dir_all(root);
}
#[test]
fn a_project_made_inside_a_repository_uses_that_one() {
    let top = temp("larger");
    crate::platform::git::init(&top).unwrap();
    let mut ws = Workspace::default();
    let folder = ws.create("Moss", &top.join("games"), true).unwrap();
    assert!(!folder.join(".git").exists() && crate::platform::git::tracked(&folder));
    std::fs::create_dir_all(folder.join(".godot")).unwrap();
    std::fs::write(folder.join(".godot").join("cache"), "x").unwrap();
    let seen = crate::platform::git::status(&folder).unwrap().changes;
    assert!(seen.iter().any(|c| c.path == MARK) && !seen.iter().any(|c| c.path.starts_with(".godot")));
    let _ = std::fs::remove_dir_all(top);
}
#[test]
fn a_project_file_that_cannot_be_read_is_never_written_over() {
    let root = temp("project-broken");
    let broken = "<<<<<<< HEAD\n{}";
    std::fs::write(root.join(MARK), broken).unwrap();
    assert!(Workspace::default().adopt(&root).is_err());
    assert_eq!(std::fs::read_to_string(root.join(MARK)).unwrap(), broken);
    let _ = std::fs::remove_dir_all(root);
}
#[test]
fn a_known_project_is_found_by_another_way_to_write_its_folder() {
    let root = temp("project-known");
    std::fs::create_dir_all(root.join("inside")).unwrap();
    let mut ws = Workspace::default();
    ws.adopt(&root).unwrap();
    assert_eq!(ws.known(&root.join("inside/..")).map(|p| &p.folder), Some(&root));
    assert!(ws.known(&root.join("inside")).is_none());
    let _ = std::fs::remove_dir_all(root);
}
#[test]
fn a_project_opens_by_its_file_or_its_folder() {
    let root = temp("project-at");
    assert_eq!(project_at(&root), None);
    std::fs::write(root.join(MARK), "{}").unwrap();
    assert_eq!(project_at(&root), Some(root.as_path()));
    assert_eq!(project_at(&root.join(MARK)), Some(root.as_path()));
    assert_eq!(project_at(&root.join("notes.txt")), None);
    let _ = std::fs::remove_dir_all(root);
}
