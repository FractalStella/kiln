// Notes, details and failures are in crates/controls/src/message.rs. git_missing goes with the screens that need git.
//! Notes inside a panel (docs/design.md, Redesign system): one line or two with a coloured edge, and the git one
//! every git feature shares. Messages after an action are `modules::notify`; empty screens are in states.rs.
use super::*;

/// The note every git feature shows while git cannot be used: the install command on Linux (with Copy and Check
/// again), a download button on Windows. Draws nothing once git is ready; returns whether it is.
pub fn git_missing(ui: &mut egui::Ui) -> bool {
    use crate::platform::git::{self, State};
    match git::state() {
        State::Ready(_) => return true,
        State::Checking => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        State::Missing => {
            note(ui, Tone::Gold, git::install_hint());
            if git::CAN_DOWNLOAD {
                let tip = format!("MinGit {} from GitHub (git-for-windows), about 50 MB", git::MINGIT_VERSION);
                if btn(ui, "Download git").on_hover_text(tip).clicked() {
                    git::download(ui.ctx());
                }
            } else {
                row(ui, |ui| {
                    if let Some(command) = git::install_command() {
                        ui.label(egui::RichText::new(command).monospace());
                        if btn(ui, "Copy").clicked() {
                            ui.ctx().copy_text(command.to_string());
                        }
                    }
                    if btn(ui, "Check again").clicked() {
                        git::check_again();
                    }
                });
            }
        }
        State::Downloading(done) => {
            ui.add(look::progress(done).text("Downloading git…"));
        }
        State::Failed(why) => {
            failure(ui, "Git did not download.", &why);
            if btn(ui, "Download git again").clicked() {
                git::download(ui.ctx());
            }
        }
    }
    false
}
