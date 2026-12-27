//! Opening things outside Kiln: a file or a link, a project in an editor, a terminal in a folder.
use anyhow::Context as _;
use std::path::{Path, PathBuf};

pub fn open_target(target: &str) -> std::io::Result<()> {
    let mut command = if cfg!(windows) {
        if std::path::Path::new(target).exists() {
            crate::quiet_command::quiet_command("explorer")
        } else {
            let mut c = crate::quiet_command::quiet_command("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        }
    } else {
        crate::quiet_command::quiet_command("xdg-open")
    };
    command.arg(target).spawn().map(|_| ())
}

fn program_path(program: &str, search: Option<std::ffi::OsString>, windows: bool) -> PathBuf {
    let plain = PathBuf::from(program);
    if !windows || plain.extension().is_some() || plain.components().count() > 1 {
        return plain;
    }
    for folder in search.iter().flat_map(std::env::split_paths) {
        for ending in ["exe", "cmd", "bat"] {
            let found = folder.join(format!("{program}.{ending}"));
            if found.is_file() {
                return found;
            }
        }
    }
    plain
}
/// The program and the arguments of an editor setting. A program whose path has spaces stands in quotes, or alone.
fn editor_parts(editor: &str) -> Option<(&str, Vec<&str>)> {
    let editor = editor.trim();
    if Path::new(editor).is_file() {
        return Some((editor, vec![]));
    }
    let (program, rest) = match editor.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?,
        None => editor.split_once(char::is_whitespace).unwrap_or((editor, "")),
    };
    (!program.is_empty()).then(|| (program, rest.split_whitespace().collect()))
}
pub fn open_with(editor: &str, path: &Path) -> anyhow::Result<()> {
    let (prog, args) = editor_parts(editor).context("No editor set for this project")?;
    crate::quiet_command::quiet_command(program_path(prog, std::env::var_os("PATH"), cfg!(windows)))
        .args(args)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("Could not start {prog}: {e}"))
}

// An outside terminal on purpose: Kiln's own terminal (ui::code::terminal) lives inside the Code module's IDE, and the
// Git tracker only needs a shell in the project folder for the git commands it has no button for.
pub fn open_shell(dir: &Path) -> anyhow::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    {
        let r = Command::new("wt")
            .arg("-d")
            .arg(dir)
            .spawn()
            .or_else(|_| Command::new("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn());
        return r.map(|_| ()).map_err(|e| anyhow::anyhow!("Could not open a terminal in {}: {e}", dir.display()));
    }
    #[cfg(not(windows))]
    {
        for t in ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "kitty", "alacritty", "xterm"] {
            if Command::new(t).current_dir(dir).spawn().is_ok() {
                return Ok(());
            }
        }
        Err(anyhow::anyhow!("Could not open a terminal in {}: no terminal program found", dir.display()))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/platform/open_target/program_tests.rs"]
mod program_tests;
