use super::*;

fn folder(name: &str, file: &str) -> Code {
    let dir = std::env::temp_dir().join(format!("kiln_code_bar_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(file), "one\n").unwrap();
    let mut code = Code::new();
    code.open_folder(dir.clone());
    assert!(code.open_file(&dir.join(file), None));
    code
}

#[test]
fn run_is_off_when_nothing_here_is_a_program() {
    let mut code = folder("text", "notes.txt");
    assert_eq!(code.runs(), Runs::Nothing);
    assert_eq!(Runs::Nothing.why_not(), run::NOTHING_TO_RUN);
    assert!(!code.blocked(), "only a missing language shows the strip again");
}

#[test]
fn a_missing_program_names_its_language() {
    let plan =
        |program: &str| run::Plan { program: program.into(), args: vec![], dir: std::env::temp_dir(), dotnet: false, label: String::new() };
    assert_eq!(run::missing_language(&plan("/nowhere/bin/cargo")), Some("Rust"));
    assert_eq!(run::missing_language(&plan("/nowhere/bin/python3")), Some("Python"));
    assert_eq!(run::missing_language(&plan("/nowhere/bin/dotnet")), Some(CSHARP));
    let here = std::env::current_exe().unwrap();
    assert_eq!(run::missing_language(&plan(&here.to_string_lossy())), None);
}

#[test]
fn trying_to_run_a_missing_language_shows_its_message_again() {
    let mut code = folder("missing", "notes.txt");
    code.missing_closed = true;
    assert!(!code.stops(Runs::Nothing) && code.missing_closed);
    assert!(code.stops(Runs::Missing("Python")));
    assert!(!code.missing_closed);
}

#[test]
fn another_folder_is_asked_about_at_once() {
    let mut code = folder("first", "notes.txt");
    code.run_check = RunCheck { file: None, at: Some(Instant::now()), runs: Some(Runs::Missing("Python")) };
    code.docs.clear();
    assert_eq!(code.runs(), Runs::Missing("Python"), "remembered for a moment");
    let other = std::env::temp_dir().join(format!("kiln_code_bar_second_{}", std::process::id()));
    std::fs::create_dir_all(&other).unwrap();
    code.open_folder(other);
    assert_eq!(code.runs(), Runs::Nothing);
}
