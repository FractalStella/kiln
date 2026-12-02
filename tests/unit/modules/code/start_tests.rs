use super::*;

#[test]
fn names_are_checked() {
    assert!(valid_name("Tally"));
    assert!(!valid_name(""));
    assert!(!valid_name("a/b"));
    assert!(!valid_name(".."));
}

#[test]
fn templates_write_runnable_projects() {
    let root = std::env::temp_dir().join(format!("kiln_code_new_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let p = NewProject { name: "My Tool".into(), parent: root.clone(), template: Template::CsConsole, error: String::new() };
    let dir = create(&p).unwrap();
    assert!(dir.join("My Tool.csproj").is_file());
    assert!(std::fs::read_to_string(dir.join("Program.cs")).unwrap().contains("Hello"));
    assert!(create(&p).is_err(), "a non-empty folder is refused");
    let lib = create(&NewProject { name: "Lib".into(), template: Template::CsLibrary, ..p.clone() }).unwrap();
    assert!(std::fs::read_to_string(lib.join("Class1.cs")).unwrap().contains("namespace Lib;"));
    let rs = create(&NewProject { name: "Game Thing".into(), template: Template::Rust, ..p.clone() }).unwrap();
    assert!(std::fs::read_to_string(rs.join("Cargo.toml")).unwrap().contains("name = \"game_thing\""));
    assert!(rs.join("src").join("main.rs").is_file());
    let empty = create(&NewProject { name: "Blank".into(), template: Template::Empty, ..p }).unwrap();
    assert!(empty.is_dir());
    assert_eq!(first_file(Template::Empty), None);
}
