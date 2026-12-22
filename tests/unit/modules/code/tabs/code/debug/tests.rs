use super::*;

#[test]
fn the_built_program_is_found_in_build_output() {
    let lines: Vec<String> = vec![
        "  Determining projects to restore...".into(),
        "  Tool -> /home/me/Tool/bin/Debug/net10.0/Tool.dll".into(),
        "Build succeeded.".into(),
    ];
    assert_eq!(dll_from_build(&lines), Some(PathBuf::from("/home/me/Tool/bin/Debug/net10.0/Tool.dll")));
    assert_eq!(dll_from_build(&["Build FAILED.".to_string()]), None);
}

#[test]
fn cargo_json_names_the_built_program() {
    let lines = vec![
        r#"{"reason":"compiler-artifact","executable":null,"target":{"kind":["lib"]}}"#.to_string(),
        r#"{"reason":"compiler-artifact","executable":"/w/target/debug/game","target":{"kind":["bin"]}}"#.to_string(),
        r#"{"reason":"build-finished","success":true}"#.to_string(),
    ];
    assert_eq!(exe_from_cargo(&lines), Some(PathBuf::from("/w/target/debug/game")));
    assert_eq!(exe_from_cargo(&["error".to_string()]), None);
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_breakpoint_window() {
    crate::test_support::shots::window("code_breakpoint", |_, _| {
        let mut code = Code::new();
        code.dbg.edit = Some(("player.gd".into(), crate::lang::debug::Breakpoint::at(3)));
        move |ui, _, _| code.breakpoint_window(ui.ctx())
    });
}
