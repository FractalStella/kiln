use super::*;
use crate::lang::debug::Breakpoint;

/// A Godot game on disk with one script, open in Code.
fn game(name: &str, script: &str) -> (Code, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("kiln-code-godot-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    let file = root.join("player.gd");
    std::fs::write(&file, script).unwrap();
    let mut code = Code::new();
    code.take_message(ToCode::Open { root: root.clone(), file: Some(file.clone()), at: Some((1, 0)) });
    (code, root, file)
}

#[test]
fn a_message_opens_the_game_and_its_script_at_the_line() {
    let (code, root, file) = game("open", "extends Node\nvar speed = 1\n");
    assert_eq!(code.root.as_ref(), Some(&root));
    let doc = code.current().unwrap();
    assert_eq!((&doc.path, doc.goto), (&file, Some((1, 0))));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn text_written_by_another_module_replaces_and_saves_the_open_script() {
    let (mut code, root, file) = game("write", "extends Node\n");
    code.docs[0].text = "extends Node\n# half written".into();
    code.take_message(ToCode::Write { file: file.clone(), text: "extends Node2D\n".into(), undo: false });
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "extends Node2D\n");
    assert!(!code.docs[0].dirty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_moved_script_keeps_its_tab_and_breakpoints_and_a_deleted_one_with_changes_stays() {
    let (mut code, root, file) = game("move", "extends Node\nfunc a():\n\tpass\n");
    code.dbg.bps.insert(file.clone(), vec![Breakpoint::at(2)]);
    let new = root.join("hero.gd");
    std::fs::rename(&file, &new).unwrap();
    code.take_message(ToCode::Moved { from: file, to: Some(new.clone()) });
    assert_eq!(code.docs[0].path, new);
    assert!(code.dbg.bps.contains_key(&new));
    code.docs[0].text.push_str("# not saved\n");
    code.take_message(ToCode::Moved { from: new.clone(), to: None });
    assert_eq!(code.docs.len(), 1, "text that is not saved is never thrown away");
    code.docs[0].text = code.docs[0].saved.clone();
    code.take_message(ToCode::Moved { from: new, to: None });
    assert!(code.docs.is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_paused_game_shows_its_line_and_values() {
    let (mut code, root, file) = game("pause", "extends Node\nfunc a():\n\tpass\n");
    let paused =
        Paused { root: root.clone(), file: file.clone(), line: 2, vars: vec![("Locals/speed".into(), "4".into())], error: String::new() };
    code.take_message(ToCode::Paused(Some(paused)));
    assert_eq!(code.exec_line(&file), Some(2));
    assert_eq!(code.paused_value("speed").as_deref(), Some("speed = 4"));
    assert_eq!(code.paused_value("other"), None);
    code.take_message(ToCode::Paused(None));
    assert_eq!(code.exec_line(&file), None);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn scripts_are_checked_and_names_offered_without_an_engine() {
    let (mut code, root, _) = game("check", "extends Node\nvar health = 1\nfunc a(:\n\tpass\n");
    let ctx = egui::Context::default();
    code.check_scripts(&ctx);
    std::thread::sleep(CHECK_AFTER);
    code.check_scripts(&ctx);
    assert!(code.docs[0].diags.iter().any(|d| !d.warn), "{:?}", code.docs[0].diags);
    let text = "extends Node\nvar health = 1\nfunc a():\n\thea";
    code.docs[0].text = text.into();
    code.docs[0].cursor = text.chars().count();
    code.offer(true);
    let list = code.comp.as_ref().expect("no list");
    assert!(list.items.iter().any(|i| i.label == "health"));
    code.shut_list();
    assert!(code.comp.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn gdscript_made_from_ember_is_not_saved_over() {
    let (mut code, root, file) = game("made", "extends Node\n");
    let ember = root.join("enemy.kn");
    let source = "extends Node\nvar speed = 1\n";
    std::fs::write(&ember, source).unwrap();
    project::compile_to_disk(&ember, source).unwrap();
    let made = root.join("enemy.gd");
    assert!(code.is_generated(&made) && !code.is_generated(&file));
    let written = std::fs::read_to_string(&made).unwrap();
    assert!(code.open_file(&made, None));
    let i = code.cur;
    code.docs[i].text = "changed".into();
    code.save(i).unwrap();
    assert_eq!(std::fs::read_to_string(&made).unwrap(), written);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn saving_an_ember_script_writes_its_gdscript() {
    let (mut code, root, _) = game("ember", "extends Node\n");
    let ember = root.join("enemy.kn");
    std::fs::write(&ember, "extends Node\n").unwrap();
    assert!(code.open_file(&ember, None));
    let i = code.cur;
    code.docs[i].text = "extends Node\nvar speed = 7\n".into();
    code.save(i).unwrap();
    assert!(std::fs::read_to_string(root.join("enemy.gd")).unwrap().contains("speed"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_gdscript_file_becomes_an_ember_one_and_the_original_is_kept() {
    let source = "extends Node2D\nvar speed := 3\nfunc _process(delta):\n\tposition.x += speed * delta\n";
    let (mut code, root, file) = game("convert", source);
    code.rewrite_script();
    assert_eq!(code.current().unwrap().path, root.join("player.kn"));
    assert_eq!(std::fs::read_to_string(root.join("player.gd.bak")).unwrap(), source);
    assert!(std::fs::read_to_string(&file).unwrap().contains("kiln-generated-from: player.kn"));
    let _ = std::fs::remove_dir_all(root);
}
