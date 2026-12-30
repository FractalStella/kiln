//! Finds the code editors on this computer, for the list in the settings. `programs::open_in_editor` starts one.
use std::path::{Path, PathBuf};

/// The editors that Kiln knows: the name, the programs it can be, and what comes after the program.
const KNOWN: [(&str, &[&str], &str); 11] = [
    ("Visual Studio Code", &["code"], "--goto {file}:{line}"),
    ("VSCodium", &["codium"], "--goto {file}:{line}"),
    ("Cursor", &["cursor"], "--goto {file}:{line}"),
    ("Zed", &["zed", "zeditor"], "{file}:{line}"),
    ("Sublime Text", &["subl"], "{file}:{line}"),
    ("JetBrains Rider", &["rider", "rider64"], "--line {line} {file}"),
    ("Visual Studio", &["devenv"], "/Edit {file}"),
    ("IntelliJ IDEA", &["idea", "idea64"], "--line {line} {file}"),
    ("Kate", &["kate"], "--line {line} {file}"),
    ("Notepad++", &["notepad++"], "-n{line} {file}"),
    ("Neovide", &["neovide"], "{file}"),
];

/// Where editors are on Windows when they are not on the PATH: a variable of the system, and the folder in it.
const FOLDERS: [(&str, &str); 6] = [
    ("LOCALAPPDATA", r"Programs\Microsoft VS Code\bin"),
    ("LOCALAPPDATA", r"Programs\cursor\resources\app\bin"),
    ("ProgramFiles", r"Microsoft VS Code\bin"),
    ("ProgramFiles", "Notepad++"),
    ("ProgramFiles", "Sublime Text"),
    ("ProgramFiles", r"Microsoft Visual Studio\2022\Community\Common7\IDE"),
];

/// A code editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    pub name: &'static str,
    /// What `programs::editor_command` takes.
    pub command: String,
}

/// The editors on this computer. It looks at the disk, so ask once.
pub fn installed() -> Vec<Editor> {
    let known = |(root, rest): &(&str, &str)| Some(PathBuf::from(std::env::var_os(root)?).join(rest));
    installed_in(&if cfg!(windows) { FOLDERS.iter().filter_map(known).collect() } else { vec![] })
}

/// The editors on the PATH and in these other folders. One in a folder has its whole path in its command.
pub fn installed_in(folders: &[PathBuf]) -> Vec<Editor> {
    let find = |program: &&str| {
        let here = which::which(program).ok().map(|_| (*program).to_owned());
        here.or_else(|| {
            let there = folders.iter().find_map(|folder| which::which_in(program, Some(folder), Path::new("")).ok())?;
            Some(format!("\"{}\"", there.display()))
        })
    };
    let editor = |(name, programs, rest): &(&'static str, &[&str], &str)| {
        let program = programs.iter().find_map(find)?;
        Some(Editor { name, command: format!("{program} {rest}") })
    };
    KNOWN.iter().filter_map(editor).collect()
}

/// The name of the editor that this command starts, when Kiln knows it.
pub fn name_of(command: &str) -> Option<&'static str> {
    let words = crate::programs::words_of(command);
    let program = Path::new(words.first()?).file_name()?.to_string_lossy().to_lowercase();
    let program = [".exe", ".cmd", ".bat"].iter().find_map(|end| program.strip_suffix(end)).unwrap_or(&program);
    KNOWN.iter().find(|(_, programs, _)| programs.contains(&program)).map(|(name, ..)| *name)
}
