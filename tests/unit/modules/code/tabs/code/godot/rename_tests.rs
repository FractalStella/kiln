use super::*;

#[test]
fn every_use_of_a_name_changes_but_not_names_that_contain_it() {
    let file = Path::new("a.gd");
    let text = "var hp = 1\nvar hp_max = 2\nfunc a():\n\thp = hp + hp_max\n";
    assert_eq!(renamed(file, text, "hp", "health", None), "var health = 1\nvar hp_max = 2\nfunc a():\n\thealth = health + hp_max\n");
}

#[test]
fn a_local_name_changes_only_in_its_function() {
    let file = Path::new("a.gd");
    let text = "func a():\n\tvar x = 1\n\treturn x\n\nfunc b():\n\tvar x = 2\n\treturn x\n";
    let range = ide::function_range(text, project::style_of(file, text), 1);
    assert!(range.is_some());
    let done = renamed(file, text, "x", "y", range);
    assert_eq!(done, "func a():\n\tvar y = 1\n\treturn y\n\nfunc b():\n\tvar x = 2\n\treturn x\n");
}

#[test]
fn only_names_a_script_can_use_are_allowed() {
    assert!(is_name("speed_2") && is_name("_x"));
    assert!(!is_name("") && !is_name("2x") && !is_name("a b") && !is_name("a-b"));
}

#[test]
fn a_name_in_a_read_only_tab_stays_everywhere_and_the_reason_is_told() {
    let root = std::env::temp_dir().join(format!("kiln-code-rename-locked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    let (file, other) = (root.join("old.gd"), root.join("other.gd"));
    std::fs::write(&file, b"extends Node\nvar hp = 1 # caf\xe9\n").unwrap();
    std::fs::write(&other, "func a(x):\n\tx.hp = 2\n").unwrap();
    let mut code = Code::new();
    code.open_folder(root.clone());
    assert!(code.open_file(&file, None));
    let ask = RenameAsk {
        file: file.clone(),
        old: "hp".into(),
        new: "health".into(),
        local: None,
        everywhere: true,
        others: vec![other.clone()],
    };
    code.rename_name(&ask);
    let told = code.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
    assert_eq!(told, format!("Nothing was renamed: {}", super::super::super::disk::NOT_UTF8));
    assert!(code.docs[0].text.contains("var hp"));
    assert!(std::fs::read_to_string(&other).unwrap().contains("x.hp"));
    let _ = std::fs::remove_dir_all(root);
}
