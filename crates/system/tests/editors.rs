//! The code editors on the computer.
use kiln_system::editors::{installed_in, name_of};

#[test]
fn an_editor_outside_the_path_is_started_by_its_whole_path() {
    let folder = tempfile::tempdir().unwrap();
    // No computer that runs this has it on its PATH.
    let file = folder.path().join(if cfg!(windows) { "devenv.cmd" } else { "devenv" });
    std::fs::write(&file, "").unwrap();
    let find = || {
        installed_in(&[folder.path().join("missing"), folder.path().to_owned()]).into_iter().find(|editor| editor.name == "Visual Studio")
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(find(), None, "a file that is no program");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let command = find().unwrap().command;
    assert_eq!(command.to_lowercase(), format!("\"{}\" /edit {{file}}", file.display()).to_lowercase());
    assert_eq!(name_of(&command), Some("Visual Studio"));
}

#[test]
fn a_command_tells_which_editor_it_starts() {
    assert_eq!(name_of("code --goto {file}:{line}"), Some("Visual Studio Code"));
    assert_eq!(name_of("\"/opt/my editors/zeditor\" {file}"), Some("Zed"));
    assert_eq!(name_of("Rider64.EXE {file}"), Some("JetBrains Rider"));
    assert_eq!(name_of("mine {file}"), None);
    assert_eq!(name_of(""), None);
}
