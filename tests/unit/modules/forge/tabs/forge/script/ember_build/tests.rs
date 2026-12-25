use super::*;

#[test]
fn a_shared_variable_gets_its_value_from_its_object() {
    let mut paused = Pause {
        vars: vec![("a".into(), 0, "1".into()), ("hits".into(), 0, "<object>".into())],
        raw: vec![dbg::Var::Int(1), dbg::Var::Obj(7)],
        boxed: vec![Boxed { var: 1, object: 7, field: "v" }],
        ..Default::default()
    };
    paused.unbox();
    assert_eq!(paused.boxed.len(), 1, "its object has not come yet");
    paused.inside.insert(7, vec![("v".into(), dbg::Var::Int(5))]);
    paused.unbox();
    assert!(paused.boxed.is_empty());
    assert_eq!(paused.vars[1].2, "5");
    assert_eq!(paused.vars[0].2, "1");
}

#[test]
fn only_files_that_scripts_can_be_about_are_compiled_for() {
    assert!(matters(Path::new("a.ember")) && matters(Path::new("level.tscn")) && matters(Path::new("game.kgame")));
    assert!(!matters(Path::new("a.png")));
}
