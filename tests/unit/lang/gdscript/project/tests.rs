use super::*;

fn game(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln-scripts-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_line_of_a_script_and_its_place_in_the_engine_point_at_each_other() {
    let dir = game("place");
    let file = dir.join("player.gd");
    let (res, line) = engine_places(&dir, &file, &[3], None).remove(0).unwrap();
    assert_eq!((res.as_str(), line), ("res://player.gd", 4));
    assert_eq!(source_place(&dir, &res, line), (file, 3));
    assert_eq!(engine_places(&dir, &dir.join("notes.txt"), &[1], None), [None]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_scan_finds_the_classes_and_autoloads() {
    let dir = game("scan");
    std::fs::write(dir.join("enemy.gd"), "class_name Enemy extends Node2D\nvar hp := 3\n").unwrap();
    std::fs::write(dir.join(crate::project::godot::GAME_FILE), "[autoload]\n\nMusic=\"*res://music.gd\"\n").unwrap();
    let mut db = Db::new();
    assert_eq!(scan(&dir, &mut db), vec!["Enemy".to_string()]);
    assert_eq!(db.user_classes.get("Enemy").map(String::as_str), Some("Node2D"));
    assert!(db.autoloads.contains("Music"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_local_is_searched_only_in_its_function() {
    let dir = game("refs");
    let text = "func a():\n\tvar n = 1\n\tprint(n)\nfunc b():\n\tvar n = 2\n\tprint(n)\n";
    let file = dir.join("one.gd");
    std::fs::write(&file, text).unwrap();
    std::fs::write(dir.join("two.gd"), "func c():\n\ta()\n").unwrap();
    let local = references(&dir, &file, text, "n", 1);
    assert_eq!(local.iter().map(|r| r.1).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(references(&dir, &file, text, "a", 0).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_breakpoint_in_a_function_goes_to_its_first_line_of_code() {
    let dir = game("start");
    let text = "func hurt():\n\t# comment\n\n\thp -= 1\n";
    assert_eq!(function_start(&dir, Path::new("a.gd"), text, "hurt"), Some((PathBuf::from("a.gd"), 3)));
    let _ = std::fs::remove_dir_all(&dir);
}
