use super::*;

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

pub fn picker(ui: &mut egui::Ui, template: &mut String, on_open: &mut bool) {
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/ide_pick/tests.rs"]
mod tests;
