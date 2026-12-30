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

// Finding and starting an editor has moved: `kiln_system::editors` and `kiln_system::programs::open_in_editor`. What is
// left is the choice and its list.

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
