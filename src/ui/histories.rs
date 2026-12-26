//! The question about an old git history, when a game is imported. What it does: `project::histories`.
use super::dialog::{Answer, Dialog};
use crate::project::histories::{ASIDE, Choice};
use crate::theme::kit;
use eframe::egui;
use std::path::{Path, PathBuf};

/// A game that waits for the answer.
pub struct Waiting {
    /// What the user picked.
    pub picked: PathBuf,
    pub choice: Choice,
    found: Vec<PathBuf>,
}

impl Waiting {
    /// None where nothing in the game has a history to ask about. `project` is None where the game becomes a project itself.
    pub fn about(picked: &Path, project: Option<&Path>) -> Option<Self> {
        // A folder without a game is refused by the import, which says why.
        let game = crate::workspace::godot_folder(picked).ok()?;
        let found = crate::project::histories::inside(&game, project.unwrap_or(&game));
        (!found.is_empty()).then(|| Self { picked: picked.to_path_buf(), choice: Choice::Keep, found })
    }

    /// The question, for a dialog that asks about the import anyway.
    pub fn row(&mut self, ui: &mut egui::Ui) {
        let names: Vec<_> = self.found.iter().map(|f| f.file_name().unwrap_or_default().to_string_lossy()).collect();
        ui.label(format!("With a git history of its own: {}. Git can't follow one inside another.", names.join(", ")));
        let fresh = format!("Git in the project can track it. The old history stays in it as {ASIDE}");
        kit::segmented(
            ui,
            &mut self.choice,
            &[(Choice::Keep, "Keep history", "Git in the project skips that folder"), (Choice::Fresh, "Start fresh history", &fresh)],
        );
    }

    /// The question by itself, with `main` on its button. Call it every frame until it answers; `Main` goes on with `choice`.
    pub fn show(&mut self, ctx: &egui::Context, main: &str) -> Answer {
        Dialog::new("Keep the old git history?").main(main).show(ctx, |ui, _| self.row(ui))
    }
}
