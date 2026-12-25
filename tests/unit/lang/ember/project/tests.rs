use super::*;

fn game(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln-scripts-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const EMBER: &str = "public partial class Player : Node2D\n{\n    public int Health = 3;\n\n    public void Hurt()\n    {\n        Health -= 1;\n    }\n}\n";

#[test]
fn a_line_of_an_ember_file_and_of_its_gdscript_point_at_each_other() {
    let dir = game("map");
    let kn = dir.join("player.kn");
    std::fs::write(&kn, EMBER).unwrap();
    compile_to_disk(&kn, EMBER).unwrap();
    let line = EMBER.lines().position(|l| l.contains("-= 1")).unwrap() as u32;
    let (res, gd_line) = engine_places(&dir, &kn, EMBER, &[line], None).remove(0).unwrap();
    assert_eq!(res, "res://player.gd");
    assert!(std::fs::read_to_string(dir.join("player.gd")).unwrap().lines().nth(gd_line as usize - 1).unwrap().contains("-= 1"));
    assert_eq!(source_place(&dir, &res, gd_line, |_| Some(EMBER.into())), (kn, line));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gdscript_that_kiln_did_not_write_is_never_overwritten() {
    let dir = game("keep");
    std::fs::write(dir.join("player.gd"), "extends Node\n").unwrap();
    assert!(compile_to_disk(&dir.join("player.kn"), EMBER).is_err());
    assert_eq!(std::fs::read_to_string(dir.join("player.gd")).unwrap(), "extends Node\n");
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
