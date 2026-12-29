use super::*;
/// Runs git in `d` for the test's own setup.
fn g(d: &Path, args: &[&str]) -> String {
    git::run(d, args).unwrap().trim().to_string()
}
fn repo(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-vcs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    git::init(&d).unwrap();
    g(&d, &["config", "user.name", "T"]);
    g(&d, &["config", "user.email", "t@t"]);
    d
}

#[test]
fn ignore_and_licence_templates() {
    let d = repo("e");
    add_ignore_and_license(&d, Some("Godot"), Some("MIT"), "Ann").unwrap();
    add_ignore_and_license(&d, Some("Godot"), None, "").unwrap();
    let g = std::fs::read_to_string(d.join(".gitignore")).unwrap();
    assert_eq!(g.matches(".godot/").count(), 1);
    std::fs::write(d.join(".gitignore"), "mine").unwrap();
    add_ignore_and_license(&d, Some("Godot"), None, "").unwrap();
    assert!(std::fs::read_to_string(d.join(".gitignore")).unwrap().starts_with("mine\n.godot/\n"));
    std::fs::write(d.join(".gitignore"), b"caf\xe9\n").unwrap();
    assert!(add_ignore_and_license(&d, Some("Godot"), None, "").is_err());
    assert_eq!(std::fs::read(d.join(".gitignore")).unwrap(), b"caf\xe9\n");
    assert!(std::fs::read_to_string(d.join("LICENSE")).unwrap().contains("Ann"));
    let _ = std::fs::remove_dir_all(&d);
}
