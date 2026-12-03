use super::*;
use crate::ui::code::text::{ide_word as word_around, in_string_or_comment, word_start};
#[test]
fn completion_knows_where_a_word_starts_and_when_to_stay_quiet() {
    assert_eq!(word_start("GetTree().Qu", 12), 10);
    assert_eq!(word_start("a.", 2), 2);
    assert_eq!(word_around("var speed = 1;", 6), "speed");
    assert!(
        in_string_or_comment("GD.Print(\"hi.")
            && in_string_or_comment("x = 1; // see Node.")
            && !in_string_or_comment("var a = \"x\"; Name.")
            && !in_string_or_comment("var u = \"http://a\"; u.")
    );
}
#[test]
fn build_failures_point_at_the_script_line() {
    let built = csharp::Built {
        ok: false,
        log: String::new(),
        exports: 0,
        problems: vec![
            csharp::Problem {
                file: PathBuf::from("/g/scripts/A.cs"),
                line: 4,
                col: 2,
                warn: false,
                code: "CS1002".into(),
                message: "; expected".into(),
            },
            csharp::Problem {
                file: PathBuf::from("/g/scripts/A.cs"),
                line: 1,
                col: 0,
                warn: true,
                code: "CS0168".into(),
                message: "unused".into(),
            },
        ],
    };
    assert_eq!(build_lines(Path::new("/g"), &built), vec!["SCRIPT ERROR: res://scripts/A.cs:5 CS1002: ; expected".to_string()]);
}
#[test]
fn only_a_good_build_with_other_fields_reloads_the_engine() {
    let built = |ok, exports| csharp::Built { ok, exports, ..Default::default() };
    assert!(needs_reload(None, &built(true, 1)) && needs_reload(Some(2), &built(true, 1)));
    assert!(!needs_reload(Some(1), &built(true, 1)) && !needs_reload(Some(2), &built(false, 1)));
}
#[test]
fn a_new_csharp_script_makes_the_project_ready() {
    let d = std::env::temp_dir().join(format!("kiln-csadd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"Demo\"\n").unwrap();
    let made = add_script(&d, &d.join("scripts"), "player mover", 0, "Node2D").unwrap();
    assert!(made.ends_with("scripts/PlayerMover.cs"));
    assert!(csharp::is_csharp_project(&d));
    assert!(std::fs::read_to_string(&made).unwrap().contains("class PlayerMover : Node2D"));
    assert!(add_script(&d, &d.join("scripts"), "PlayerMover", 0, "Node2D").is_err());
    let _ = std::fs::remove_dir_all(d);
}
