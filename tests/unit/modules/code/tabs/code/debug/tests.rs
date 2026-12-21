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
