//! Another program's code editor: which ones are on this computer, which one the user chose, and starting it on a file.

use crate::ui::theme;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The user's choice, the same in every module that opens code.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct External {
    /// The command, with {file} and {line} in it.
    pub command: String,
    /// Open scripts in that program instead of Kiln.
    pub on_open: bool,
}

static CHOICE: Mutex<Option<External>> = Mutex::new(None);

fn choice_file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::shell::data_dir(false).map(|d| d.join("code").join("external_editor.json"))
}

pub fn choice() -> External {
    let Ok(mut kept) = CHOICE.lock() else { return External::default() };
    kept.get_or_insert_with(|| {
        choice_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    })
    .clone()
}

pub fn choose(new: External) -> anyhow::Result<()> {
    if let Some(f) = choice_file() {
        if let Some(dir) = f.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::util::files::save_file(f, serde_json::to_vec_pretty(&new)?)?;
    }
    if let Ok(mut kept) = CHOICE.lock() {
        *kept = Some(new);
    }
    Ok(())
}

/// The program and arguments for a command template, with `line` counted from 0.
fn command_for(template: &str, file: &Path, line: usize) -> Option<(String, Vec<String>)> {
    let mut parts: Vec<String> = template.split_whitespace().map(String::from).collect();
    if parts.is_empty() {
        return None;
    }
    if !template.contains("{file}") {
        parts.push("{file}".into());
    }
    let program: String = parts.remove(0);
    let args: Vec<String> =
        parts.iter().map(|part| part.replace("{file}", &file.display().to_string()).replace("{line}", &(line + 1).to_string())).collect();
    Some((program, args))
}

/// Starts the chosen program on a file.
pub fn open(file: &Path, line: usize) -> anyhow::Result<()> {
    let Some((program, args)) = command_for(choice().command.trim(), file, line) else { anyhow::bail!("No external editor is chosen") };
    let found = find_program(&program).unwrap_or_else(|| PathBuf::from(&program));
    // Not quiet_command: the editor may be a terminal program that needs its console.
    let mut child =
        std::process::Command::new(&found).args(args).spawn().map_err(|error| anyhow::anyhow!("Could not start {program}: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub const KNOWN: [(&str, &[&str], &str); 11] = [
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

pub fn find_in(dirs: &[PathBuf], name: &str, windows: bool) -> Option<PathBuf> {
    let endings: &[&str] = if windows { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    dirs.iter().flat_map(|d| endings.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(windows) {
        for (root, rest) in [
            ("LOCALAPPDATA", "Programs\\Microsoft VS Code\\bin"),
            ("LOCALAPPDATA", "Programs\\cursor\\resources\\app\\bin"),
            ("ProgramFiles", "Microsoft VS Code\\bin"),
            ("ProgramFiles", "Notepad++"),
            ("ProgramFiles", "Sublime Text"),
            ("ProgramFiles", "Microsoft Visual Studio\\2022\\Community\\Common7\\IDE"),
        ] {
            if let Some(base) = std::env::var_os(root) {
                dirs.push(PathBuf::from(base).join(rest));
            }
        }
    }
    dirs
}
pub fn find_program(name: &str) -> Option<PathBuf> {
    find_in(&search_dirs(), name, cfg!(windows))
}

pub fn installed() -> &'static [(&'static str, String)] {
    static FOUND: std::sync::OnceLock<Vec<(&'static str, String)>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| {
        let dirs = search_dirs();
        KNOWN
            .iter()
            .filter_map(|(label, names, args)| {
                names.iter().find(|n| find_in(&dirs, n, cfg!(windows)).is_some()).map(|n| (*label, format!("{n} {args}")))
            })
            .collect()
    })
}

pub fn chosen_name(template: &str) -> &'static str {
    let program = template.split_whitespace().next().unwrap_or("");
    if program.is_empty() {
        return "Kiln's own editor";
    }
    KNOWN.iter().find(|k| k.1.contains(&program)).map_or("Custom command", |k| k.0)
}

pub fn picker(ui: &mut egui::Ui, choice: &mut External) {
    let External { command: template, on_open } = choice;
    let current = if *on_open { chosen_name(template) } else { "Kiln's own editor" };
    crate::theme::kit::ComboBox::from_id_salt("ide_pick").width(230.0).selected_text(current).show_ui(ui, |ui| {
        if crate::theme::kit::selectable_label(ui, current == "Kiln's own editor", "Kiln's own editor").clicked() {
            *on_open = false;
        }
        for (label, command) in installed() {
            if crate::theme::kit::selectable_label(ui, current == *label, *label).clicked() {
                *template = command.clone();
                *on_open = true;
            }
        }
        if crate::theme::kit::selectable_label(ui, current == "Custom command", "Another program (type its command)").clicked() {
            if chosen_name(template) != "Custom command" {
                *template = "my-editor {file}".into();
            }
            *on_open = true;
        }
        if installed().is_empty() {
            ui.label(egui::RichText::new("No other code editor was found on this computer").small().color(theme::TEXT_MUTED));
        }
    });
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/external/tests.rs"]
mod tests;
