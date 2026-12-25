use super::*;

#[test]
fn script_sizes_are_counted() {
    let m = metrics("extends Node\n# a note\nfunc a():\n\tif x and y:\n\t\tpass\n\tfor i in 3:\n\t\tpass\n\nfunc b():\n\tpass\n");
    assert_eq!((m.lines, m.code, m.comments, m.functions, m.branches), (10, 8, 1, 2, 3));
    assert_eq!(m.longest, ("a".to_string(), 5));
}

#[test]
fn tasks_run_in_the_project_folder_and_their_output_comes_back() {
    let dir = std::env::temp_dir().join(format!("kiln-task-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("marker.txt"), "here").unwrap();
    let command = if cfg!(windows) { "type marker.txt" } else { "cat marker.txt" };
    let mut run = super::super::run::Runner::start_shell(command, &dir, || {}).unwrap();
    let mut lines = vec![];
    while run.finished().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    lines.extend(run.take_lines());
    assert!(lines.iter().any(|l| l == "here"), "{lines:?}");
    crate::util::files::save_json(&tasks_file(&dir), &vec![Task { name: "a".into(), command: "b".into() }]).unwrap();
    assert_eq!(read_tasks(&dir).unwrap().len(), 1);
    crate::util::files::save_json(
        &snippets_file(&dir),
        &vec![Snippet { word: "hp".into(), body: "var hp := 10".into(), about: String::new() }],
    )
    .unwrap();
    assert_eq!(read_snippets(&dir).unwrap()[0].word, "hp");
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("tests/test_math.gd"), "extends KilnTest\nfunc test_add():\n\tcheck(1 + 1 == 2)\n").unwrap();
    std::fs::write(dir.join("tests/test_empty.gd"), "extends Node\n").unwrap();
    assert_eq!(test_scripts(&dir), vec!["res://tests/test_math.gd".to_string()]);
    assert_eq!(read_test_results("[[\"res://a.gd\", \"test_x\", [\"bad\"]]]")[0].problems, vec!["bad".to_string()]);
    std::fs::remove_dir_all(&dir).ok();
}
