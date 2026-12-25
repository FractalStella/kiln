//! The question about an old git history, when a game is imported. What it does: `project::histories`.
use super::dialog::{Answer, Dialog};
use crate::project::histories::{ASIDE, Choice};
use eframe::egui;
use std::path::{Path, PathBuf};

/// A game that waits for the answer.
pub struct Waiting {
    /// What the user picked.
    pub picked: PathBuf,
    found: Vec<PathBuf>,
}

pub enum Reply {
    Waiting,
    Cancel,
    Chosen(Choice),
}

impl Waiting {
    /// None where nothing in the game has a history to ask about. `project` is None where the game becomes a project itself.
    pub fn about(picked: &Path, project: Option<&Path>) -> Option<Self> {
        // A folder without a game is refused by the import, which says why.
        let game = crate::workspace::godot_folder(picked).ok()?;
        let found = crate::project::histories::inside(&game, project.unwrap_or(&game));
        (!found.is_empty()).then(|| Self { picked: picked.to_path_buf(), found })
    }

    /// Call it every frame until it answers.
    pub fn show(&self, ctx: &egui::Context) -> Reply {
        let names: Vec<_> = self.found.iter().map(|f| f.file_name().unwrap_or_default().to_string_lossy()).collect();
        let answer = Dialog::new("Keep the old git history?").main("Keep it").other("Start fresh", "").show(ctx, |ui, _| {
            ui.label(format!("{} already has a git history. Git can't follow one history inside another.", names.join(", ")));
            ui.label("Keep it: git in the project skips that folder.");
            ui.label(format!("Start fresh: git in the project can track it. The old history stays in it as {ASIDE}."));
        });
        match answer {
            Answer::Waiting => Reply::Waiting,
            Answer::Cancel => Reply::Cancel,
            Answer::Main => Reply::Chosen(Choice::Keep),
            Answer::Other(_) => Reply::Chosen(Choice::Fresh),
        }
    }
}
