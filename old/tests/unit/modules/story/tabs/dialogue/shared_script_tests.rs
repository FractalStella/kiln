#[test]
fn scenes_reads_the_lines_of_a_story_in_order() {
    let path = std::env::temp_dir().join(format!("kiln-script-{}.ink", std::process::id()));
    std::fs::write(&path, "-> start\n== start ==\nMira: Hello there.\nMira: The ferry leaves soon.\n-> END\n").unwrap();
    let lines = crate::formats::dialogue::script_lines(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["Hello there.", "The ferry leaves soon."]);
    assert_eq!(lines[0].0, "Mira");
    assert!(crate::formats::dialogue::script_lines(std::path::Path::new("/nowhere.kstory")).is_err());
}
